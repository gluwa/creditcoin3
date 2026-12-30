//! Validation task — consumes quorums from the pool, runs continuity-proof validation **as the
//! submitter only**, and ships winning attestations on chain.
//!
//! Design notes:
//!
//! - No CC3 stream of its own. We watch `shared.latest_finalized_rx` (driven by production)
//!   for `BlockAttested(h ≥ X)` patterns. One CC3 subscription, system-wide.
//! - The in-flight submission state is `Option<JoinHandle<Submission>>`, awaited via
//!   `futures::future::OptionFuture` in the main `select!` — no bespoke future type.
//! - Continuity-proof checks run **once**, on our locally-cached proof. Peers do no proof
//!   work on incoming votes.
//! - Pool consumption is `pool_rx.recv().await` (Notify-backed), not a `Stream::next` poll —
//!   no manual `Waker` plumbing.
//! - No `ctrl_c` arms; cancellation flows through `shared.token`.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use rand::seq::SliceRandom as _;
use rand::SeedableRng as _;

use attestor_pool::{Permit, Quorum, Receiver, SignedQuorum, Vote};
use attestor_primitives::{Digest, Height};
use bls_signatures::Serialize as _;

use crate::error::Error;
use crate::shared::{AttestationInfo, Shared};

pub async fn run(shared: Arc<Shared>, pool_rx: Receiver) -> Result<(), Error> {
    let mut in_flight: Option<tokio::task::JoinHandle<Submission>> = None;
    // Height of the in-flight submission. Used to filter duplicate-height quorums the pool
    // may surface while we're mid-submit (otherwise we'd stash twice for the same height).
    let mut in_flight_height: Option<Height> = None;
    // Lets a higher rival quorum replace the in-flight submission before it broadcasts.
    let mut in_flight_preempt: Option<Preemptable> = None;
    // Per-height re-injection budget for the unlock path (see `take_reinject_budget`).
    let mut reinject_budget: Option<(Height, u8)> = None;

    loop {
        // Compose an OptionFuture so we only poll the submission handle when one is in flight.
        let submission_fut = futures::future::OptionFuture::from(in_flight.as_mut());

        tokio::select! {
            biased;
            _ = shared.token.cancelled() => return Ok(()),

            // In-flight submission finished.
            Some(joined) = submission_fut => {
                in_flight = None;
                in_flight_height = None;
                in_flight_preempt = None;
                let submission = joined.map_err(Error::TaskJoin)?;
                handle_submission_result(
                    &shared,
                    &pool_rx,
                    &mut in_flight,
                    &mut in_flight_height,
                    &mut in_flight_preempt,
                    &mut reinject_budget,
                    submission,
                ).await;
            }

            // New quorum from the pool. Match on `Option` directly so a closed pool surfaces
            // explicitly — using the `Some(_) = pool_rx.recv()` shape silently disables this
            // arm forever when the last `Sender` drops, freezing the task on the cancellation
            // arm with no log.
            maybe_work = pool_rx.recv() => {
                let Some((quorum, permit)) = maybe_work else {
                    tracing::info!("📮 attestation pool closed — exiting validation loop");
                    return Ok(());
                };
                // If we're already submitting at this height, drop this fork on the floor — the
                // height is already locked by the in-flight submission, and re-stashing the same
                // height is wasted work. Use `mark_skipped`, NOT `mark_valid`: this fork was never
                // run through `aggregate_and_validate`, and `mark_valid` would overwrite
                // `digest_local` with this unvalidated (possibly different) digest and re-lock the
                // height. `mark_skipped` just removes the stray fork.
                if Some(quorum.height) == in_flight_height {
                    tracing::debug!(
                        height = quorum.height,
                        digest = ?quorum.digest,
                        "🪞 duplicate-height quorum while submitting — discarding"
                    );
                    pool_rx.mark_skipped(permit);
                    continue;
                }
                handle_quorum(
                    &shared,
                    &pool_rx,
                    &mut in_flight,
                    &mut in_flight_height,
                    &mut in_flight_preempt,
                    quorum,
                    permit,
                ).await?;
            }
        }
    }
}

// ----------------------------------- [ Handle a new quorum ] ---------------------------------- //

async fn handle_quorum(
    shared: &Arc<Shared>,
    pool_rx: &Receiver,
    in_flight: &mut Option<tokio::task::JoinHandle<Submission>>,
    in_flight_height: &mut Option<Height>,
    in_flight_preempt: &mut Option<Preemptable>,
    quorum: Quorum,
    permit: Permit,
) -> Result<(), Error> {
    let height = quorum.height;
    let digest = quorum.digest;
    tracing::info!(
        ?digest,
        height,
        votes = quorum.votes.len(),
        "🗳️ quorum reached"
    );

    let digest_local = pool_rx.digest_local();
    let agg = match aggregate_and_validate(shared, &quorum, digest_local).await {
        Ok(a) => a,
        Err(ValidationError::Invalid) => {
            tracing::warn!(?digest, height, "⛔ quorum invalid — dropping fork");
            pool_rx.mark_invalid(permit);
            shared.metrics.increase_invalid_attestation_count();
            return Ok(());
        }
        Err(ValidationError::AlreadyOnChain) => {
            // Another attestor's submission for this digest already landed — this is the
            // CANONICAL fork, observed via `contains_digest` before our finalized-watch caught
            // up. Mirror the post-submission `AttestationExists` outcome: lock the height to
            // this digest with `mark_valid` (rival forks are moot; the pool prunes everything
            // ≤ height when the `BlockAttested` event arrives) and submit nothing. Emphatically
            // NOT `mark_invalid`: tombstoning the winning digest would reject every later vote
            // for the canonical fork as `KnownInvalid` while leaving the height open to rivals.
            tracing::info!(
                ?digest,
                height,
                "✅ already attested on-chain (lost the pre-submission race)"
            );
            pool_rx.mark_valid(permit);
            return Ok(());
        }
        Err(ValidationError::NoLocalProof) => {
            // Quorum reached on a fork we don't have a proof for. We can't submit without
            // someone's continuity proof. Skip just this fork (without locking the height) so a
            // different fork at the same height can still be validated; we'll keep listening for
            // the matching-digest quorum we're producing locally.
            tracing::warn!(
                ?digest,
                height,
                "🙈 quorum digest has no matching local proof — skipping submission"
            );
            pool_rx.mark_skipped(permit);
            return Ok(());
        }
        Err(ValidationError::InsufficientVotes { got, threshold }) => {
            // Production owns the pool's quorum updates. This RPC result may predate a
            // membership/target refresh; writing it back could overwrite a newer, lower quorum
            // with an unreachable threshold. Defer just this fork to avoid a validation loop,
            // preserving its votes and leaving the height open for additional signers.
            tracing::warn!(
                ?digest,
                height,
                threshold,
                got,
                "🗳️ insufficient votes for observed threshold — awaiting votes or a committee refresh"
            );
            // `defer` ignores stale permits: if the committee or this fork changed while we
            // awaited the RPC, the updated fork must remain available for revalidation.
            pool_rx.defer(permit);
            return Ok(());
        }
        Err(ValidationError::External(e)) => return Err(e),
    };

    // A higher quorum anchored on the same digest as the in-flight one is its rival, not its
    // successor: the runtime only accepts a proof that extends the latest attested digest, so
    // whichever of the two lands first fails the other. Catch-up emits a whole descending range
    // per anchor and gossip can complete a lower height first; submitting it would cost the
    // higher one a failed commit and a re-formation round. Replace the in-flight submission
    // while it has not broadcast yet, and only while the shared anchor is still the latest
    // finalized digest: if anything finalized since (e.g. a peer landed the lower height), the
    // rival no longer extends it and is stashed instead, where `revalidate_stashed` drops it.
    let finalized = shared.latest_finalized_rx.borrow().map(|info| info.digest);
    let rival = in_flight_preempt.as_ref().filter(|preempt| {
        in_flight_height.is_some_and(|in_flight| agg.height > in_flight)
            && preempt.anchor.is_some()
            && preempt.anchor == finalized
            && preempt.anchor == quorum_anchor(&agg.attestation_signed)
    });
    let preempted = rival.is_some_and(Preemptable::preempt);
    if preempted {
        tracing::info!(
            ?digest,
            height,
            replaced = ?*in_flight_height,
            "⏫ higher quorum on the same anchor — replacing pending submission"
        );
        *in_flight = None;
    }

    if in_flight.is_none() {
        pool_rx.mark_valid(permit);
        *in_flight_height = Some(agg.height);
        let (handle, preempt) = spawn_submission(shared.clone(), agg);
        *in_flight = Some(handle);
        *in_flight_preempt = Some(preempt);
    } else {
        tracing::info!(?digest, height, "🗃️ stash for later");
        pool_rx.mark_for_later(
            permit,
            SignedQuorum {
                height: agg.height,
                digest: agg.digest,
                signed: agg.attestation_signed,
                votes: agg.votes,
            },
        );
    }
    Ok(())
}

// ----------------------------- [ Post-submission finalization ] ------------------------------- //

