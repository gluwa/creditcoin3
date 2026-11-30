//! Attestor balance poller.
//!
//! Every `commit_attestation` is paid from the attestor account, so its free balance is the
//! signal that fees are being charged. This task reads it on a fixed interval and publishes it
//! via [`metrics::Metrics::set_free_balance`], so `/metrics` never waits on a chain RPC.
//!
//! The balance is observability only: a failed read is logged and retried on the next tick,
//! never returned, since the supervisor treats any task exit as fatal.

use std::sync::Arc;
use std::time::Duration;

use crate::error::Error;
use crate::shared::Shared;

const POLL_INTERVAL: Duration = Duration::from_secs(60);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn run(shared: Arc<Shared>) -> Result<(), Error> {
    loop {
        tokio::select! {
            _ = shared.token.cancelled() => return Ok(()),
            _ = refresh(&shared.cc3, &shared.account_id, &shared.metrics) => {}
        }

        tokio::select! {
            _ = shared.token.cancelled() => return Ok(()),
            _ = tokio::time::sleep(POLL_INTERVAL) => {}
        }
    }
}

/// Read the account's free balance once and publish it. Best-effort: failures are logged and
/// leave the previous value in place.
pub async fn refresh(
    cc3: &cc_client::Client,
    account_id: &cc_client::AccountId32,
    metrics: &metrics::Metrics,
) {
    match tokio::time::timeout(FETCH_TIMEOUT, cc3.get_free_balance(account_id)).await {
        Ok(Ok(free)) => metrics.set_free_balance(free, now_unix_secs()),
        Ok(Err(err)) => tracing::warn!(?err, "balance fetch failed"),
        Err(_) => tracing::warn!(timeout = ?FETCH_TIMEOUT, "balance fetch timed out"),
    }
}

fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
