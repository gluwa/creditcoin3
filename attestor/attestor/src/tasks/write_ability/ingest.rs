//! Incoming message-vote validation + counting (confluence §5.3, §6.5).
//!
//! Called inline by the existing block-attestation p2p task for every gossip frame on the
//! `{chain_key}/message-votes/v1` topic — we piggyback on the same swarm, peers, and discovery as
//! block attestation, adding only the second topic. The decision returned maps straight onto a
//! gossipsub `MessageAcceptance`:
//!
//! * **Reject** — provably invalid: undecodable, wrong chain key, unrecoverable signature. Never
//!   propagate; feeds gossipsub's P4 penalty.
//! * **Ignore** — valid but redundant (duplicate signer), not-yet-chain-seen (allowlist miss),
//!   or from a signer outside *our view* of the active set (which may simply lag the on-chain
//!   EOAValidator — set-membership is state-dependent, not provable message invalidity, and
//!   Rejecting it would P4-graylist honest attestors under set-refresh lag): don't count, don't
//!   propagate, but don't penalise the sender. A vote whose advertised signer is outside our
//!   view returns [`Acceptance::NonMember`] instead, a non-canonical signature encoding
//!   [`Acceptance::NonCanonical`], and a signer that does not match under our domain
//!   [`Acceptance::SignerMismatch`], so the p2p task can account for the relaying peer.
//! * **Accept** — valid, authorized, chain-seen, newly counted. `reached_threshold` is true exactly
//!   on the transition that meets 2N/3+1.

use std::time::Instant;

use alloy::primitives::{Address, B256};

use write_ability::envelope::MessageVote;

use super::aggregator::VoteOutcome;
use super::signing::{is_canonical, recover_signer};
use super::MessageVoteState;

/// Validation decision for an incoming gossip frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acceptance {
    Accept {
        reached_threshold: bool,
        message_id: B256,
    },
    Ignore,
    /// Ignore, because the advertised signer is outside our view of the attestor set. Decided
    /// before signature recovery; the caller charges the relaying peer for it.
    NonMember,
    /// Ignore, because the signature is not the one encoding the destination accepts. Decided
    /// before signature recovery, so it costs a byte comparison and is not charged: nodes without
    /// this check still relay such copies.
    NonCanonical,
    /// Ignore, because the signature does not recover to the advertised signer under our domain.
    /// The caller charges the relaying peer, and Rejects past that peer's allowance.
    SignerMismatch,
    Reject,
}

/// Validate and (if admissible) count an incoming message-vote frame.
pub fn validate_and_count(
    state: &MessageVoteState,
    our_chain_key: u64,
    bytes: &[u8],
) -> Acceptance {
    // Governance may pause message attestation while the p2p task remains alive for block votes.
    let governance = state.destination_chain_key.read();
    if governance.is_none() {
        return Acceptance::Ignore;
    }
    let Ok(vote) = MessageVote::decode_bytes(bytes) else {
        tracing::warn!("⛔ undecodable message vote — rejecting");
        return Acceptance::Reject;
    };
    if vote.chain_key != our_chain_key {
        tracing::warn!(
            vote.chain_key,
            "🌐 wrong chain key on message vote — rejecting"
        );
        return Acceptance::Reject;
    }

    // Screen on the advertised signer before paying for recovery: a non-member vote is dropped for
    // the cost of a set lookup. A vote that names a member is still recovered below, and a forged
    // `signer` there is Rejected. Ignore, NOT Reject, for a non-member: `active_set` is our locally
    // polled view of the on-chain EOAValidator set (30s cadence). Under set-refresh lag an honest,
    // just-added attestor would otherwise collect P4 penalties (~10 min graylist; scores retained
    // across disconnects). No per-vote log: anyone on the topic can send these. An empty view means
    // the first set poll has not landed yet (the on-chain set is never empty): Ignore without
    // charging the relay, which could not have known.
    {
        let active_set = state.active_set.read();
        if active_set.is_empty() {
            return Acceptance::Ignore;
        }
        if !active_set.contains(&Address::from(vote.signer)) {
            return Acceptance::NonMember;
        }
    }

    // Only the encoding the destination accepts is counted, so a re-encoded copy of a member's vote
    // can neither take that member's slot nor be relayed in place of the original. Ignore, NOT
    // Reject: nodes without this check still relay such copies, and Reject would penalize them.
    if !is_canonical(&vote.signature) {
        tracing::debug!("🔏 non-canonical message-vote signature — ignoring");
        return Acceptance::NonCanonical;
    }

    let message_id = B256::from(vote.message_id);

    // Without a resolved EIP-712 domain there is no digest to recover against. Ignore rather than
    // Reject: the vote may be perfectly valid and our own view is what is missing.
    let Some(domain) = *state.vote_domain.read() else {
        tracing::debug!(%message_id, "message-vote domain unresolved — ignoring vote");
        return Acceptance::Ignore;
    };

    // Recover the signer from the signature and require it to match the advertised `signer` field,
    // already screened for set membership above, so a forged `signer` is never trusted.
    let recovered = match recover_signer(&domain.digest(message_id), &vote.signature) {
        Ok(addr) => addr,
        Err(err) => {
            tracing::warn!(%err, "🔏 unrecoverable message-vote signature — rejecting");
            return Acceptance::Reject;
        }
    };
    // Ignore, NOT Reject: the vote carries no domain, so a vote signed under another valid domain
    // (a node whose view of the destination validator differs from ours) looks exactly like a
    // forgery here. Rejecting would penalize the honest neighbour that relayed it.
    if recovered.into_array() != vote.signer {
        tracing::debug!("🔏 message-vote signer mismatch — ignoring");
        return Acceptance::SignerMismatch;
    }

    // Chain-first allowlist + dedup live in the aggregator.
    match state
        .aggregator
        .lock()
        .add_vote(vote.message_id, recovered, Instant::now())
    {
        VoteOutcome::Accepted { reached_threshold } => Acceptance::Accept {
            reached_threshold,
            message_id,
        },
        VoteOutcome::Duplicate => Acceptance::Ignore,
        VoteOutcome::NotIndexed => {
            tracing::debug!(%message_id, "🚮 vote for unindexed message — dropping");
            Acceptance::Ignore
        }
    }
}

