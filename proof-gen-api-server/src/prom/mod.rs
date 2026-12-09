//! Prometheus metrics for proof-gen-api-server.
//!
//! This module provides comprehensive metrics following the same pattern as the attestor,
//! using the `prometheus_client` crate with type-safe labels.

use std::fmt::Debug;
use std::sync::atomic::{AtomicI64, AtomicU64};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::http::StatusCode;
use prometheus_client::metrics::counter::Counter;
use prometheus_client::metrics::family::Family;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::histogram::{exponential_buckets, Histogram};
use prometheus_client::metrics::info::Info;
use prometheus_client::registry::Registry;

// Only export the types that are actually used externally
pub use labels::{Endpoint, ErrorType, Status};

/// Trait for types that can provide their error classification.
/// Implementing this trait allows errors to self-categorize for metrics,
/// providing compile-time safety for error type mapping.
pub trait GetErrorType {
    fn error_type(&self) -> ErrorType;
}

/// Trait defining the metrics interface.
/// Implemented by both `ProofGenMetrics` (real metrics) and `NoopMetrics` (no-op for testing).
/// Occupancy of one chain's in-process caches, as reported to Prometheus.
///
/// Bundled into one struct so the sampler makes a single call per chain and the gauges can
/// never be updated half-way to a new snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheOccupancy {
    /// Blocks currently held in the merkle-proof cache.
    pub merkle_blocks: u64,
    /// Transactions indexed across those blocks.
    pub merkle_txs: u64,
    /// Approximate heap bytes held by those blocks.
    pub merkle_bytes: u64,
    /// Effective retention window in source blocks, after any byte-budget clamp. Compare with
    /// the configured/derived value to see whether the budget is engaging.
    pub merkle_retention_blocks: u64,
    /// Retained checkpoint-digest entries.
    pub checkpoint_entries: u64,
    /// Blocks held in the raw (decoded) block cache.
    pub block_cache_blocks: u64,
    /// Transactions across those blocks.
    pub block_cache_txs: u64,
    /// Configured capacity of the raw block cache. Compare with `block_cache_blocks` to see
    /// saturation -- this cache holds fully decoded transactions and receipts, so it is
    /// typically the largest per-chain allocation in the process.
    pub block_cache_capacity: u64,
}

pub trait MetricsTrait: Send + Sync + Debug {
    // Request metrics
    fn inc_request(&self, endpoint: Endpoint, http_status: StatusCode);
    fn observe_request_duration(&self, endpoint: Endpoint, duration: Duration);
    fn observe_request_size(&self, endpoint: Endpoint, bytes: u64);
    fn observe_response_size(&self, endpoint: Endpoint, bytes: u64);

    // Error metrics
    fn inc_error(&self, error_type: ErrorType);

    // Proof generation metrics
    fn observe_proof_blocks(&self, count: u64);
    fn observe_merkle_generation(&self, duration: Duration);
    fn set_last_proof_generation_timestamp(&self, timestamp_secs: f64);

    // Business metrics
    fn observe_block_range(&self, block: u64);
    fn set_last_attested_height(&self, chain_key: u64, height: Option<u64>);
    fn set_last_checkpoint_height(&self, chain_key: u64, height: Option<u64>);
    fn set_cache_occupancy(&self, chain_key: u64, occupancy: CacheOccupancy);
}

/// Metrics type alias for use throughout the codebase.
/// Uses trait object to support both real metrics and no-op metrics.
pub type Metrics = Arc<dyn MetricsTrait>;

/// No-op metrics implementation for testing or when metrics are disabled.
#[derive(Debug)]
pub struct NoopMetrics;

impl NoopMetrics {
    pub fn new() -> Arc<Self> {
        Arc::new(Self)
    }
}

impl MetricsTrait for NoopMetrics {
    // Request metrics
    fn inc_request(&self, _endpoint: Endpoint, _http_status: StatusCode) {}
    fn observe_request_duration(&self, _endpoint: Endpoint, _duration: Duration) {}
    fn observe_request_size(&self, _endpoint: Endpoint, _bytes: u64) {}
    fn observe_response_size(&self, _endpoint: Endpoint, _bytes: u64) {}

    // Error metrics
    fn inc_error(&self, _error_type: ErrorType) {}