async fn handle_submission_result(
    shared: &Arc<Shared>,
    pool_rx: &Receiver,
    in_flight: &mut Option<tokio::task::JoinHandle<Submission>>,
    in_flight_height: &mut Option<Height>,
    in_flight_preempt: &mut Option<Preemptable>,
    reinject_budget: &mut Option<(Height, u8)>,
    submission: Submission,
) {
    let Submission {
        height,
        outcome,
        votes,
    } = submission;
    let unlock_if_unfinalized = should_unlock_if_unfinalized(&outcome);
    let finality_wait = match outcome {
        Outcome::RetryWindowClosed => LATE_COMMIT_GRACE,
        _ => common::constants::ATTESTATION_TIMEOUT,
    };
    // Set whenever we clear the validation lock for `height` below. Drives the held-vote
    // re-injection at the end: `mark_valid` deleted this height's fork at submit time, so an
    // unlocked height needs its votes back to reform the quorum (gossip won't redeliver them).
    let mut unlocked = false;
    match outcome {
        Outcome::Eligible {
            result: Ok(events), ..
        } => {
            if let Ok(Some(_)) = events
                .all_events_in_block()
                .find_last::<cc_client::cc3::attestation::events::BlockAttested>()
            {
                tracing::info!(height, "✅ submitted on-chain");
            }
        }
        Outcome::Eligible {
            result: Err(subxt::Error::Runtime(subxt::error::DispatchError::Module(err))),
        } => match err.as_root_error::<cc_client::cc3::Error>() {
            Ok(cc_client::cc3::Error::Attestation(
                cc_client::cc3::attestation::Error::AttestationExists,
            )) => {
                tracing::info!(height, "✅ already submitted (we lost the race)");
            }
            Ok(cc_client::cc3::Error::Attestation(
                cc_client::cc3::attestation::Error::MajorityNotReached,
            )) => {
                // The preemptive threshold check in `aggregate_and_validate` normally catches
                // this before submission. Reaching here means the chain's quorum flipped
                // *between* our fetch and the runtime's verification (≤1-block race) — either
                // input can move it, and the active set moves on chill/kick, not just at epoch
                // boundaries. Unlock the height so a future quorum can form; the held votes are
                // re-injected below (a raised threshold then defers them until enough peer votes
                // accumulate).
                tracing::warn!(
                    height,
                    "🔁 MajorityNotReached at runtime — chain-race window; unlocking height"
                );
                shared.pool_send.note_majority_not_reached(height);
                unlocked = true;
            }
            _ => {
                // A real runtime rejection (e.g. a continuity-proof error). Our extrinsic did
                // not land, so unlock the height: leaving `locally_validated_height` set would
                // reject all future votes there until some unrelated recovery. Re-injecting the
                // held votes lets a genuinely bad fork be re-validated and tombstoned
                // (`mark_invalid`) on the retry; the per-height re-injection budget bounds the
                // retries if the local check can't see why the runtime rejects it.
                tracing::warn!(
                    height,
                    ?err,
                    "⛔ runtime rejected submission — unlocking height"
                );
                shared.pool_send.note_majority_not_reached(height);
                unlocked = true;
            }
        },
        Outcome::Eligible {
            result: Err(subxt::Error::Transaction(subxt::error::TransactionError::Invalid(_))),
            ..
        } => {
            // Benign race: another attestor's extrinsic landed first, so the runtime invalidated
            // ours after broadcast (usually a stale nonce or duplicate-height check). Demote to
            // info so Grafana doesn't light up on a known harmless outcome.
            tracing::info!(
                height,
                "✅ already submitted (lost the race after broadcast)"
            );
        }
        Outcome::Eligible {
            result: Err(err), ..
        } => {
            // RPC/transport failure: the extrinsic didn't land. Unlock the height and re-inject
            // the held votes below so we can retry our own valid quorum rather than stay stuck
            // behind the validation lock waiting on peer-driven recovery.
            tracing::warn!(height, ?err, "⛔ submission rpc error — unlocking height");
            shared.pool_send.note_majority_not_reached(height);
            unlocked = true;
        }
        Outcome::Finalized => {
            tracing::info!(height, "✅ finalized externally");
        }
        Outcome::Unresolved | Outcome::RetryWindowClosed => {
            // Debug, not warn: every path that produces `Unresolved` already logs its own cause
            // at the appropriate level (bad-sig, exhausted retry window and watch timeout all
            // warn in `submit_one`; the benign txpool races log at info). Reaching here says
            // nothing new, and the actionable case — the height *not* finalizing after the
            // bounded wait below — has its own warn. Keeping this at warn made a self-healing
            // race (a same-nonce tx of ours still pending, code 1014) light up Grafana on every
            // attestation round; cf. the `TransactionError::Invalid` arm above, demoted for the
            // same reason.
            tracing::debug!(
                height,
                "❓ submission outcome unresolved — unlocking height unless it finalizes shortly"
            );
        }
    }

    // Wait briefly for this height to finalize on chain before pulling the next stash.
    wait_finalized(
        &shared.token,
        shared.latest_finalized_rx.clone(),
        height,
        finality_wait,
    )
    .await;

    // Unresolved/invalid outcome (timeout, txpool rejection, chilled skip, rpc failure): if the
    // height *still* hasn't finalized after the bounded wait, clear the local validation lock.
    // Leaving it set would reject every future vote at this height, blocking same-height retries
    // until an unrelated recovery path happened to clear it.
    if unlock_if_unfinalized {
        let finalized = shared
            .latest_finalized_rx
            .borrow()
            .map(|info| info.height >= height)
            .unwrap_or(false);
        if !finalized {
            tracing::info!(
                height,
                "🔓 height not finalized after unresolved submission — unlocking"
            );
            shared.pool_send.note_majority_not_reached(height);
            unlocked = true;
        }
    }

    // The runtime rejects every commit while a revert cleanup drains, so hold the stash drain and
    // the re-injection below until it ends rather than spend a submission and the budget on it.
    if unlocked {
        let last_heads = parking_lot::Mutex::new(None);
        wait_out_cleanup(&shared.token, height, || {
            read_cleanup_marker(shared, &last_heads)
        })
        .await;
        // The wait also ends on shutdown; a stopping attestor must not submit or re-inject.
        if shared.token.is_cancelled() {
            return;
        }
    }

    // Stashed quorums were validated against the threshold / active set *at stash time*; either
    // may have changed while the previous submission was in flight. Revalidate before
    // submitting — a stale aggregate is guaranteed to be rejected at runtime level
    // (`MajorityNotReached` / `InvalidBlsSignature`) and would only burn fees. Stale stashes are
    // dropped (their height is unlocked so a fresh quorum can form from gossip) and we move on
    // to the next stashed height.
    while let Some(stashed) = pool_rx.take_next_validated() {
        let stash_height = stashed.height;
        let stash_digest = stashed.digest;
        match revalidate_stashed(shared, stashed).await {
            Some(agg) => {
                tracing::info!(
                    digest = ?stash_digest, height = stash_height,
                    "🛫 submitting pre-validated stash"
                );
                *in_flight_height = Some(agg.height);
                let (handle, preempt) = spawn_submission(shared.clone(), agg);
                *in_flight = Some(handle);
                *in_flight_preempt = Some(preempt);
                break;
            }
            None => {
                tracing::info!(
                    digest = ?stash_digest, height = stash_height,
                    "🗑️ stashed quorum went stale while waiting — dropping and unlocking height"
                );
                shared.pool_send.note_majority_not_reached(stash_height);
            }
        }
    }

    // Re-inject the held votes for a height whose submission failed. `mark_valid` deleted this
    // fork when we started submitting, and gossipsub will not redeliver already-seen votes while
    // production emits each height only once — so without this the pool typically cannot reform
    // the quorum and the height stalls until an unrelated recovery.
    //
    // Deliberately *after* the stash drain: when a higher quorum H₂ was stashed via
    // `mark_for_later` while H was in flight, the lock sits at H₂ and `note_majority_not_reached(H)`
    // above was a no-op — re-injecting H here would hit the admissibility window (lower bound H₂)
    // and be dropped. The drain loop unlocks a stale H₂ first, so by now the lock reflects reality:
    // `Sender::send`'s own admissibility check then reforms H if it is genuinely open, or rejects
    // the votes when a higher in-flight stash already subsumes H via catch-up (nothing to reform).
    //
    // The per-height budget bounds retries so a fork the runtime persistently rejects (but local
    // validation accepts) can't spin forever; once exhausted we fall back to peer-driven /
    // catch-up recovery. Skipped when the height already finalized (nothing left to reform).
    if unlocked {
        let finalized = shared
            .latest_finalized_rx
            .borrow()
            .map(|info| info.height >= height)
            .unwrap_or(false);
        if !finalized && take_reinject_budget(reinject_budget, height) {
            reinject_votes(
                &shared.pool_send,
                &shared.gossip_tx,
                shared
                    .proof_cache
                    .local_data(height)
                    .map(|data| data.digest),
                height,
                votes,
            );
        }
    }
}

/// Re-check a stashed quorum against the *live* chain state immediately before submission: its
/// anchor must be the finalized digest, and its votes must pass [`revalidate_votes`].
async fn revalidate_stashed(shared: &Arc<Shared>, stashed: SignedQuorum) -> Option<Aggregated> {
    // Anchor check first (cheap, no RPC). A stash was continuity-validated *at stash time*,
    // where `validate_proof_chain`'s pipeline case accepts a proof tail linking to the
    // locally-validated-but-unfinalized prior digest (the submission that was in flight when we
    // stashed). If that submission never landed, this stash's proof is a guaranteed
    // `InvalidAttestationContinuityProofTail` at runtime level — submitting it burns fees and
    // delays the failed height's clean retry. Only submit when the anchor is the digest the
    // chain actually finalized; otherwise drop (the caller unlocks the height and the quorum
    // re-forms from gossip). A stash anchored on an *older* finalized attestation is dropped
    // too: the runtime only accepts a proof that extends the latest finalized digest.
    if stashed.height != shared.genesis {
        let anchor = quorum_anchor(&stashed.signed);
        let finalized = shared.latest_finalized_rx.borrow().map(|info| info.digest);
        match (anchor, finalized) {
            (Some(anchor), Some(finalized)) if anchor == finalized => {}
            _ => {
                tracing::warn!(
                    digest = ?stashed.digest,
                    height = stashed.height,
                    ?anchor,
                    ?finalized,
                    "⚓ stashed quorum's continuity anchor is not the finalized digest — dropping"
                );
                return None;
            }
        }
    }

    revalidate_votes(shared, stashed).await
}

