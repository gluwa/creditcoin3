//! Runtime metadata updater.
//!
//! Subxt's `OnlineClient` caches the runtime version + metadata at connect time and would
//! otherwise stay frozen on those bytes forever. Substrate runtime upgrades (`set_code`)
//! shift the cached encodings out from under us — at minimum we'd encode storage reads /
//! extrinsics against stale type info and start getting txpool rejections.
//!
//! This task subscribes to runtime upgrades via `OnlineClient::updater()` and, on every
//! new `Update`, applies it back into the shared client (Layer A) — *except* when the
//! Attestation pallet's metadata hash changes vs. the baseline captured at startup, which
//! means the runtime layout for the call we actually sign (`commit_attestation`) has
//! drifted from our compile-time-generated types (Layer B). In that case we return
//! `Error::RuntimeMetadata` so the supervisor cancels + drains, the process exits nonzero, k8s
//! reschedules, and CI rolls a binary built against the new metadata.
//!
//! Reconnect interaction: `shared.cc3.api()` loads the current `OnlineClient` via
//! `ArcSwap`. The `updater()` we obtain is bound to the snapshot at call time, so after a
//! reconnect we have to rebind to the *new* client's updater — which is what the outer
//! loop does whenever the underlying stream ends.
//!
//! Cancel safety: `RuntimeUpdaterStream::next()` is *not* cancel-safe. It first takes the
//! new runtime version off the node's subscription and only then waits for a finalized
//! block that carries it. The node announces a version once, so dropping that future
//! mid-wait loses the upgrade for good and the client keeps signing with the old
//! `spec_version` (every extrinsic is then rejected as a bad signature). The inner loop
//! races the stream against a periodic connection check, so the stream is wrapped in
//! [`futures::stream::unfold`], which keeps the in-flight `next()` alive across `select!`
//! iterations instead of dropping it.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;

use crate::error::Error;
use crate::shared::Shared;

const ATTESTATION_PALLET: &str = "Attestation";