    // Proof generation metrics
    fn observe_proof_blocks(&self, _count: u64) {}
    fn observe_merkle_generation(&self, _duration: Duration) {}
    fn set_last_proof_generation_timestamp(&self, _timestamp_secs: f64) {}

    // Business metrics
    fn observe_block_range(&self, _block: u64) {}
    fn set_last_attested_height(&self, _chain_key: u64, _height: Option<u64>) {}
    fn set_last_checkpoint_height(&self, _chain_key: u64, _height: Option<u64>) {}
    fn set_cache_occupancy(&self, _chain_key: u64, _occupancy: CacheOccupancy) {}
}

/// Comprehensive metrics for the proof-gen-api-server.
#[derive(Debug)]
pub struct ProofGenMetrics {
    registry: Registry,

    // Request metrics
    requests: Family<labels::LabelRequest, Counter<u64, AtomicU64>>,
    request_duration: Family<labels::LabelEndpoint, Histogram>,
    /// Transfer size in bytes (request/response differentiated by direction label)
    transfer_size_bytes: Family<labels::LabelTransfer, Histogram>,

    // Error metrics
    errors: Family<labels::LabelError, Counter<u64, AtomicU64>>,

    // Proof generation metrics
    proof_blocks: Histogram,
    merkle_generation_duration: Histogram,
    last_proof_generation_timestamp: Gauge<f64, AtomicU64>,

    // Business metrics
    block_range: Histogram,
    last_attested_height: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    last_checkpoint_height: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,

    // Cache occupancy metrics. Without these there is no way to see a cache approaching the
    // process memory limit before it OOMs.
    merkle_cache_blocks: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    merkle_cache_txs: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    merkle_cache_bytes: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    merkle_cache_retention_blocks: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    checkpoint_cache_entries: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    block_cache_blocks: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    block_cache_txs: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    block_cache_capacity: Family<labels::LabelChain, Gauge<u64, AtomicU64>>,
    /// Server start time as Unix timestamp (seconds since epoch).
    /// Use PromQL `time() - proof_gen_start_time_seconds` to calculate uptime.
    /// This field is registered with Prometheus registry and accessed during encoding,
    /// so it's not directly read in code but is used by Prometheus.
    #[allow(dead_code)]
    start_time_seconds: Gauge<f64, AtomicU64>,

    // Admission metrics. In-flight is a gauge so a stall is visible before any request
    // completes; rejections are counted by reason.
    requests_in_flight: Gauge<i64, AtomicI64>,
    requests_rejected: Family<labels::LabelRejection, Counter<u64, AtomicU64>>,

    // Roots built from the source RPC because the archiver could not serve them, by reason.
    // Any reason other than `CatchingUp` is the archiver failing; steady `CatchingUp` growth
    // means it keeps losing the race to the prover after each attestation.
    archiver_rpc_fallbacks: Family<labels::LabelArchiverFallback, Counter<u64, AtomicU64>>,

    // Hardware metrics
    cpu_usage_percent: Gauge<f64, AtomicU64>,
    memory_usage_bytes: Gauge<f64, AtomicU64>,
    thread_count: Gauge<i64, AtomicI64>,
}