/// Re-check the votes of a stashed or retried quorum against the *live* chain state:
///
/// 1. Drop votes whose signer left the active attestor set (the runtime filters `attestors` to
///    `ActiveAttestors`; a stale signer in the aggregate yields `InvalidBlsSignature`).
/// 2. Re-fetch the live quorum (`2/3+1` of `|ActiveAttestors|`) and require the surviving vote
///    count to still satisfy it (otherwise the runtime rejects with `MajorityNotReached`).
///
/// If signers were dropped but the quorum still stands, the BLS aggregate and attestor list are
/// rebuilt from the surviving votes. Returns `None` when the quorum no longer satisfies the live
/// threshold (or the threshold fetch was cancelled at shutdown) — the caller drops the quorum and
/// unlocks the height.
async fn revalidate_votes(shared: &Arc<Shared>, held: SignedQuorum) -> Option<Aggregated> {
    let chain_key = shared.chain_key;
    // `Client::quorum` reads the active set and the target from one storage snapshot. Deriving
    // from the target alone would overshoot on any chain whose target sits above the
    // active-attestor count and silently drop every stash.
    let threshold = crate::retry::with_retries(&shared.cc3, &shared.token, |cc3| async move {
        cc3.quorum(chain_key).await
    })
    .await
    .ok()? as usize;

    let votes: Vec<Vote> = held
        .votes
        .iter()
        .filter(|v| shared.bls_store.pubkey(v.attestor.account_id()).is_some())
        .cloned()
        .collect();

    if votes.len() < threshold {
        tracing::warn!(
            digest = ?held.digest,
            height = held.height,
            needed = threshold,
            got = votes.len(),
            "🗳️ held quorum below live threshold"
        );
        return None;
    }

    let mut signed = held.signed;
    if votes.len() < held.votes.len() {
        // Some signers went inactive — rebuild the aggregate from the surviving votes.
        let sigs = votes.iter().map(|v| v.signature_bls.0).collect::<Vec<_>>();
        let agg_sig = bls_signatures::aggregate(&sigs)
            .map_err(|err| tracing::warn!(?err, "bls re-aggregation of held quorum failed"))
            .ok()?;
        let agg_bytes = agg_sig.as_bytes();
        signed.signature = agg_bytes[..].first_chunk::<96>().copied()?;
        signed.attestors = votes.iter().map(|v| v.attestor.clone()).collect();
    }

    Some(Aggregated {
        height: held.height,
        digest: held.digest,
        attestation_signed: signed,
        votes,
    })
}

// ---------------------------- [ Aggregate + validate (submitter) ] ---------------------------- //

struct Aggregated {
    height: Height,
    digest: Digest,
    attestation_signed: common::types::AttestationSigned,
    votes: Vec<Vote>,
}

enum ValidationError {
    Invalid,
    /// The quorum's digest is already attested on-chain (`contains_digest`): another attestor's
    /// submission landed before our finalized-watch observed it. This is the *winning* digest —
    /// it must not be handled as `Invalid`, whose tombstone would reject every later vote for
    /// the canonical fork as `KnownInvalid` while leaving the height open to rival forks.
    AlreadyOnChain,
    NoLocalProof,
    /// The live quorum is higher than our vote count — submitting now would hit
    /// `MajorityNotReached` at runtime level. Bail before signing so we never burn fees/turns
    /// on an extrinsic the chain is guaranteed to reject; let the pool keep collecting until
    /// enough peer votes gossip in. Carries the observed `threshold` for logging; only production
    /// updates the pool's quorum, while the handler defers this fork until its state changes.
    InsufficientVotes {
        got: usize,
        threshold: u32,
    },
    External(Error),
}

async fn aggregate_and_validate(
    shared: &Arc<Shared>,
    quorum: &Quorum,
    digest_local: Option<Digest>,
) -> Result<Aggregated, ValidationError> {
    let height = quorum.height;
    let digest = quorum.digest;
    let chain_key = quorum.chain_key;

    // Pre-checks against runtime — each wrapped in the retry shim so transient WS blips don't
    // bubble up as task-fatal `ValidationError::External`s.
    let supported = crate::retry::with_retries(&shared.cc3, &shared.token, |cc3| async move {
        let r = cc3.api().runtime_api().at_latest().await?;
        r.call(
            cc_client::Client::runtime_api()
                .supported_chains_api()
                .is_chain_supported(chain_key),
        )
        .await
        .map_err(cc_client::Error::from)
    })
    .await
    .map_err(|e| ValidationError::External(Error::Rpc(e)))?;
    if !supported {
        return Err(ValidationError::Invalid);
    }

    let is_dup = crate::retry::with_retries(&shared.cc3, &shared.token, |cc3| async move {
        let r = cc3.api().runtime_api().at_latest().await?;
        r.call(
            cc_client::Client::runtime_api()
                .attestor_api()
                .contains_digest(chain_key, cc_client::H256(digest.0), height),
        )
        .await
        .map_err(cc_client::Error::from)
    })
    .await
    .map_err(|e| ValidationError::External(Error::Rpc(e)))?;
    if is_dup {
        return Err(ValidationError::AlreadyOnChain);
    }

    // Eligibility gate: drop votes whose signer has left the active attestor set since the vote
    // was pooled (election / chill / kick). The runtime filters the submitted `attestors` list
    // to the live `ActiveAttestors`; an aggregate containing an inactive signer would fail its
    // BLS check (`InvalidBlsSignature`) because the runtime-derived aggregate pubkey no longer
    // matches. `bls_store` is refreshed by production on every set change, so it reflects the
    // current membership.
    let votes_active: Vec<Vote> = quorum
        .votes
        .iter()
        .filter(|v| shared.bls_store.pubkey(v.attestor.account_id()).is_some())
        .cloned()
        .collect();
    if votes_active.len() < quorum.votes.len() {
        tracing::info!(
            ?digest,
            height,
            dropped = quorum.votes.len() - votes_active.len(),
            "🍂 dropped votes from signers no longer in the active set"
        );
    }

    // Threshold gate: refresh the live quorum from the chain and refuse to submit if we are now
    // under it. The pool's quorum count is captured at startup; if the active set gained members
    // since (an election), an under-threshold submission would be rejected at runtime level
    // (`MajorityNotReached`). Catch it here instead — fees are saved and the pool collects more
    // votes from gossip before the next emission.
    let threshold = crate::retry::with_retries(&shared.cc3, &shared.token, |cc3| async move {
        cc3.quorum(chain_key).await
    })
    .await
    .map_err(|e| ValidationError::External(Error::Rpc(e)))? as usize;
    if votes_active.len() < threshold {
        return Err(ValidationError::InsufficientVotes {
            got: votes_active.len(),
            threshold: threshold as u32,
        });
    }

    // Local proof lookup.
    let cached = shared
        .proof_cache
        .get(height, digest)
        .ok_or(ValidationError::NoLocalProof)?;

    // Head/tail/continuity validation (submitter only). `last_finalized` stays an `Option`
    // (height + digest) end to end: collapsing "no finalized attestation yet" into a zero
    // digest would reintroduce the sentinel ambiguity the runtime's own Option-based handling
    // avoids, and the height is needed to mirror the runtime's header-number continuity checks.
    let last_finalized: Option<(Height, cc_client::H256)> =
        crate::retry::with_retries(&shared.cc3, &shared.token, |cc3| async move {
            cc3.fetch_last_finalized(chain_key).await
        })
        .await
        .map_err(|e| ValidationError::External(Error::Rpc(e)))?
        .map(|(h, d)| (h, cc_client::H256(d.0)));

    validate_proof_chain(
        &cached,
        height,
        last_finalized,
        digest_local,
        shared.genesis,
    )
    .map_err(|_| ValidationError::Invalid)?;

    // BLS aggregate.
    let mut rng = rand::rngs::StdRng::from_os_rng();
    let mut votes = votes_active;
    votes.shuffle(&mut rng);

    let sigs = votes.iter().map(|v| v.signature_bls.0).collect::<Vec<_>>();
    let agg_sig =
        bls_signatures::aggregate(&sigs).map_err(|e| ValidationError::External(Error::Bls(e)))?;
    let agg_bytes = agg_sig.as_bytes();
    let bls_aggregate: [u8; 96] = agg_bytes[..]
        .first_chunk::<96>()
        .copied()
        .ok_or(ValidationError::Invalid)?;

    let attestors = votes.iter().map(|v| v.attestor.clone()).collect();
    let signed = attestor_primitives::SignedAttestation {
        attestation: cached.attestation_data,
        signature: bls_aggregate,
        attestors,
        continuity_proof: cached.continuity_proof,
    };

    Ok(Aggregated {
        height,
        digest,
        attestation_signed: signed,
        votes,
    })
}

/// Local mirror of the runtime's `validate_attestation_continuity`, run by the submitter before
/// burning fees on an extrinsic. Kept deliberately aligned with the runtime checks (digest AND
/// header-number continuity) — anything accepted here but rejected at runtime level costs a
/// wasted submission and a quorum re-formation round.
fn validate_proof_chain(
    cached: &crate::proof_cache::CachedProof,
    height: Height,
    last_finalized: Option<(Height, cc_client::H256)>,
    digest_local: Option<Digest>,
    genesis: Height,
) -> Result<(), ()> {
    let proof = &cached.continuity_proof;
    let data = &cached.attestation_data;

    if proof.is_empty() {
        // Only the true chain genesis is exempt from the direct-link check. Keying this on the
        // local start height would let a restarted node (start = last finalized + 1) locally
        // accept a malformed non-genesis empty-proof attestation that the runtime then rejects.
        if height == genesis {
            return Ok(());
        }
        // Direct-link path: runtime accepts an empty continuity proof when prev_digest matches
        // the latest finalized digest AND the height directly follows it (see
        // validate_attestation_continuity's header-number check). Requires a known finalized
        // attestation — `None` means the chain has nothing to link to and only genesis passes.
        let Some((last_height, last_digest)) = last_finalized else {
            return Err(());
        };
        if data.prev_digest().map(|d| cc_client::H256(d.0)) == Some(last_digest)
            && height == last_height.saturating_add(1)
        {
            return Ok(());
        }
        return Err(());
    }

    let start = proof.start_block_number(height);
    let head = proof.compute_continuity_digest(start);
    if Some(head) != data.prev_digest() {
        return Err(());
    }

    if let Some(tail) = proof.tail_prev_digest() {
        let tail_h256 = cc_client::H256(tail.0);
        match last_finalized {
            // Tail links to the finalized attestation/checkpoint: mirror the runtime's tail
            // header-number check — the proof's first block must directly follow it.
            Some((last_height, last_digest)) if tail_h256 == last_digest => {
                if start != last_height.saturating_add(1) {
                    return Err(());
                }
            }
            // Otherwise the tail must link to our own previously-validated digest (pipeline
            // case: the prior submission is still in flight / not yet observed finalized).
            _ => {
                if digest_local.map(|d| cc_client::H256(d.0)) != Some(tail_h256) {
                    return Err(());
                }
            }
        }
    }
    Ok(())
}

