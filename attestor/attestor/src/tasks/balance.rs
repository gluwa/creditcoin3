//! Polls the attestor account balance into the balance gauges.
//!
//! Errors are counted and logged, never returned: the supervisor treats any task exit as fatal.

use std::sync::Arc;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::error::Error;

const POLL_INTERVAL: Duration = Duration::from_secs(60);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// `seeded_at` is when the startup seed was read; the first poll is due one interval later,
/// immediately if that has already passed.
pub async fn run(
    cc3: Arc<cc_client::Client>,
    account_id: cc_client::AccountId32,
    metrics: metrics::Metrics,
    token: CancellationToken,
    seeded_at: tokio::time::Instant,
) -> Result<(), Error> {
    let mut ticker = tokio::time::interval_at(seeded_at + POLL_INTERVAL, POLL_INTERVAL);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = token.cancelled() => return Ok(()),
            _ = ticker.tick() => {}
        }

        tokio::select! {
            _ = token.cancelled() => return Ok(()),
            _ = refresh(&cc3, &account_id, &metrics) => {}
        }
    }
}

async fn refresh(
    cc3: &cc_client::Client,
    account_id: &cc_client::AccountId32,
    metrics: &metrics::Metrics,
) {
    match tokio::time::timeout(FETCH_TIMEOUT, cc3.get_account_balance(account_id)).await {
        Ok(Ok(balance)) => metrics.set_balance(&balance, now_unix_secs()),
        Ok(Err(err)) => {
            metrics.increase_balance_fetch_failure_count();
            tracing::warn!(?err, "balance fetch failed");
        }
        Err(_) => {
            metrics.increase_balance_fetch_failure_count();
            tracing::warn!(timeout = ?FETCH_TIMEOUT, "balance fetch timed out");
        }
    }
}

pub(crate) fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