impl ProofGenMetrics {
    /// Create a new metrics instance and register all metrics.
    pub fn new(chain_keys: &[u64]) -> Self {
        let mut registry = Registry::default();

        // Request metrics
        let requests = Family::default();
        registry.register("proof_gen_requests", "Total API requests", requests.clone());

        let request_duration = Family::<labels::LabelEndpoint, _>::new_with_constructor(|| {
            Histogram::new(exponential_buckets(0.001, 2.0, 15)) // 1ms to ~30s
        });
        registry.register(
            "proof_gen_request_duration_seconds",
            "Request latency in seconds",
            request_duration.clone(),
        );

        let transfer_size_bytes = Family::<labels::LabelTransfer, _>::new_with_constructor(|| {
            Histogram::new(exponential_buckets(64.0, 2.0, 20)) // 64B to ~64MB
        });
        registry.register(
            "proof_gen_transfer_size_bytes",
            "Transfer payload size in bytes (by endpoint and direction)",
            transfer_size_bytes.clone(),
        );

        // Error metrics
        let errors = Family::default();
        registry.register("proof_gen_errors", "Errors by type", errors.clone());

        // Proof generation metrics
        let proof_blocks = Histogram::new(exponential_buckets(1.0, 2.0, 15)); // 1 to ~32K blocks
        registry.register(
            "proof_gen_proof_blocks",
            "Number of blocks in continuity proofs",
            proof_blocks.clone(),
        );

        let merkle_generation_duration = Histogram::new(exponential_buckets(0.001, 2.0, 12)); // 1ms to ~4s
        registry.register(
            "proof_gen_merkle_generation_duration_seconds",
            "Time to generate merkle proofs",
            merkle_generation_duration.clone(),
        );

        let last_proof_generation_timestamp = Gauge::default();
        registry.register(
            "proof_gen_last_proof_generation_timestamp_seconds",
            "Unix timestamp of the last successful proof generation",
            last_proof_generation_timestamp.clone(),
        );

        // Business metrics
        let block_range = Histogram::new(exponential_buckets(1000.0, 10.0, 8)); // 1K to 100M
        registry.register(
            "proof_gen_block_range",
            "Distribution of requested block numbers",
            block_range.clone(),
        );

        let last_attested_height = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_last_attested_height",
            "Latest attested source-chain height cached by the proof-gen server",
            last_attested_height.clone(),
        );