// ------------------------------------- [ Submission task ] ------------------------------------ //

struct Submission {
    height: Height,
    outcome: Outcome,
    /// The vote set we submitted with, kept for *every* outcome so the handler can re-inject
    /// them into the pool on any unlock path. `mark_valid` at submit time `split_off`s (deletes)
    /// the fork at this height, and gossipsub will not redeliver already-seen votes while
    /// production emits each height only once — so without re-injection an unlocked height often
    /// cannot reform its quorum locally and stalls until an unrelated recovery.
    votes: Vec<Vote>,
}

enum Outcome {
    /// We submitted. `result` is what the runtime returned.
    Eligible {
        result: Result<subxt::blocks::ExtrinsicEvents<subxt::SubstrateConfig>, subxt::Error>,
    },
    /// The height was *observed finalized* on chain (via the shared finalized watch) — the
    /// pipeline can safely move on, whatever happened to our own extrinsic.
    Finalized,
    /// We did not submit (chilled, txpool rejection, failed rpc) or stopped watching before an
    /// outcome was known (watch timeout). Finalization was NOT observed. The handler unlocks
    /// the height if it still hasn't finalized after the bounded wait, so future votes and
    /// quorums aren't rejected forever behind a stale validation lock.
    Unresolved,
    /// The pool slot was still taken when the retry window ran out. Like `Unresolved`, but we were
    /// already watching for the height to finalize during the window.
    RetryWindowClosed,
}

/// Max times the submitter will re-inject a single height's held votes after an unlock before
/// giving up and falling back to peer-driven / catch-up recovery. Bounds the retry loop for a
/// fork that passes local validation but is persistently rejected by the runtime (e.g. a
/// continuity error the local proof check does not catch).
const MAX_REINJECTS_PER_HEIGHT: u8 = 3;

/// How often to re-read the cleanup state: about one block in prod (15 s).
const CLEANUP_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15);

/// Give up waiting once the cleanup state has not moved for this long. Pruning only moves once per
/// cleared bucket (at most ~25 blocks), so this must stay above that.
const CLEANUP_NO_PROGRESS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Deadline for one cleanup-state read; a slow node is treated as "not in cleanup".
const CLEANUP_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// The first entry of each cleanup queue. The pallet drains one chain per block, so a chain
/// waiting behind another keeps its own state still while these move.
#[derive(Clone, Debug, PartialEq, Eq)]
struct QueueHeads {
    clearing: Option<Vec<u8>>,
    pruning: Option<u64>,
}

/// Where a draining cleanup stands. Two equal markers mean it made no progress in between.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CleanupMarker {
    /// `AttestationClearingCursors`: moves every block that drains.
    clearing_cursor: Option<Vec<u8>>,
    /// `CheckpointPruningStates::next_pivot`: moves once per cleared bucket.
    pruning_next_pivot: Option<u64>,
    /// `None` until the heads have been read once.
    queue_heads: Option<QueueHeads>,
}

/// `None` when this chain has no cleanup pending. Mirrors `Pallet::commit_blocked_by_cleanup`, so
/// a third blocking condition added there must be added here too.
fn cleanup_marker(
    clearing_cursor: Option<Vec<u8>>,
    pruning_next_pivot: Option<u64>,
    queue_heads: Option<QueueHeads>,
) -> Option<CleanupMarker> {
    (clearing_cursor.is_some() || pruning_next_pivot.is_some()).then_some(CleanupMarker {
        clearing_cursor,
        pruning_next_pivot,
        queue_heads,
    })
}

/// Keep the last heads that were read when a read fails, so a failure is never mistaken for the
/// heads moving.
fn carry_heads(
    read: Option<QueueHeads>,
    last_known: &parking_lot::Mutex<Option<QueueHeads>>,
) -> Option<QueueHeads> {
    let mut last_known = last_known.lock();
    if read.is_some() {
        *last_known = read;
    }
    last_known.clone()
}

/// Run one cleanup-state read under [`CLEANUP_READ_TIMEOUT`]. A failure or timeout is logged with
/// the consequence in `fallback` and yields `None`.
async fn bounded_read<T>(
    fallback: &str,
    read: impl std::future::Future<Output = Result<T, subxt::Error>>,
) -> Option<T> {
    match tokio::time::timeout(CLEANUP_READ_TIMEOUT, read).await {
        Ok(Ok(value)) => Some(value),
        Ok(Err(err)) => {
            tracing::warn!(?err, "cleanup state read failed — {fallback}");
            None
        }
        Err(_) => {
            tracing::warn!("cleanup state read timed out — {fallback}");
            None
        }
    }
}

/// Read the cleanup marker of this chain. If this chain's own state cannot be read the result is
/// `None` ("no cleanup", so the retry is not held). The queue heads only add a progress signal, so
/// when they cannot be read the last known ones are kept and the wait goes on.
async fn read_cleanup_marker(
    shared: &Shared,
    last_heads: &parking_lot::Mutex<Option<QueueHeads>>,
) -> Option<CleanupMarker> {
    let attestation = cc_client::cc3::storage().attestation();
    let (storage, cursor, pruning) = bounded_read("assuming no cleanup", async {
        let storage = shared.cc3.api().storage().at_latest().await?;
        let cursor = storage
            .fetch(&attestation.attestation_clearing_cursors(shared.chain_key))
            .await?;
        let pruning = storage
            .fetch(&attestation.checkpoint_pruning_states(shared.chain_key))
            .await?
            .map(|state| state.next_pivot);
        Ok((storage, cursor, pruning))
    })
    .await?;
    // Only a pending cleanup needs the queue heads.
    if cursor.is_none() && pruning.is_none() {
        return None;
    }
    let heads = bounded_read("keeping the last known queue heads", async {
        let clearing = storage
            .iter(attestation.attestation_clearing_cursors_iter())
            .await?
            .next()
            .await
            .transpose()?
            .map(|entry| entry.value);
        let pruning = storage
            .iter(attestation.checkpoint_pruning_states_iter())
            .await?
            .next()
            .await
            .transpose()?
            .map(|entry| entry.value.next_pivot);
        Ok(QueueHeads { clearing, pruning })
    })
    .await;
    cleanup_marker(cursor, pruning, carry_heads(heads, last_heads))
}

/// Poll `read_marker` until it reports no cleanup, shutdown is requested, or the marker has not
/// changed for [`CLEANUP_NO_PROGRESS_TIMEOUT`]. Returns immediately when no cleanup is active.
async fn wait_out_cleanup<M, F, Fut>(
    token: &tokio_util::sync::CancellationToken,
    height: Height,
    mut read_marker: F,
) where
    M: PartialEq,
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<M>>,
{
    let mut last: Option<M> = None;
    let mut last_progress = tokio::time::Instant::now();
    while let Some(marker) = read_marker().await {
        if last.is_none() {
            tracing::info!(
                height,
                "⏸️ commits are blocked by an on-chain cleanup — holding the retry until it drains"
            );
        }
        if last.as_ref() != Some(&marker) {
            last = Some(marker);
            last_progress = tokio::time::Instant::now();
        } else if last_progress.elapsed() >= CLEANUP_NO_PROGRESS_TIMEOUT {
            tracing::warn!(
                height,
                "⏰ cleanup made no progress for {CLEANUP_NO_PROGRESS_TIMEOUT:?} — retrying anyway"
            );
            return;
        }
        tokio::select! {
            _ = token.cancelled() => return,
            () = tokio::time::sleep(CLEANUP_POLL_INTERVAL) => {}
        }
    }
    if last.is_some() {
        tracing::info!(height, "▶️ cleanup drained — retrying");
    }
}

/// Consume one unit of a height's re-injection budget. Returns `true` while budget remains.
/// Single-slot by design: heights advance monotonically, so a new height resets the budget and
/// a persistently-failing height decrements until exhausted — O(1), no map to prune.
fn take_reinject_budget(state: &mut Option<(Height, u8)>, height: Height) -> bool {
    match state {
        Some((h, remaining)) if *h == height => {
            if *remaining == 0 {
                false
            } else {
                *remaining -= 1;
                true
            }
        }
        _ => {
            *state = Some((height, MAX_REINJECTS_PER_HEIGHT - 1));
            true
        }
    }
}

/// Push a submission's held votes back into the pool after an unlock. Goes through the normal
/// `Sender::send` path, so the active-set check, height-admissibility window (its lower bound
/// just dropped when the lock cleared), and `invalid` tombstones all still apply — a tombstoned
/// (bad) fork's votes are rejected here rather than re-forming the quorum we already lost.
///
/// After a rebuild the held votes may be for replaced blocks, so only those matching `local`, the
/// attestor's own current digest for the height, go back. While the rebuild has not reached the
/// height again there is nothing to compare with: the p2p task keeps them until it has.
fn reinject_votes(
    pool: &attestor_pool::Sender,
    gossip: &tokio::sync::mpsc::UnboundedSender<crate::vote::Gossip>,
    local: Option<Digest>,
    height: Height,
    votes: Vec<Vote>,
) {
    let Some(local) = local else {
        tracing::info!(
            height,
            held = votes.len(),
            "♻️ no local data after a rebuild; keeping held votes until it is back"
        );
        let _ = gossip.send(crate::vote::Gossip::Held(votes));
        return;
    };
    let mut accepted = 0usize;
    for vote in votes.iter().filter(|vote| vote.digest == local) {
        if let Some(Ok(())) = pool.send(vote.clone()) {
            accepted += 1;
        }
    }
    tracing::info!(
        height,
        accepted,
        held = votes.len(),
        "♻️ re-injected held votes after unlock so the pool can reform the quorum"
    );
}