/// Record that a message reached the delivery threshold. Relayers perform the actual on-chain
/// delivery; the attestor only surfaces the milestone for observability.
pub fn note_threshold(chain_key: u64, message_id: &B256) {
    tracing::info!(
        chain_key,
        %message_id,
        "🎯 message vote reached 2/3+1 — ready for relayer delivery"
    );
}

#[cfg(test)]
mod tests {
    //! End-to-end validation tests (confluence T1 happy path + T4 abuse): sign with a real key,
    //! then exercise the full decode → recover → allowlist → count path through a `MessageVoteState`.

    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    use parking_lot::{Mutex, RwLock};

    use super::*;
    use crate::tasks::write_ability::aggregator::VoteAggregator;
    use crate::tasks::write_ability::signing::MessageSigner;
    use crate::tasks::write_ability::MessageVoteState;
    use write_ability::hash::MessageVoteDomain;

    const CHAIN_KEY: u64 = 7;

    fn state_with(signers: &[&MessageSigner], threshold: usize) -> MessageVoteState {
        let active_set: HashSet<_> = signers.iter().map(|s| s.address()).collect();
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        MessageVoteState {
            aggregator: Mutex::new(VoteAggregator::new(
                threshold,
                1000,
                Duration::from_secs(60),
            )),
            active_set: RwLock::new(active_set),
            publish_tx: tx,
            pending: super::super::pending::Store::new(&std::env::temp_dir(), CHAIN_KEY),
            set_update_publish_tx: tokio::sync::mpsc::channel(8).0,
            reobs_queue: Default::default(),
            destination_chain_key: RwLock::new(Some(
                write_ability::protocol::chain_key_to_bytes32(CHAIN_KEY),
            )),
            vote_domain: RwLock::new(Some(DOMAIN)),
        }
    }

    const DOMAIN: MessageVoteDomain = MessageVoteDomain {
        chain_id: 11_155_111,
        validator: alloy::primitives::address!("00000000000000000000000000000000000000e1"),
        inbox: alloy::primitives::address!("00000000000000000000000000000000000001b0"),
    };

    fn signed_vote(signer: &MessageSigner, message_id: B256) -> MessageVote {
        let signature = signer.sign(&DOMAIN.digest(message_id)).unwrap();
        MessageVote {
            chain_key: CHAIN_KEY,
            message_id: message_id.0,
            signer: signer.address().into_array(),
            signature,
        }
    }