        let last_checkpoint_height = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_last_checkpoint_height",
            "Latest checkpoint source-chain height cached by the proof-gen server",
            last_checkpoint_height.clone(),
        );

        let merkle_cache_blocks = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_merkle_cache_blocks",
            "Source blocks currently held in the merkle proof cache",
            merkle_cache_blocks.clone(),
        );

        let merkle_cache_txs = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_merkle_cache_txs",
            "Transactions indexed in the merkle proof cache",
            merkle_cache_txs.clone(),
        );

        let merkle_cache_bytes = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_merkle_cache_bytes",
            "Approximate heap bytes held by the merkle proof cache",
            merkle_cache_bytes.clone(),
        );

        let merkle_cache_retention_blocks =
            Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_merkle_cache_retention_blocks",
            "Effective merkle proof cache retention window in source blocks, after any byte-budget clamp",
            merkle_cache_retention_blocks.clone(),
        );

        let checkpoint_cache_entries =
            Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_checkpoint_cache_entries",
            "Checkpoint digests retained in the in-process checkpoint cache",
            checkpoint_cache_entries.clone(),
        );

        let block_cache_blocks = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_block_cache_blocks",
            "Source blocks held in the raw (decoded) block cache",
            block_cache_blocks.clone(),
        );

        let block_cache_txs = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_block_cache_txs",
            "Transactions held in the raw (decoded) block cache",
            block_cache_txs.clone(),
        );

        let block_cache_capacity = Family::<labels::LabelChain, Gauge<u64, AtomicU64>>::default();
        registry.register(
            "proof_gen_block_cache_capacity",
            "Configured capacity, in blocks, of the raw (decoded) block cache",
            block_cache_capacity.clone(),
        );

        let start_time_seconds = Gauge::default();
        // Set start time once at initialization (Unix timestamp)
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("System time before Unix epoch")
            .as_secs_f64();
        start_time_seconds.set(now);
        registry.register(
            "proof_gen_start_time_seconds",
            "Server start time as Unix timestamp (use time() - this for uptime)",
            start_time_seconds.clone(),
        );

        // Hardware metrics
        let cpu_usage_percent = Gauge::default();
        registry.register(
            "proof_gen_cpu_usage_percent",
            "Process CPU usage percentage",
            cpu_usage_percent.clone(),
        );

        let memory_usage_bytes = Gauge::default();
        registry.register(
            "proof_gen_memory_usage_bytes",
            "Process memory usage in bytes",
            memory_usage_bytes.clone(),
        );

        let requests_in_flight = Gauge::default();
        registry.register(
            "proof_gen_requests_in_flight",
            "Proof requests currently admitted and running",
            requests_in_flight.clone(),
        );
        let requests_rejected = Family::default();
        registry.register(
            "proof_gen_requests_rejected",
            "Proof requests refused or cut off by admission control, by reason",
            requests_rejected.clone(),
        );

        let archiver_rpc_fallbacks = Family::default();
        registry.register(
            "proof_gen_archiver_rpc_fallbacks",
            "Proof requests whose continuity range was built from the source RPC because the archiver could not serve it, by reason and outcome",
            archiver_rpc_fallbacks.clone(),
        );

        let thread_count = Gauge::default();
        registry.register(
            "proof_gen_thread_count",
            "Number of active threads",
            thread_count.clone(),
        );

        // Server info metric (prometheus-client adds _info suffix when encoding)
        registry.register(
            "proof_gen_server",
            "Server information",
            Info::new(items::ServerInfo {
                chain_keys: chain_keys
                    .iter()
                    .map(std::string::ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            }),
        );

        Self {
            registry,
            requests,
            request_duration,
            transfer_size_bytes,
            errors,
            proof_blocks,
            merkle_generation_duration,
            last_proof_generation_timestamp,
            block_range,
            last_attested_height,
            last_checkpoint_height,
            merkle_cache_blocks,
            merkle_cache_txs,
            merkle_cache_bytes,
            merkle_cache_retention_blocks,
            checkpoint_cache_entries,
            block_cache_blocks,
            block_cache_txs,
            block_cache_capacity,
            start_time_seconds,
            cpu_usage_percent,
            memory_usage_bytes,
            requests_in_flight,
            requests_rejected,
            archiver_rpc_fallbacks,
            thread_count,
        }
    }

    /// The archiver could not serve a request's range, so its roots were built from the source RPC.
    pub fn archiver_rpc_fallback(
        &self,
        chain_key: u64,
        reason: labels::FallbackReason,
        outcome: labels::FallbackOutcome,
    ) {
        self.archiver_rpc_fallbacks
            .get_or_create(&labels::LabelArchiverFallback {
                chain_key,
                reason,
                outcome,
            })
            .inc();
    }

    /// An observer for `chain_key`'s `ArchiverEthProvider` that counts its source-RPC fallbacks
    /// in [`Self::archiver_rpc_fallback`].
    pub fn archiver_fallback_observer(
        self: &Arc<Self>,
        chain_key: u64,
    ) -> continuity::archiver::RpcFallbackObserver {
        let metrics = Arc::clone(self);
        Arc::new(
            move |reason: continuity::archiver::RpcFallbackReason,
                  outcome: continuity::archiver::RpcFallbackOutcome| {
                metrics.archiver_rpc_fallback(chain_key, reason.into(), outcome.into());
            },
        )
    }

    /// A proof request passed admission and started running.
    pub fn request_admitted(&self) {
        self.requests_in_flight.inc();
    }

    /// An admitted proof request finished (any outcome).
    pub fn request_finished(&self) {
        self.requests_in_flight.dec();
    }

    /// A proof request was refused or cut off by admission control.
    pub fn request_rejected(&self, reason: labels::Rejection) {
        self.requests_rejected
            .get_or_create(&labels::LabelRejection { reason })
            .inc();
    }

    /// Encode all metrics to OpenMetrics text format.
    pub fn encode(&self) -> String {
        let mut buffer = String::new();
        prometheus_client::encoding::text::encode(&mut buffer, &self.registry).unwrap();
        buffer
    }

    /// Build metrics HTTP response.
    /// Hardware metrics (CPU, memory, threads) are updated by a background task;
    /// this just encodes the current gauge values without blocking.
    pub fn build_metrics_response(&self) -> axum::response::Response {
        axum::response::Response::builder()
            .status(StatusCode::OK)
            .header(
                axum::http::header::CONTENT_TYPE,
                "application/openmetrics-text; version=1.0.0; charset=utf-8",
            )
            .body(axum::body::Body::from(self.encode()))
            .unwrap()
    }

    /// Spawn a background task that periodically updates hardware metrics.
    /// Call this once at server startup when metrics are enabled.
    /// Persists a sysinfo::System instance for accurate CPU sampling over the full interval.
    pub fn spawn_hardware_updater(metrics: Arc<Self>) {
        tokio::spawn(async move {
            let specifics = sysinfo::RefreshKind::nothing()
                .with_cpu(sysinfo::CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(sysinfo::MemoryRefreshKind::nothing().with_ram())
                .with_processes(
                    sysinfo::ProcessRefreshKind::nothing()
                        .with_cpu()
                        .with_memory(),
                );
            let mut sys = sysinfo::System::new_with_specifics(specifics);

            // Initial CPU sample: sysinfo needs two samples with delay for accurate CPU usage
            tokio::time::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL).await;
            sys.refresh_specifics(specifics);

            let interval = std::time::Duration::from_secs(5);
            loop {
                metrics.update_gauges_from_system(&sys);
                tokio::time::sleep(interval).await;
                sys.refresh_specifics(specifics);
            }
        });
    }

    /// Update gauges from an existing System instance.
    /// Called from the background task with a persisted System for accurate CPU over the interval.
    fn update_gauges_from_system(&self, sys: &sysinfo::System) {
        if let Ok(pid) = sysinfo::get_current_pid() {
            if let Some(process) = sys.process(pid) {
                // CPU usage as percentage (normalized by CPU count)
                let cpu_process = process.cpu_usage() as f64;
                let cpu_count = sys.cpus().len() as f64;
                let cpu_percent = if cpu_count > 0.0 {
                    cpu_process / cpu_count
                } else {
                    0.0
                };
                self.cpu_usage_percent.set(cpu_percent);

                self.memory_usage_bytes.set(process.memory() as f64);

                if let Some(tasks) = process.tasks() {
                    self.thread_count.set(tasks.len() as i64);
                }
            }
        }
    }
}