fn should_unlock_if_unfinalized(outcome: &Outcome) -> bool {
    matches!(
        outcome,
        Outcome::Unresolved
            | Outcome::RetryWindowClosed
            | Outcome::Eligible {
                result: Err(subxt::Error::Transaction(
                    subxt::error::TransactionError::Invalid(_)
                )),
                ..
            }
    )
}

/// The digest a quorum's continuity proof extends: the proof tail's previous digest, or the
/// attestation's own `prev_digest` for an empty (direct-link) proof.
fn quorum_anchor(signed: &common::types::AttestationSigned) -> Option<Digest> {
    signed
        .continuity_proof
        .tail_prev_digest()
        .or_else(|| signed.prev_digest())
}

/// Whether the chain finalized something other than the quorum's anchor at or above the anchor's
/// height, so the proof can no longer extend it. A lower finalized height is not a conflict: the
/// anchor may be a pending parent, or the finalized watch may lag.
fn anchor_superseded(
    signed: &common::types::AttestationSigned,
    height: Height,
    finalized: Option<AttestationInfo>,
) -> bool {
    let start = signed.continuity_proof.start_block_number(height);
    finalized.is_some_and(|info| {
        info.height >= start.saturating_sub(1) && Some(info.digest) != quorum_anchor(signed)
    })
}

/// Submission states shared between the validation loop and a submission task.
const SUBMISSION_PENDING: u8 = 0;
const SUBMISSION_BROADCAST: u8 = 1;
const SUBMISSION_PREEMPTED: u8 = 2;

/// Handle on an in-flight submission that a higher rival quorum may still replace. The task
/// claims the broadcast with a compare-exchange from `PENDING` right before it signs, and
/// `preempt` claims the cancellation the same way, so exactly one side wins: a submission that
/// reached the txpool is never abandoned, and a preempted one never broadcasts.
struct Preemptable {
    anchor: Option<Digest>,
    state: Arc<AtomicU8>,
    abort: tokio::task::AbortHandle,
}