    #[test]
    fn valid_chain_seen_vote_is_accepted_and_reaches_threshold() {
        let signer = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[&signer], 1);
        let hash = B256::from([0xABu8; 32]);
        // Chain-first allowlist: must be indexed before votes count.
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        let bytes = signed_vote(&signer, hash).encode_bytes();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &bytes),
            Acceptance::Accept {
                reached_threshold: true,
                message_id: hash
            }
        );
    }

    #[test]
    fn vote_for_unindexed_message_is_ignored() {
        let signer = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[&signer], 1);
        let hash = B256::from([0xCDu8; 32]);
        // Not indexed → dropped without counting (chain-first allowlist, §5.3).
        let bytes = signed_vote(&signer, hash).encode_bytes();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &bytes),
            Acceptance::Ignore
        );
    }

    #[test]
    fn vote_from_non_attestor_is_ignored_not_rejected() {
        let attestor = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let outsider = MessageSigner::from_seed(&[2u8; 32]).unwrap();
        let state = state_with(&[&attestor], 1); // only `attestor` is authorized
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        let bytes = signed_vote(&outsider, hash).encode_bytes();
        // Ignore (not Reject): the set view may just be lagging the chain — see ingest doc.
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &bytes),
            Acceptance::NonMember
        );
    }

    #[test]
    fn votes_before_the_first_set_poll_are_ignored_without_charging_the_relay() {
        let attestor = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[], 1);
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        let bytes = signed_vote(&attestor, hash).encode_bytes();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &bytes),
            Acceptance::Ignore
        );
    }

    #[test]
    fn non_member_vote_is_dropped_before_signature_recovery() {
        let attestor = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let outsider = MessageSigner::from_seed(&[2u8; 32]).unwrap();
        let state = state_with(&[&attestor], 1);
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        // An unrecoverable signature: recovery would Reject it, so NonMember proves the screen
        // decided first.
        let mut vote = signed_vote(&outsider, hash);
        vote.signature = [0xFF; 65];
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &vote.encode_bytes()),
            Acceptance::NonMember
        );
        // The same bytes claiming a member's address pass the screen and fail the signature checks.
        vote.signer = attestor.address().into_array();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &vote.encode_bytes()),
            Acceptance::NonCanonical
        );
    }

    #[test]
    fn forged_signer_field_is_not_counted() {
        let attestor = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let impostor = MessageSigner::from_seed(&[2u8; 32]).unwrap();
        let state = state_with(&[&attestor], 1);
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        // Sign with the impostor but claim to be the attestor: recovery won't match `signer`.
        let mut vote = signed_vote(&impostor, hash);
        vote.signer = attestor.address().into_array();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &vote.encode_bytes()),
            Acceptance::SignerMismatch
        );
        // The attestor's own vote still counts afterwards.
        assert!(matches!(
            validate_and_count(
                &state,
                CHAIN_KEY,
                &signed_vote(&attestor, hash).encode_bytes()
            ),
            Acceptance::Accept { .. }
        ));
    }

    #[test]
    fn a_vote_signed_under_another_domain_is_ignored_not_rejected() {
        let attestor = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[&attestor], 1);
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        // A node whose view of the destination validator differs signs under its own domain.
        let other = MessageVoteDomain {
            validator: alloy::primitives::address!("00000000000000000000000000000000000000e2"),
            ..DOMAIN
        };
        let vote = MessageVote {
            signature: attestor.sign(&other.digest(hash)).unwrap(),
            ..signed_vote(&attestor, hash)
        };
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &vote.encode_bytes()),
            Acceptance::SignerMismatch
        );
    }

    #[test]
    fn a_re_encoded_vote_does_not_take_its_signers_slot() {
        let attestor = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[&attestor], 1);
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        let canonical = signed_vote(&attestor, hash);
        // The same signature with `v` as 0/1: it recovers to the same signer, but the destination
        // would refuse it.
        let mut re_encoded = canonical.clone();
        re_encoded.signature[64] -= 27;
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &re_encoded.encode_bytes()),
            Acceptance::NonCanonical
        );
        // The canonical vote that follows is still counted (and relayed).
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &canonical.encode_bytes()),
            Acceptance::Accept {
                reached_threshold: true,
                message_id: hash,
            }
        );
    }

    #[test]
    fn wrong_chain_key_is_rejected() {
        let signer = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[&signer], 1);
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        let bytes = signed_vote(&signer, hash).encode_bytes();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY + 1, &bytes),
            Acceptance::Reject
        );
    }

    #[test]
    fn garbage_bytes_are_rejected() {
        let signer = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let state = state_with(&[&signer], 1);
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, b"not a vote"),
            Acceptance::Reject
        );
    }

    #[test]
    fn duplicate_signer_is_ignored_and_does_not_double_count() {
        let s1 = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let s2 = MessageSigner::from_seed(&[2u8; 32]).unwrap();
        let state = state_with(&[&s1, &s2], 2); // threshold 2
        let hash = B256::from([0xABu8; 32]);
        state.aggregator.lock().note_indexed(hash.0, Instant::now());

        let v1 = signed_vote(&s1, hash).encode_bytes();
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &v1),
            Acceptance::Accept {
                reached_threshold: false,
                message_id: hash
            }
        );
        // Same signer again → ignored, count stays at 1.
        assert_eq!(
            validate_and_count(&state, CHAIN_KEY, &v1),
            Acceptance::Ignore
        );
        assert_eq!(state.aggregator.lock().signer_count(&hash.0), 1);
    }
}