/// Shared handler function for metrics endpoint.
/// Can be used with either Extension or State extractor by passing the metrics.
pub fn handle_metrics_response(metrics: Arc<ProofGenMetrics>) -> impl axum::response::IntoResponse {
    metrics.build_metrics_response()
}

impl MetricsTrait for ProofGenMetrics {
    // Request metrics
    fn inc_request(&self, endpoint: Endpoint, http_status: StatusCode) {
        self.requests
            .get_or_create(&labels::LabelRequest {
                endpoint,
                status: Status::from(http_status),
                http_status: http_status.as_u16(),
            })
            .inc();
    }

    fn observe_request_duration(&self, endpoint: Endpoint, duration: Duration) {
        self.request_duration
            .get_or_create(&labels::LabelEndpoint { endpoint })
            .observe(duration.as_secs_f64());
    }

    fn observe_request_size(&self, endpoint: Endpoint, bytes: u64) {
        self.transfer_size_bytes
            .get_or_create(&labels::LabelTransfer {
                endpoint,
                direction: labels::Direction::Request,
            })
            .observe(bytes as f64);
    }

    fn observe_response_size(&self, endpoint: Endpoint, bytes: u64) {
        self.transfer_size_bytes
            .get_or_create(&labels::LabelTransfer {
                endpoint,
                direction: labels::Direction::Response,
            })
            .observe(bytes as f64);
    }

    // Error metrics
    fn inc_error(&self, error_type: ErrorType) {
        self.errors
            .get_or_create(&labels::LabelError { error_type })
            .inc();
    }

    // Proof generation metrics
    fn observe_proof_blocks(&self, count: u64) {
        self.proof_blocks.observe(count as f64);
    }

    fn observe_merkle_generation(&self, duration: Duration) {
        self.merkle_generation_duration
            .observe(duration.as_secs_f64());
    }

    fn set_last_proof_generation_timestamp(&self, timestamp_secs: f64) {
        self.last_proof_generation_timestamp.set(timestamp_secs);
    }

    // Business metrics
    fn observe_block_range(&self, block: u64) {
        self.block_range.observe(block as f64);
    }

    fn set_last_attested_height(&self, chain_key: u64, height: Option<u64>) {
        let labels = labels::LabelChain { chain_key };
        if let Some(height) = height {
            self.last_attested_height.get_or_create(&labels).set(height);
        } else {
            let _ = self.last_attested_height.remove(&labels);
        }
    }

    fn set_last_checkpoint_height(&self, chain_key: u64, height: Option<u64>) {
        let labels = labels::LabelChain { chain_key };
        if let Some(height) = height {
            self.last_checkpoint_height
                .get_or_create(&labels)
                .set(height);
        } else {
            let _ = self.last_checkpoint_height.remove(&labels);
        }
    }