pub async fn run(shared: Arc<Shared>) -> Result<(), Error> {
    // The baseline is the Attestation pallet hash from the *compile-time* metadata bundled
    // with this binary — that's what the statically-typed `cc_client::cc3::*` call sites
    // encode against. Drift detection is relative to that, not relative to whatever the
    // chain happened to have at startup.
    let compiled = match cc_client::compiled_metadata() {
        Ok(m) => m,
        Err(err) => {
            tracing::error!(
                ?err,
                "🛑 failed to decode bundled metadata — signalling shutdown"
            );
            return Err(Error::RuntimeMetadata(format!(
                "failed to decode bundled metadata: {err:?}"
            )));
        }
    };
    let baseline = match attestation_hash(&compiled) {
        Some(h) => h,
        None => {
            tracing::error!(
                pallet = ATTESTATION_PALLET,
                "🛑 pallet missing from bundled metadata — refusing to run"
            );
            return Err(Error::RuntimeMetadata(format!(
                "pallet {ATTESTATION_PALLET} missing from bundled metadata"
            )));
        }
    };
    tracing::info!(
        baseline = %hex::encode(baseline),
        "🧭 runtime updater baseline captured (from compiled metadata)"
    );

    loop {
        if shared.token.is_cancelled() {
            return Ok(());
        }

        // Bind the updater to whatever OnlineClient is currently in the ArcSwap. After a
        // reconnect, this snapshots the fresh client; the previous iteration's snapshot
        // (and its stream) is dropped at the end of the inner scope.
        let api = shared.cc3.api();
        let updater = api.updater();
        // Snapshot the connection identity we're binding to. Another task can swap the live
        // connection via `cc3.reconnect()` while we hold this `updater`; because the cloned
        // `OnlineClient` keeps the old backend alive, our `runtime_updates()` subscription would
        // never end on its own and we'd stay pinned to the superseded connection, missing every
        // upgrade on the live one. We poll `connection_id()` below and rebind when it changes.
        let bound_conn = shared.cc3.connection_id();

        // Race the subscription setup against cancellation: `runtime_updates()` can block on a
        // half-open connection until jsonrpsee's request timeout (~60s), and without this arm a
        // SIGTERM arriving during a rebind would sit through the whole shutdown drain until the
        // `abort_all()` backstop, burning most of the pod termination grace period.
        let subscription = tokio::select! {
            _ = shared.token.cancelled() => return Ok(()),
            s = updater.runtime_updates() => s,
        };
        let stream = match subscription {
            Ok(s) => s,
            Err(err) => {
                tracing::warn!(
                    ?err,
                    "runtime updates subscription failed — retry after delay"
                );
                tokio::select! {
                    _ = shared.token.cancelled() => return Ok(()),
                    _ = tokio::time::sleep(Duration::from_secs(5)) => continue,
                }
            }
        };
        // See "Cancel safety" in the module docs: polling `stream.next()` directly inside
        // `select!` drops it whenever the 5s connection check wins, which is every upgrade
        // whose block takes longer than 5s to finalize.
        let updates = futures::stream::unfold(stream, |mut stream| async move {
            stream.next().await.map(|item| (item, stream))
        });
        tokio::pin!(updates);

        loop {
            tokio::select! {
                _ = shared.token.cancelled() => return Ok(()),
                // Periodically check whether the live connection was swapped out from under us by
                // another task's reconnect. If so, break to rebind `updater`/`stream` against the
                // fresh client.
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    if shared.cc3.connection_id() != bound_conn {
                        tracing::info!("runtime updates: live connection swapped — rebinding");
                        break;
                    }
                }
                next = updates.next() => match next {
                    None => {
                        tracing::info!("runtime updates stream ended — rebinding");
                        break;
                    }
                    Some(Err(err)) => {
                        tracing::warn!(?err, "runtime updates stream error — rebinding");
                        break;
                    }
                    Some(Ok(update)) => {
                        let spec_version = update.runtime_version().spec_version;
                        let live = match attestation_hash(update.metadata()) {
                            Some(h) => h,
                            None => {
                                tracing::error!(
                                    spec_version,
                                    pallet = ATTESTATION_PALLET,
                                    "🛑 pallet missing from new runtime metadata — signalling shutdown"
                                );
                                return Err(Error::RuntimeMetadata(format!(
                                    "pallet {ATTESTATION_PALLET} missing from runtime metadata at spec_version {spec_version}"
                                )));
                            }
                        };

                        if live != baseline {
                            tracing::error!(
                                spec_version,
                                baseline = %hex::encode(baseline),
                                live = %hex::encode(live),
                                "🛑 Attestation pallet metadata changed — binary needs rebuild; signalling shutdown"
                            );
                            return Err(Error::RuntimeMetadata(format!(
                                "Attestation pallet metadata changed at spec_version {spec_version} (baseline {}, live {}) — binary needs rebuild",
                                hex::encode(baseline),
                                hex::encode(live),
                            )));
                        }

                        match updater.apply_update(update) {
                            Ok(()) => {
                                tracing::info!(
                                    spec_version,
                                    "🔄 runtime metadata updated (Attestation pallet unchanged)"
                                );
                            }
                            Err(subxt::client::UpgradeError::SameVersion) => {
                                // Initial subscription replay; not an error.
                            }
                            Err(err) => {
                                tracing::warn!(spec_version, ?err, "apply_update failed");
                            }
                        }
                    }
                }
            }
        }
    }
}

fn attestation_hash(metadata: &subxt::Metadata) -> Option<[u8; 32]> {
    metadata
        .pallet_by_name(ATTESTATION_PALLET)
        .map(|p| p.hash())
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::time::Duration;

    use futures::StreamExt as _;

    /// Stand-in for `RuntimeUpdaterStream`: `next()` takes the version off the subscription,
    /// then waits (for finality) before returning it.
    struct TwoPhase(VecDeque<u32>);

    impl TwoPhase {
        async fn next(&mut self) -> Option<u32> {
            let version = self.0.pop_front()?;
            tokio::time::sleep(Duration::from_millis(100)).await;
            Some(version)
        }
    }

    const TICK: Duration = Duration::from_millis(10);

    #[tokio::test]
    async fn polling_next_directly_in_select_loses_the_upgrade() {
        let mut stream = TwoPhase(VecDeque::from([150]));
        let mut got = None;
        for _ in 0..30 {
            tokio::select! {
                _ = tokio::time::sleep(TICK) => {}
                next = stream.next() => { got = next; break; }
            }
        }
        assert_eq!(
            got, None,
            "the version was taken off the queue, then dropped"
        );
    }

    #[tokio::test]
    async fn unfold_keeps_the_upgrade_across_select_iterations() {
        let stream = TwoPhase(VecDeque::from([150]));
        let updates = futures::stream::unfold(stream, |mut stream| async move {
            stream.next().await.map(|item| (item, stream))
        });
        tokio::pin!(updates);
        let mut got = None;
        for _ in 0..30 {
            tokio::select! {
                _ = tokio::time::sleep(TICK) => {}
                next = updates.next() => { got = next; break; }
            }
        }
        assert_eq!(got, Some(150));
    }
}