impl Preemptable {
    /// Cancel the submission if it has not started broadcasting. Returns whether it was
    /// cancelled.
    fn preempt(&self) -> bool {
        let preempted = self
            .state
            .compare_exchange(
                SUBMISSION_PENDING,
                SUBMISSION_PREEMPTED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok();
        if preempted {
            self.abort.abort();
        }
        preempted
    }
}

fn spawn_submission(
    shared: Arc<Shared>,
    agg: Aggregated,
) -> (tokio::task::JoinHandle<Submission>, Preemptable) {
    let anchor = quorum_anchor(&agg.attestation_signed);
    let state = Arc::new(AtomicU8::new(SUBMISSION_PENDING));
    let task_state = state.clone();
    let handle = tokio::spawn(async move {
        let height = agg.height;
        // Stash a copy of the votes — submit_one moves `agg`, but we need them in `Submission`
        // so the handler can re-inject on any unlock path.
        let votes = agg.votes.clone();
        let outcome = match submit_one(&shared, agg, &task_state).await {
            OutcomeInternal::Eligible(result) => Outcome::Eligible { result },
            OutcomeInternal::Finalized => Outcome::Finalized,
            OutcomeInternal::Unresolved => Outcome::Unresolved,
            OutcomeInternal::RetryWindowClosed => Outcome::RetryWindowClosed,
        };
        Submission {
            height,
            outcome,
            votes,
        }
    });
    let preempt = Preemptable {
        anchor,
        state,
        abort: handle.abort_handle(),
    };
    (handle, preempt)
}

/// The submit_one helper's local return type — same variants as `Outcome`. The held `votes` are
/// attached to `Submission` (not `Outcome`) at the spawn site.
enum OutcomeInternal {
    Eligible(Result<subxt::blocks::ExtrinsicEvents<subxt::SubstrateConfig>, subxt::Error>),
    Finalized,
    Unresolved,
    RetryWindowClosed,
}

async fn submit_one(
    shared: &Arc<Shared>,
    mut agg: Aggregated,
    state: &AtomicU8,
) -> OutcomeInternal {
    let height = agg.height;

    if !*shared.can_attest_rx.borrow() {
        // Deliberate skip, but nothing was observed finalized — Unresolved so the handler
        // unlocks the height and the pool keeps collecting for it (matters if we reactivate).
        tracing::info!(height, "⏳ chilled, skipping submission");
        return OutcomeInternal::Unresolved;
    }

    // Submit jitter (skipped for genesis). Every attestor submits on quorum — the
    // `PrevalidateAttestationCommit` runtime extension dedups the race at txpool admission and
    // evicts losers fee-free (they never reach dispatch), so there is no leader election to do
    // here. The jitter just spreads the otherwise-simultaneous burst of pool admissions + gossip
    // across a couple of seconds; we still bail early if the height finalizes while we wait.
    if height != shared.genesis {
        const SUBMIT_JITTER_MS: u64 = 3_000;
        let delay = std::time::Duration::from_millis(rand::random::<u64>() % SUBMIT_JITTER_MS);
        tracing::debug!(height, ?delay, "🎲 submit jitter");

        let mut rx = shared.latest_finalized_rx.clone();
        let deadline = tokio::time::Instant::now() + delay;
        loop {
            if rx
                .borrow()
                .map(|info| info.height >= height)
                .unwrap_or(false)
            {
                return OutcomeInternal::Finalized;
            }
            tokio::select! {
                // Shutdown / closed finalized watch: the height was never observed finalized,
                // so report Unresolved — Finalized here would skip the handler's unlock path
                // and leave the pool's validation lock set for a height that never landed.
                _ = shared.token.cancelled() => return OutcomeInternal::Unresolved,
                _ = tokio::time::sleep_until(deadline) => break,
                r = rx.changed() => {
                    if r.is_err() { return OutcomeInternal::Unresolved; }
                }
            }
        }

        if !*shared.can_attest_rx.borrow() {
            // Chilled while jittering — same reasoning as the pre-jitter chill check above.
            return OutcomeInternal::Unresolved;
        }
    }

    // Claim the broadcast. Fails only if a higher rival quorum preempted this submission while
    // it jittered; the validation loop has already dropped this task and moved on.
    if state
        .compare_exchange(
            SUBMISSION_PENDING,
            SUBMISSION_BROADCAST,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_err()
    {
        return OutcomeInternal::Unresolved;
    }

    // Submit.
    const POOL_INVALID_TX: i32 = 1010;
    // Txpool refused to admit our tx alongside an in-pool one ("Priority is too low"). That
    // in-pool tx is normally a *peer's* commit_attestation for the same attestation, not ours:
    // `PrevalidateAttestationCommit` tags every admitted commit with
    // `provides = (chain_key, digest)` precisely so the pool keeps one submission per
    // attestation and the every-attestor-submits race is deduplicated at admission. All copies
    // carry the same priority, and replacement needs strictly-greater priority, so whichever
    // attestor arrives first wins and the rest land here. Losing this race costs nothing: we are
    // rejected before fees, and the winner's stored `SignedAttestation` credits every signer in
    // `attestors`, including us. We keep retrying at `RESUBMIT_PAUSE` until that is settled:
    // once the winner's tx is in a block our copy is refused as stale (1010).
    const POOL_TOO_LOW_PRIORITY: i32 = 1014;
    // Pace the generic rpc-error retry arm. `Client::reconnect` succeeds instantly against a
    // healthy node (and a success resets its shared backoff), so without a pause a
    // deterministic rejection that isn't specially classified above would loop
    // submit → reconnect-ok → resubmit at ~50Hz until `submit_deadline`.
    const RESUBMIT_PAUSE: std::time::Duration = std::time::Duration::from_secs(2);

    // Bound the submit-retry loop as a whole. Transient RPC errors ride out via reconnect
    // within this window; a *deterministic* rejection (metadata drift, a proxy refusing the
    // method — anything that recurs after a successful reconnect) would otherwise loop
    // submit → reconnect-succeeds → resubmit forever, pinning validation: `in_flight` never
    // resolves, every new quorum is stashed via `mark_for_later` and never drained, and the
    // watchdog reads healthy the whole time because each round's reconnect succeeds. Bailing
    // `Unresolved` unlocks the height so a later quorum can retry (or a peer's submission
    // finalizes it externally).
    let submit_deadline = tokio::time::Instant::now() + common::constants::ATTESTATION_TIMEOUT;

    let mut waiting_for_slot = false;
    let mut retrying = false;
    let submit_handle = loop {
        // Eligibility, the active set or the threshold may have changed since the last attempt,
        // and a stale submission would only burn fees.
        if retrying {
            let quorum = SignedQuorum {
                height,
                digest: agg.digest,
                signed: agg.attestation_signed,
                votes: agg.votes,
            };
            let fresh =
                tokio::time::timeout_at(submit_deadline, revalidate_votes(shared, quorum)).await;
            let fresh = match fresh {
                Ok(Some(fresh)) => fresh,
                Ok(None) => {
                    tracing::info!(
                        height,
                        "🗑️ quorum went stale before the retry, not resubmitting"
                    );
                    return OutcomeInternal::Unresolved;
                }
                Err(_) => {
                    tracing::warn!(
                        height,
                        "⏰ retry window closed while re-checking the quorum"
                    );
                    return OutcomeInternal::Unresolved;
                }
            };
            agg = fresh;
            if !*shared.can_attest_rx.borrow() {
                tracing::info!(height, "⏳ chilled, skipping resubmission");
                return OutcomeInternal::Unresolved;
            }
            let finalized = *shared.latest_finalized_rx.borrow();
            if finalized.is_some_and(|info| info.height >= height) {
                return OutcomeInternal::Finalized;
            }
            if anchor_superseded(&agg.attestation_signed, height, finalized) {
                tracing::info!(
                    height,
                    ?finalized,
                    "⚓ another attestation finalized past the anchor, not resubmitting"
                );
                return OutcomeInternal::Unresolved;
            }
        }
        retrying = true;

        let call = cc_client::cc3::tx()
            .attestation()
            .commit_attestation(agg.attestation_signed.clone().into());
        match shared
            .cc3
            .api()
            .tx()
            .sign_and_submit_then_watch_default(&call, shared.signer.keypair())
            .await
        {
            Ok(h) => break h,
            Err(err) => {
                if let subxt::Error::Rpc(subxt::error::RpcError::ClientError(
                    subxt::ext::subxt_rpcs::Error::User(obj),
                )) = &err
                {
                    if obj.code == POOL_INVALID_TX {
                        // Substrate maps every txpool admission failure to JSON-RPC 1010 —
                        // both the benign "another attestor won, your duplicate is invalid"
                        // case and the dangerous "your signed extrinsic is structurally
                        // bad" case (BadProof / BadSignature, typically from a stale
                        // mortality anchor or runtime-version mismatch). The two demand
                        // opposite reactions: skip-and-move-on vs. force-reconnect-so-the-
                        // next-tx-uses-fresh-state. Disambiguate via the `data` field.
                        let detail = obj
                            .data
                            .as_ref()
                            .map(|raw| raw.get().trim_matches('"').to_owned())
                            .unwrap_or_default();
                        let detail_lc = detail.to_ascii_lowercase();
                        if detail_lc.contains("bad signature")
                            || detail_lc.contains("badproof")
                            || detail_lc.contains("bad proof")
                        {
                            tracing::warn!(
                                height,
                                code = obj.code,
                                %detail,
                                "🚫 prevalidation rejected"
                            );
                            return OutcomeInternal::Unresolved;
                        }
                        // Usually "another attestor won the race" — but that competing tx
                        // hasn't finalized yet, so classify as Unresolved: if it does land,
                        // the handler's bounded wait observes it; if not, the height is
                        // unlocked for a retry instead of staying locked forever.
                        tracing::info!(
                            height,
                            code = obj.code,
                            %detail,
                            "🚫 prevalidation rejected"
                        );
                        return OutcomeInternal::Unresolved;
                    }
                    if obj.code == POOL_TOO_LOW_PRIORITY {
                        // A peer's commit for this attestation, or a same-nonce tx of ours,
                        // holds the slot — see POOL_TOO_LOW_PRIORITY.
                        if !waiting_for_slot {
                            waiting_for_slot = true;
                            tracing::info!(
                                height,
                                code = obj.code,
                                "🚦 attestation already pending in txpool — retrying until it lands or leaves the pool"
                            );
                        }
                        if let Some(outcome) = wait_for_slot(
                            &shared.token,
                            shared.latest_finalized_rx.clone(),
                            height,
                            submit_deadline,
                            RESUBMIT_PAUSE,
                        )
                        .await
                        {
                            return outcome;
                        }
                        continue;
                    }
                }
                tracing::warn!(height, ?err, "submission rpc error");
                if reconnect(shared).await.is_err() {
                    return OutcomeInternal::Unresolved;
                }
                // Pace the loop (see RESUBMIT_PAUSE): reconnect succeeding proves the RPC is
                // healthy, which is exactly when an unclassified deterministic rejection would
                // otherwise spin.
                tokio::select! {
                    _ = shared.token.cancelled() => return OutcomeInternal::Unresolved,
                    () = tokio::time::sleep(RESUBMIT_PAUSE) => {}
                }
                // Cancellation during the retry loop: report Unresolved (mirrors the jitter
                // path) rather than spinning through shutdown.
                if shared.token.is_cancelled() {
                    return OutcomeInternal::Unresolved;
                }
                if tokio::time::Instant::now() >= submit_deadline {
                    tracing::warn!(
                        height,
                        "⏰ submit retry window exhausted without txpool acceptance — \
                         releasing the pipeline (height unlocked for a later quorum)"
                    );
                    return OutcomeInternal::Unresolved;
                }
            }
        }
    };

    // Race three signals so the pipeline can never be pinned by a hung submission watch:
    //   1. `wait_for_finalized_success()` — preferred-detail channel (returns the dispatch
    //      result so we can distinguish "we won" / "AttestationExists" / "MajorityNotReached"
    //      / etc.).
    //   2. cc3-stream observation of `BlockAttested(>=height)` via the shared finalized watch
    //      — the height landed externally; our own tx outcome is unknown, but we don't need
    //      to know to make pipeline progress.
    //   3. `ATTESTATION_TIMEOUT` backstop — guards the case where both upstream signals are
    //      stuck.
    // Note: if either of the non-`watch` arms wins, `submit_handle.wait_for_finalized_success()`
    // is dropped silently — but the *extrinsic itself* may still finalize on chain because the
    // node's txpool retains it independently of the watch. The nonce burns either way. The next
    // height's submission can race a still-in-mempool tx and surface as a `Future` (nonce gap)
    // or duplicate-nonce rejection on the next round; both paths self-recover via the
    // `bad_signature`/reconnect arm in `submit_one`.
    //
    // Levels differ between the two non-`watch` arms because their meanings differ. Arm 2 is the
    // expected outcome of losing the submit race — `PrevalidateAttestationCommit` tags commits
    // with `provides = (chain_key, digest)` so exactly one attestor's submission per attestation
    // is admitted, and the height finalizing from a peer's copy is the designed steady state. It
    // resolves to `Outcome::Finalized`, which is deliberately excluded from
    // `should_unlock_if_unfinalized` (no recovery is needed) and which the handler already
    // reports as `✅ finalized externally` at INFO — so this line is mechanism detail and logs at
    // DEBUG. Arm 3 keeps WARN: both upstream signals being stuck for `ATTESTATION_TIMEOUT` is
    // genuinely anomalous.
    let watch = submit_handle.wait_for_finalized_success();
    tokio::select! {
        result = watch => OutcomeInternal::Eligible(result),
        () = await_block_attested(shared, height) => {
            tracing::debug!(
                height,
                "📡 height observed finalized externally — releasing watch (our submitted tx may still land; nonce burns either way)"
            );
            OutcomeInternal::Finalized
        }
        () = tokio::time::sleep(common::constants::ATTESTATION_TIMEOUT) => {
            tracing::warn!(
                height,
                "🏃 submit watch timed out — unblocking pipeline (extrinsic may still finalize asynchronously; nonce burns either way)"
            );
            OutcomeInternal::Unresolved
        }
    }
}

/// Pause before retrying a submission whose pool slot is taken. `Some` ends the submission
/// instead: `height` finalized, the retry window closed, or we are shutting down.
async fn wait_for_slot(
    token: &tokio_util::sync::CancellationToken,
    mut finalized: tokio::sync::watch::Receiver<Option<AttestationInfo>>,
    height: Height,
    deadline: tokio::time::Instant,
    pause: std::time::Duration,
) -> Option<OutcomeInternal> {
    tokio::select! {
        biased;
        () = token.cancelled() => Some(OutcomeInternal::Unresolved),
        landed = finalized.wait_for(|info| info.as_ref().is_some_and(|i| i.height >= height)) => {
            Some(match landed {
                Ok(_) => OutcomeInternal::Finalized,
                Err(_) => OutcomeInternal::Unresolved,
            })
        }
        () = tokio::time::sleep_until(deadline) => {
            tracing::warn!(height, "⏰ txpool slot still taken at the end of the retry window");
            Some(OutcomeInternal::RetryWindowClosed)
        }
        () = tokio::time::sleep(pause) => None,
    }
}

/// Wait until the cc3 finalized-watch channel reports `info.height >= height`.
async fn await_block_attested(shared: &Arc<Shared>, height: Height) {
    let mut rx = shared.latest_finalized_rx.clone();
    if rx
        .borrow()
        .map(|info| info.height >= height)
        .unwrap_or(false)
    {
        return;
    }
    loop {
        tokio::select! {
            _ = shared.token.cancelled() => return,
            r = rx.changed() => {
                if r.is_err() { return; }
                if rx.borrow().map(|info| info.height >= height).unwrap_or(false) {
                    return;
                }
            }
        }
    }
}

/// Race a single `cc3.reconnect()` attempt against the shutdown token.
///
/// `Client::reconnect()` already owns the shared backoff (`Mutex<BackoffState>`) and a per-dial
/// timeout, so we don't add another retry layer here — a previous version wrapped this in
/// `tokio_retry::Retry`, which double-coordinated backoff and contradicted the unbounded-retry
/// design in `retry.rs` / the cc3 stream. Callers that need ride-out behaviour should call this
/// from inside `with_retries`; ad-hoc submission paths (which already loop on transient errors)
/// just want one attempt + cancellation.
async fn reconnect(shared: &Arc<Shared>) -> Result<(), ()> {
    tokio::select! {
        _ = shared.token.cancelled() => Err(()),
        r = shared.cc3.reconnect() => r.map_err(|err| {
            tracing::warn!(?err, "cc3 reconnect attempt failed");
        }),
    }
}

/// How long to still wait for `height` once the retry window has closed: a commit included right
/// at its end needs about two blocks (~15 s each in production) to finalize.
const LATE_COMMIT_GRACE: std::time::Duration = std::time::Duration::from_secs(30);

/// Wait up to `wait` for `height` to finalize, or for shutdown.
async fn wait_finalized(
    token: &tokio_util::sync::CancellationToken,
    mut rx: tokio::sync::watch::Receiver<Option<AttestationInfo>>,
    height: Height,
    wait: std::time::Duration,
) {
    if rx
        .borrow()
        .map(|info| info.height >= height)
        .unwrap_or(false)
    {
        return;
    }
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep_until(deadline) => {
                tracing::info!(height, "🏃 finalization timed out");
                return;
            }
            r = rx.changed() => {
                if r.is_err() { return; }
                if rx.borrow().map(|info| info.height >= height).unwrap_or(false) {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::Arc;

    use attestor_primitives::Digest;

    use super::{
        carry_heads, cleanup_marker, quorum_anchor, should_unlock_if_unfinalized,
        take_reinject_budget, validate_proof_chain, wait_finalized, wait_for_slot,
        wait_out_cleanup, AttestationInfo, Outcome, OutcomeInternal, Preemptable, QueueHeads,
        CLEANUP_NO_PROGRESS_TIMEOUT, CLEANUP_POLL_INTERVAL, LATE_COMMIT_GRACE,
        MAX_REINJECTS_PER_HEIGHT, SUBMISSION_BROADCAST, SUBMISSION_PENDING,
    };
    use crate::proof_cache::CachedProof;

    fn heads(clearing: &[u8], pruning: u64) -> Option<QueueHeads> {
        Some(QueueHeads {
            clearing: Some(clearing.to_vec()),
            pruning: Some(pruning),
        })
    }

    #[test]
    fn cleanup_marker_is_none_only_when_this_chain_has_no_cleanup_pending() {
        assert_eq!(cleanup_marker(None, None, None), None);
        // Another chain's cleanup does not block this chain's commits.
        assert_eq!(cleanup_marker(None, None, heads(&[1], 5)), None);
        assert!(cleanup_marker(Some(vec![1]), None, None).is_some());
        assert!(cleanup_marker(None, Some(0), None).is_some());
        // An empty cursor is still a pending cleanup.
        assert!(cleanup_marker(Some(vec![]), None, None).is_some());
    }

    #[test]
    fn cleanup_marker_changes_exactly_when_the_cleanup_moves() {
        let marker = |cursor: &[u8], pivot| cleanup_marker(Some(cursor.to_vec()), pivot, None);
        let before = marker(&[1, 2], Some(1000));
        assert_eq!(before, marker(&[1, 2], Some(1000)));
        assert_ne!(before, marker(&[1, 3], Some(1000)));
        assert_ne!(before, marker(&[1, 2], Some(2000)));
        assert_ne!(before, marker(&[1, 2], None));
    }

    // A chain queued behind another keeps its own state still while the head drains.
    #[test]
    fn cleanup_marker_changes_when_only_the_queue_head_moves() {
        let queued = |heads| cleanup_marker(Some(vec![1, 2]), Some(1000), heads);
        assert_ne!(queued(heads(&[7], 9)), queued(heads(&[8], 9)));
        assert_ne!(queued(heads(&[7], 9)), queued(heads(&[7], 10)));
        assert_eq!(queued(heads(&[7], 9)), queued(heads(&[7], 9)));
    }

    // A failed head read must neither end the wait nor look like the heads moving.
    #[test]
    fn a_failed_head_read_keeps_the_last_known_heads() {
        let last = parking_lot::Mutex::new(None);
        // Nothing known yet: a failure stays unknown.
        assert_eq!(carry_heads(None, &last), None);
        assert_eq!(carry_heads(heads(&[7], 9), &last), heads(&[7], 9));
        // A failure after a success carries the last heads forward...
        assert_eq!(carry_heads(None, &last), heads(&[7], 9));
        // ...so the marker equals the one from the successful read, and a real move still shows.
        let marker = |heads| cleanup_marker(Some(vec![1]), None, heads);
        assert_eq!(marker(carry_heads(None, &last)), marker(heads(&[7], 9)));
        assert_ne!(
            marker(carry_heads(heads(&[8], 9), &last)),
            marker(heads(&[7], 9))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn wait_out_cleanup_returns_at_once_when_no_cleanup_is_active() {
        let token = tokio_util::sync::CancellationToken::new();
        let start = tokio::time::Instant::now();
        wait_out_cleanup(&token, 7, || async { None::<u32> }).await;
        assert_eq!(start.elapsed(), std::time::Duration::ZERO);
    }

    // A cleanup rejection followed by recovery: the retry is held while the cleanup drains and
    // released on the first read that reports it done.
    #[tokio::test(start_paused = true)]
    async fn wait_out_cleanup_holds_the_retry_until_the_cleanup_drains() {
        let token = tokio_util::sync::CancellationToken::new();
        let reads = std::sync::atomic::AtomicU32::new(0);
        let start = tokio::time::Instant::now();
        wait_out_cleanup(&token, 7, || {
            let n = reads.fetch_add(1, Ordering::SeqCst);
            async move { (n < 3).then_some(n) }
        })
        .await;
        assert_eq!(reads.load(Ordering::SeqCst), 4);
        assert_eq!(start.elapsed(), 3 * CLEANUP_POLL_INTERVAL);
    }

    #[tokio::test(start_paused = true)]
    async fn wait_for_slot_retries_until_the_height_lands_or_the_window_closes() {
        let token = tokio_util::sync::CancellationToken::new();
        let (tx, rx) = tokio::sync::watch::channel(None);
        let pause = std::time::Duration::from_secs(2);
        let start = tokio::time::Instant::now();
        let deadline = start + 10 * pause;
        let wait = |deadline| wait_for_slot(&token, rx.clone(), 7, deadline, pause);
        let landed = |height| {
            Some(AttestationInfo {
                height,
                digest: Digest::zero(),
            })
        };

        // Slot still taken, and a lower height landing changes nothing: retry after the pause.
        tx.send_replace(landed(6));
        assert!(wait(deadline).await.is_none());
        assert_eq!(start.elapsed(), pause);

        assert!(matches!(
            wait(tokio::time::Instant::now()).await,
            Some(OutcomeInternal::RetryWindowClosed)
        ));

        tx.send_replace(landed(7));
        assert!(matches!(
            wait(deadline).await,
            Some(OutcomeInternal::Finalized)
        ));

        token.cancel();
        assert!(matches!(
            wait(deadline).await,
            Some(OutcomeInternal::Unresolved)
        ));
    }

    // A commit that lands just after the retry window closed is still seen; one that never lands
    // costs only the grace.
    #[tokio::test(start_paused = true)]
    async fn wait_finalized_sees_a_late_commit_and_gives_up_after_the_grace() {
        let token = tokio_util::sync::CancellationToken::new();
        let (tx, rx) = tokio::sync::watch::channel(None);
        let start = tokio::time::Instant::now();
        let lands_after = LATE_COMMIT_GRACE / 2;
        tokio::join!(
            wait_finalized(&token, rx.clone(), 7, LATE_COMMIT_GRACE),
            async {
                tokio::time::sleep(lands_after).await;
                tx.send_replace(Some(AttestationInfo {
                    height: 7,
                    digest: Digest::zero(),
                }));
            }
        );
        assert_eq!(start.elapsed(), lands_after);

        let start = tokio::time::Instant::now();
        wait_finalized(&token, rx, 8, LATE_COMMIT_GRACE).await;
        assert_eq!(start.elapsed(), LATE_COMMIT_GRACE);
    }

    // A long cleanup that keeps moving is waited out however long it takes.
    #[tokio::test(start_paused = true)]
    async fn wait_out_cleanup_keeps_waiting_while_the_cleanup_makes_progress() {
        let token = tokio_util::sync::CancellationToken::new();
        let reads = std::sync::atomic::AtomicU32::new(0);
        let drains_after = 5 * (CLEANUP_NO_PROGRESS_TIMEOUT.as_secs() as u32);
        let start = tokio::time::Instant::now();
        wait_out_cleanup(&token, 7, || {
            let n = reads.fetch_add(1, Ordering::SeqCst);
            async move { (n < drains_after).then_some(n) }
        })
        .await;
        assert_eq!(reads.load(Ordering::SeqCst), drains_after + 1);
        assert!(start.elapsed() > 5 * CLEANUP_NO_PROGRESS_TIMEOUT);
    }

    #[tokio::test(start_paused = true)]
    async fn wait_out_cleanup_gives_up_when_the_cleanup_stops_moving() {
        let token = tokio_util::sync::CancellationToken::new();
        let start = tokio::time::Instant::now();
        wait_out_cleanup(&token, 7, || async { Some(1u32) }).await;
        let elapsed = start.elapsed();
        assert!(elapsed >= CLEANUP_NO_PROGRESS_TIMEOUT);
        assert!(elapsed < CLEANUP_NO_PROGRESS_TIMEOUT + CLEANUP_POLL_INTERVAL);
    }

    // Progress resets the window: a stall that begins after some movement is measured from the
    // last change, not from the start of the wait.
    #[tokio::test(start_paused = true)]
    async fn wait_out_cleanup_measures_the_stall_from_the_last_change() {
        let token = tokio_util::sync::CancellationToken::new();
        let reads = std::sync::atomic::AtomicU32::new(0);
        let start = tokio::time::Instant::now();
        wait_out_cleanup(&token, 7, || {
            let n = reads.fetch_add(1, Ordering::SeqCst);
            async move { Some(n.min(10)) }
        })
        .await;
        let elapsed = start.elapsed();
        assert!(elapsed >= 10 * CLEANUP_POLL_INTERVAL + CLEANUP_NO_PROGRESS_TIMEOUT);
        assert!(
            elapsed
                < 10 * CLEANUP_POLL_INTERVAL + CLEANUP_NO_PROGRESS_TIMEOUT + CLEANUP_POLL_INTERVAL
        );
    }

    #[tokio::test(start_paused = true)]
    async fn wait_out_cleanup_stops_on_shutdown() {
        let token = tokio_util::sync::CancellationToken::new();
        token.cancel();
        let start = tokio::time::Instant::now();
        wait_out_cleanup(&token, 7, || async { Some(1u32) }).await;
        assert_eq!(start.elapsed(), std::time::Duration::ZERO);
    }

    fn cached(prev: Option<Digest>) -> CachedProof {
        CachedProof {
            attestation_data: attestor_primitives::AttestationData::new(
                1u64,
                2,
                Digest::from([0xAA; 32]),
                sp_core::H256::from([0xBB; 32]),
                prev,
            ),
            continuity_proof: Default::default(),
        }
    }

    #[test]
    fn held_votes_wait_while_a_rebuild_has_no_local_data() {
        use super::reinject_votes;
        let account = |n| cc_client::AccountId32::from([n; 32]);
        let (pool, _rx) = attestor_pool::attestation_pool(attestor_pool::Config {
            attestors: (1..4).map(account).collect(),
            quorum: std::num::NonZero::new(3).unwrap(),
            attestation_interval: std::num::NonZero::new(1).unwrap(),
            start_height: 0,
            max_catchup: std::num::NonZero::new(1_000).unwrap(),
            start_digest: None,
            start_height_finalized: None,
            metrics: Box::new(attestor_pool::NoMetrics),
        });
        let (gossip, mut sent) = tokio::sync::mpsc::unbounded_channel();
        let vote = |n: u8| attestor_pool::Vote {
            chain_key: 1,
            height: 7,
            digest: Digest::from([0xAA; 32]),
            attestor: attestor_primitives::AttestorId::from_public([n; 32]),
            signature_bls: attestor_primitives::bls::WrapEncode(
                bls_signatures::PrivateKey::new([n; 32]).sign([0u8; 1]),
            ),
        };
        let votes = || vec![vote(1), vote(2)];

        // Cleared by a rebuild: nothing to compare with, so every vote is kept.
        reinject_votes(&pool, &gossip, None, 7, votes());
        assert!(matches!(
            sent.try_recv(),
            Ok(crate::vote::Gossip::Held(held)) if held.len() == 2
        ));

        // The rebuild came to another digest: the votes are for replaced blocks.
        reinject_votes(&pool, &gossip, Some(Digest::from([0xBB; 32])), 7, votes());
        assert!(sent.try_recv().is_err());

        // Same digest: back into the pool, which now knows them.
        reinject_votes(&pool, &gossip, Some(Digest::from([0xAA; 32])), 7, votes());
        assert!(sent.try_recv().is_err());
        assert!(matches!(pool.send(vote(1)), Some(Err(_))));
    }

    #[test]
    fn invalid_transaction_unlocks_if_competing_finalization_never_arrives() {
        let outcome = Outcome::Eligible {
            result: Err(subxt::Error::Transaction(
                subxt::error::TransactionError::Invalid("stale transaction".into()),
            )),
        };
        assert!(should_unlock_if_unfinalized(&outcome));
        assert!(should_unlock_if_unfinalized(&Outcome::Unresolved));
        assert!(!should_unlock_if_unfinalized(&Outcome::Finalized));
    }

    fn pending_submission() -> (tokio::task::JoinHandle<()>, Preemptable) {
        let handle = tokio::spawn(std::future::pending::<()>());
        let preempt = Preemptable {
            anchor: Some(Digest::from([0x11; 32])),
            state: Arc::new(AtomicU8::new(SUBMISSION_PENDING)),
            abort: handle.abort_handle(),
        };
        (handle, preempt)
    }

    /// A submission still in its jitter is cancelled by a rival quorum, and cannot claim the
    /// broadcast afterwards.
    #[tokio::test]
    async fn preempt_cancels_a_pending_submission() {
        let (handle, preempt) = pending_submission();
        assert!(preempt.preempt());
        assert!(handle.await.unwrap_err().is_cancelled());
        assert!(preempt
            .state
            .compare_exchange(
                SUBMISSION_PENDING,
                SUBMISSION_BROADCAST,
                Ordering::AcqRel,
                Ordering::Acquire
            )
            .is_err());
    }

    /// Once the task has claimed the broadcast its extrinsic may already be in the txpool, so a
    /// rival quorum must not abandon it.
    #[tokio::test]
    async fn preempt_leaves_a_broadcast_submission_alone() {
        let (handle, preempt) = pending_submission();
        preempt.state.store(SUBMISSION_BROADCAST, Ordering::Release);
        assert!(!preempt.preempt());
        assert!(!handle.is_finished());
        handle.abort();
    }

    #[test]
    fn quorum_anchor_falls_back_to_prev_digest_for_an_empty_proof() {
        let prev = Digest::from([0x22; 32]);
        let signed = attestor_primitives::SignedAttestation {
            attestation: cached(Some(prev)).attestation_data,
            signature: [0u8; 96],
            attestors: vec![],
            continuity_proof: Default::default(),
        };
        assert_eq!(quorum_anchor(&signed), Some(prev));
    }

    #[test]
    fn anchor_is_superseded_only_by_another_digest_at_or_above_its_height() {
        let anchor = Digest::from([0x22; 32]);
        let other = Digest::from([0x33; 32]);
        let mut signed = attestor_primitives::SignedAttestation {
            attestation: cached(Some(anchor)).attestation_data,
            signature: [0u8; 96],
            attestors: vec![],
            continuity_proof: Default::default(),
        };
        let superseded = |signed: &_, height, digest| {
            super::anchor_superseded(signed, 10, Some(AttestationInfo { height, digest }))
        };

        // An empty proof puts the anchor at height 9.
        assert!(!super::anchor_superseded(&signed, 10, None));
        assert!(!superseded(&signed, 9, anchor));
        // The parent is still pending, or the watch lags.
        assert!(!superseded(&signed, 8, other));
        assert!(superseded(&signed, 9, other));

        // Three proof blocks put it at height 6.
        signed.continuity_proof = attestor_primitives::block::ContinuityProof {
            lower_endpoint_digest: anchor,
            roots: vec![Digest::zero(); 3],
        };
        assert!(!superseded(&signed, 6, anchor));
        assert!(!superseded(&signed, 5, other));
        assert!(superseded(&signed, 6, other));
        assert!(superseded(&signed, 7, other));
    }

    #[test]
    fn reinject_budget_bounds_retries_per_height_and_resets_on_advance() {
        const _: () = assert!(MAX_REINJECTS_PER_HEIGHT >= 1);
        let mut state = None;

        // A single persistently-failing height gets exactly MAX_REINJECTS_PER_HEIGHT grants,
        // then is refused — so a fork the runtime keeps rejecting can't spin forever.
        for i in 0..MAX_REINJECTS_PER_HEIGHT {
            assert!(
                take_reinject_budget(&mut state, 100),
                "grant {i} should be allowed"
            );
        }
        assert!(
            !take_reinject_budget(&mut state, 100),
            "budget for height 100 must be exhausted"
        );
        assert!(
            !take_reinject_budget(&mut state, 100),
            "still exhausted on repeat"
        );

        // Advancing to a new height resets the budget (heights advance monotonically, so the
        // old counter is irrelevant once the chain moves on).
        assert!(take_reinject_budget(&mut state, 101));
        // ...and the fresh height gets its full allotment too.
        for _ in 1..MAX_REINJECTS_PER_HEIGHT {
            assert!(take_reinject_budget(&mut state, 101));
        }
        assert!(!take_reinject_budget(&mut state, 101));
    }

    #[test]
    fn empty_proof_allowed_at_genesis() {
        let cached = cached(None);
        assert!(validate_proof_chain(&cached, 0, None, None, 0).is_ok());
    }

    #[test]
    fn empty_proof_allowed_on_direct_link_to_last_finalized() {
        let prev = Digest::from([0x11; 32]);
        let last_finalized = Some((1, cc_client::H256(prev.0)));
        let cached = cached(Some(prev));
        assert!(validate_proof_chain(&cached, 2, last_finalized, None, 0).is_ok());
    }

    #[test]
    fn empty_proof_rejected_when_prev_digest_does_not_match_last_finalized() {
        let cached = cached(Some(Digest::from([0x11; 32])));
        let last_finalized = Some((1, cc_client::H256::from([0x22; 32])));
        assert!(validate_proof_chain(&cached, 2, last_finalized, None, 0).is_err());
    }

    #[test]
    fn empty_proof_rejected_at_non_genesis_without_prev_digest() {
        let cached = cached(None);
        assert!(validate_proof_chain(&cached, 2, None, None, 0).is_err());
    }

    /// Runtime enforces `height == prev_header_number + 1` on the direct-link path; the local
    /// check must too — a matching digest at a non-adjacent height is still rejected on-chain.
    #[test]
    fn empty_proof_rejected_when_height_does_not_directly_follow_last_finalized() {
        let prev = Digest::from([0x11; 32]);
        let last_finalized = Some((1, cc_client::H256(prev.0)));
        let cached = cached(Some(prev));
        assert!(validate_proof_chain(&cached, 3, last_finalized, None, 0).is_err());
    }

    /// Non-genesis attestation with an empty proof cannot link to anything when the chain has no
    /// finalized attestation — the zero-digest sentinel must not sneak it through.
    #[test]
    fn empty_proof_rejected_at_non_genesis_when_nothing_finalized() {
        let prev = Digest::from([0x11; 32]);
        let cached = cached(Some(prev));
        assert!(validate_proof_chain(&cached, 2, None, None, 0).is_err());
    }

    fn cached_with_proof(height: attestor_primitives::Height, tail: Digest) -> CachedProof {
        // One-root proof covering block `height - 1`, chaining from `tail`.
        let root = sp_core::H256::from([0xCC; 32]);
        let proof =
            attestor_primitives::block::ContinuityProof::new(sp_core::H256(tail.0), vec![root]);
        let head = proof.compute_continuity_digest(height - 1);
        CachedProof {
            attestation_data: attestor_primitives::AttestationData::new(
                1u64,
                height,
                Digest::from([0xAA; 32]),
                sp_core::H256::from([0xBB; 32]),
                Some(Digest::from(head.0)),
            ),
            continuity_proof: proof,
        }
    }

    /// Tail links to the finalized digest at the right height (proof starts directly after it).
    #[test]
    fn proof_tail_accepted_when_it_directly_follows_last_finalized() {
        let tail = Digest::from([0x11; 32]);
        let cached = cached_with_proof(10, tail);
        // Proof covers block 9, so the finalized attestation must sit at height 8.
        let last_finalized = Some((8, cc_client::H256(tail.0)));
        assert!(validate_proof_chain(&cached, 10, last_finalized, None, 0).is_ok());
    }

    /// Runtime verifies the tail's expected header number; a tail digest matching the finalized
    /// digest at the wrong height must be rejected locally too.
    #[test]
    fn proof_tail_rejected_when_finalized_height_does_not_match() {
        let tail = Digest::from([0x11; 32]);
        let cached = cached_with_proof(10, tail);
        // Finalized attestation claims height 5, but the proof starts at block 9.
        let last_finalized = Some((5, cc_client::H256(tail.0)));
        assert!(validate_proof_chain(&cached, 10, last_finalized, None, 0).is_err());
    }

    /// Pipeline case: the tail may link to our previously-validated (not yet finalized) digest.
    #[test]
    fn proof_tail_accepted_when_it_links_to_local_digest() {
        let tail = Digest::from([0x33; 32]);
        let cached = cached_with_proof(10, tail);
        let last_finalized = Some((5, cc_client::H256::from([0x22; 32])));
        assert!(validate_proof_chain(&cached, 10, last_finalized, Some(tail), 0).is_ok());
    }
}