    fn set_cache_occupancy(&self, chain_key: u64, occupancy: CacheOccupancy) {
        let labels = labels::LabelChain { chain_key };

        self.merkle_cache_blocks
            .get_or_create(&labels)
            .set(occupancy.merkle_blocks);
        self.merkle_cache_txs
            .get_or_create(&labels)
            .set(occupancy.merkle_txs);
        self.merkle_cache_bytes
            .get_or_create(&labels)
            .set(occupancy.merkle_bytes);
        self.merkle_cache_retention_blocks
            .get_or_create(&labels)
            .set(occupancy.merkle_retention_blocks);
        self.checkpoint_cache_entries
            .get_or_create(&labels)
            .set(occupancy.checkpoint_entries);
        self.block_cache_blocks
            .get_or_create(&labels)
            .set(occupancy.block_cache_blocks);
        self.block_cache_txs
            .get_or_create(&labels)
            .set(occupancy.block_cache_txs);
        self.block_cache_capacity
            .get_or_create(&labels)
            .set(occupancy.block_cache_capacity);
    }
}

/// Info metric items following the attestor pattern.
mod items {
    use prometheus_client::encoding::EncodeLabelSet;

    /// Server info for the info metric.
    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct ServerInfo {
        /// Comma-separated configured chain keys (e.g. `"2,3"`).
        pub chain_keys: String,
    }
}

/// Label definitions following the attestor pattern.
pub mod labels {
    use axum::http::StatusCode;
    use prometheus_client::encoding::{EncodeLabelSet, EncodeLabelValue};

