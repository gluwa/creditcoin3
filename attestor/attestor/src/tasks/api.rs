//! Prometheus metrics + liveness HTTP endpoints.
//!
//! Spawned *before* the long startup phases (election wait, BLS fetch), not with the other
//! tasks: a k8s livenessProbe that gets connection-refused throughout a legitimate days-long
//! election wait forces operators to choose between kill-loops and a huge
//! `initialDelaySeconds` that blunts real wedge detection. `/health` therefore serves
//! `starting` (200) from the moment the cc3 client exists; `/metrics` is degraded (503) until
//! the metrics registry — which depends on post-election chain state — is built and dropped
//! into the [`std::sync::OnceLock`] slot.
//!
//! Requests never touch `/proc`: hardware usage is sampled on a blocking thread every
//! [`HARDWARE_SAMPLE_INTERVAL`] and `/metrics` only encodes the registry. At most
//! [`MAX_CONCURRENT_METRICS_REQUESTS`] scrapes are served at once; the rest get 503 at once rather
//! than queueing, so a burst of requests cannot back up the runtime the attestor's tasks share.

use std::sync::Arc;
use std::time::Duration;

use crate::error::Error;

#[derive(builder::Builder, Clone, Debug)]
pub struct Config {
    /// Address the endpoint binds to. `0.0.0.0` (all interfaces) by default, so the k8s probes
    /// and an in-cluster scraper can reach it.
    pub host: std::net::IpAddr,
    pub port: u16,
}

/// How often hardware usage is re-read. Matches a typical scrape interval.
pub const HARDWARE_SAMPLE_INTERVAL: Duration = Duration::from_secs(15);

/// Scrapes served at once. Prometheus needs one; the margin covers an operator's ad hoc curl.
pub const MAX_CONCURRENT_METRICS_REQUESTS: usize = 4;

struct AppState {
    /// Filled by `lib.rs` once the metrics registry exists (it needs post-election chain state).
    metrics: Arc<std::sync::OnceLock<metrics::Metrics>>,
    health: crate::health::SharedHealth,
    cc3: Arc<cc_client::Client>,
    metrics_permits: tokio::sync::Semaphore,
}

pub async fn run(
    token: tokio_util::sync::CancellationToken,
    health: crate::health::SharedHealth,
    cc3: Arc<cc_client::Client>,
    metrics: Arc<std::sync::OnceLock<metrics::Metrics>>,
    listener: tokio::net::TcpListener,
) -> Result<(), Error> {
    let state = Arc::new(AppState {
        metrics: metrics.clone(),
        health,
        cc3,
        metrics_permits: tokio::sync::Semaphore::new(MAX_CONCURRENT_METRICS_REQUESTS),
    });

    let router = axum::Router::new()
        .route("/metrics", axum::routing::get(handle_metrics))
        .route("/health", axum::routing::get(handle_health))
        .with_state(state);

    let address = listener.local_addr().map_err(Error::Io)?;
    tracing::info!(?address, "📌 api server up");

    tokio::select! {
        _ = token.cancelled() => Ok(()),
        _ = sample_hardware(metrics) => Ok(()),
        res = axum::serve(listener, router) => {
            res?;
            Ok(())
        }
    }
}

/// Re-read hardware usage every [`HARDWARE_SAMPLE_INTERVAL`] on a blocking thread and publish
/// it once the registry exists. Never returns.
async fn sample_hardware(metrics: Arc<std::sync::OnceLock<metrics::Metrics>>) {
    let sampler = Arc::new(std::sync::Mutex::new(metrics::HardwareSampler::new()));
    let mut tick = tokio::time::interval(HARDWARE_SAMPLE_INTERVAL);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        let sampler = sampler.clone();
        let sample = tokio::task::spawn_blocking(move || {
            sampler
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .sample()
        })
        .await;
        match sample {
            Ok(Some(sample)) => {
                if let Some(metrics) = metrics.get() {
                    metrics.set_hardware(sample);
                }
            }
            Ok(None) => {}
            Err(err) => tracing::debug!(%err, "🖥️ hardware sample failed"),
        }
    }
}

/// Liveness probe for k8s. Deliberately cheap — no hardware refresh, no RPC — so it stays
/// responsive even while the node is under load. 200 = alive, 503 = restart me. The body carries
/// the [`crate::health::Liveness`] reason for operator visibility.
async fn handle_health(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> impl axum::response::IntoResponse {
    let liveness = state.health.liveness(&state.cc3);
    let status = if liveness.is_alive() {
        axum::http::StatusCode::OK
    } else {
        tracing::error!(%liveness, "🚑 liveness check failed — signalling unhealthy to k8s");
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    };
    (status, liveness.to_string())
}

async fn handle_metrics(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> axum::response::Response {
    // Not ready until lib.rs fills the slot (post-election): scrapers get an explicit 503
    // rather than an empty registry that would zero every panel.
    let Some(metrics) = state.metrics.get() else {
        return axum::response::Response::builder()
            .status(axum::http::StatusCode::SERVICE_UNAVAILABLE)
            .body(axum::body::Body::from("metrics not ready (starting)"))
            .unwrap();
    };

    // Encoding is cheap, but shed load instead of queueing behind a burst of scrapes.
    let Ok(_permit) = state.metrics_permits.try_acquire() else {
        return axum::response::Response::builder()
            .status(axum::http::StatusCode::SERVICE_UNAVAILABLE)
            .body(axum::body::Body::from("metrics busy"))
            .unwrap();
    };

    axum::response::Response::builder()
        .status(axum::http::StatusCode::OK)
        .header(
            axum::http::header::CONTENT_TYPE,
            common::constants::METRICS_HEADER,
        )
        .body(axum::body::Body::from(metrics.encode()))
        .unwrap()
}