    // Endpoint labels
    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum Endpoint {
        ProofWithTx,
        ProofByTxHash,
        ProofBatch,
        ProofBatchByTxHash,
        Health,
        AttestedHeight,
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelEndpoint {
        pub endpoint: Endpoint,
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelChain {
        pub chain_key: u64,
    }

    // Transfer direction labels (for request/response size)
    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum Direction {
        Request,
        Response,
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelTransfer {
        pub endpoint: Endpoint,
        pub direction: Direction,
    }

    // Request status labels
    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum Status {
        Informational,
        Success,
        Redirect,
        ClientError,
        ServerError,
    }

    impl From<StatusCode> for Status {
        fn from(code: StatusCode) -> Self {
            if code.is_informational() {
                Self::Informational
            } else if code.is_success() {
                Self::Success
            } else if code.is_redirection() {
                Self::Redirect
            } else if code.is_client_error() {
                Self::ClientError
            } else {
                // `StatusCode` only admits 100..=999; anything outside the standard
                // classes (600+) is non-standard and treated as a server fault.
                Self::ServerError
            }
        }
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelRequest {
        pub endpoint: Endpoint,
        /// Coarse class of the response, kept for existing dashboards and alerts.
        pub status: Status,
        /// Exact HTTP status code of the response (e.g. `404`, `503`).
        pub http_status: u16,
    }

    // Error type labels
    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum ErrorType {
        UnsupportedBlockFormat,
        UnknownChain,
        BlockNotReady,
        BlockBeforeOrAtGenesis,
        PreByzantiumUnsupported,
        BlockNotOnSourceChain,
        RpcUnavailable,
        MerkleError,
        InvalidParameter,
        TxHashNotFound,
        TxIndexOutOfBounds,
        EmptyBlockTxProof,
        AttestationsMissing,
        QueryOutOfRange,
        TxHashLookupUnavailable,
        EmptyProofQueries,
        TooManyProofQueries,
        TooManyTxQueriesInProofQuery,
        EmptyTxHashes,
        TooManyTxHashes,
        BatchSpanTooLarge,
        ArchiverRangeRejected,
        ArchiverDataUnavailable,
        ArchiverCatchingUp,
        Internal,
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelError {
        pub error_type: ErrorType,
    }

    /// Why admission control refused or cut off a request.
    #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum Rejection {
        /// Process-wide in-flight limit reached.
        Overloaded,
        /// Per-chain in-flight limit reached.
        ChainOverloaded,
        /// Request exceeded its end-to-end deadline.
        Timeout,
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelRejection {
        pub reason: Rejection,
    }

    /// How a source-RPC fallback for roots the archiver had not stored yet ended.
    #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum FallbackOutcome {
        /// The missing roots were built from the source RPC and the request was served.
        Served,
        /// The source RPC failed too; the caller got the archiver's error.
        Failed,
    }

    impl From<continuity::archiver::RpcFallbackOutcome> for FallbackOutcome {
        fn from(outcome: continuity::archiver::RpcFallbackOutcome) -> Self {
            match outcome {
                continuity::archiver::RpcFallbackOutcome::Served => Self::Served,
                continuity::archiver::RpcFallbackOutcome::Failed => Self::Failed,
            }
        }
    }

    /// Why roots were built from the source RPC instead of the archiver. Everything other than
    /// `CatchingUp` is the archiver failing.
    #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
    pub enum FallbackReason {
        CatchingUp,
        Hole,
        Stalled,
        UnknownHeight,
        ArchiverFault,
        Unreachable,
        BadResponse,
    }

    impl From<continuity::archiver::RpcFallbackReason> for FallbackReason {
        fn from(reason: continuity::archiver::RpcFallbackReason) -> Self {
            use continuity::archiver::RpcFallbackReason as R;
            match reason {
                R::CatchingUp => Self::CatchingUp,
                R::Hole => Self::Hole,
                R::Stalled => Self::Stalled,
                R::UnknownHeight => Self::UnknownHeight,
                R::ArchiverFault => Self::ArchiverFault,
                R::Unreachable => Self::Unreachable,
                R::BadResponse => Self::BadResponse,
            }
        }
    }

    #[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
    pub struct LabelArchiverFallback {
        pub chain_key: u64,
        pub reason: FallbackReason,
        pub outcome: FallbackOutcome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_class_follows_http_status_code() {
        let cases = [
            (StatusCode::CONTINUE, Status::Informational),
            (StatusCode::OK, Status::Success),
            (StatusCode::PERMANENT_REDIRECT, Status::Redirect),
            (StatusCode::BAD_REQUEST, Status::ClientError),
            (StatusCode::UNPROCESSABLE_ENTITY, Status::ClientError),
            (StatusCode::INTERNAL_SERVER_ERROR, Status::ServerError),
            (StatusCode::SERVICE_UNAVAILABLE, Status::ServerError),
            (StatusCode::from_u16(600).unwrap(), Status::ServerError),
        ];
        for (code, expected) in cases {
            assert_eq!(Status::from(code), expected, "{code}");
        }
    }

    #[test]
    fn requests_counter_exposes_exact_http_status() {
        let metrics = ProofGenMetrics::new(&[2]);
        metrics.inc_request(Endpoint::ProofWithTx, StatusCode::OK);
        metrics.inc_request(Endpoint::ProofWithTx, StatusCode::SERVICE_UNAVAILABLE);
        metrics.inc_request(Endpoint::ProofWithTx, StatusCode::SERVICE_UNAVAILABLE);

        let body = metrics.encode();
        assert!(body.contains(
            r#"proof_gen_requests_total{endpoint="ProofWithTx",status="Success",http_status="200"} 1"#
        ));
        assert!(body.contains(
            r#"proof_gen_requests_total{endpoint="ProofWithTx",status="ServerError",http_status="503"} 2"#
        ));
    }

    #[test]
    fn archiver_fallback_observer_counts_each_fallback_by_chain_reason_and_outcome() {
        use continuity::archiver::{RpcFallbackOutcome, RpcFallbackReason};

        let metrics = Arc::new(ProofGenMetrics::new(&[2]));
        let observer = metrics.archiver_fallback_observer(2);
        observer(RpcFallbackReason::Unreachable, RpcFallbackOutcome::Served);
        observer(RpcFallbackReason::Unreachable, RpcFallbackOutcome::Served);
        observer(RpcFallbackReason::CatchingUp, RpcFallbackOutcome::Failed);

        let body = metrics.encode();
        assert!(
            body.contains(
                r#"proof_gen_archiver_rpc_fallbacks_total{chain_key="2",reason="Unreachable",outcome="Served"} 2"#
            ),
            "{body}"
        );
        assert!(
            body.contains(
                r#"proof_gen_archiver_rpc_fallbacks_total{chain_key="2",reason="CatchingUp",outcome="Failed"} 1"#
            ),
            "{body}"
        );
    }
}
