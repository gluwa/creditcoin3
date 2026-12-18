use crate::Error;
use user::prelude::*;

#[derive(builder::Builder, Clone)]
pub struct Config {
    pub client: eth::Client,
    pub start_height: attestor_primitives::Height,
    /// How long the `newHeads` subscription may stay silent before the node is probed for its
    /// head. A quiet chain (probe agrees nothing new happened) is left alone; a chain that moved
    /// while the subscription said nothing, or a node that cannot be reached, ends the stream so
    /// the outer layer reconnects. Under an attested bound a silent stream is otherwise
    /// indistinguishable from "nothing new to fetch", which is how a dead socket hid for
    /// 13 minutes in the Sepolia run. 120 s is ten Ethereum slots and forty BSC blocks.
    #[default(std::time::Duration::from_secs(120))]
    pub head_silence_timeout: std::time::Duration,

    /// Where the upper bound of fetchable heights comes from. See [`Boundary`].
    ///
    /// Named `bound`, not `boundary`: the builder derive names each typestate parameter after
    /// its field, and a `Boundary` parameter would shadow the enum inside the generated setter.
    pub bound: Boundary,

    /// Maximum number of concurrent block fetch tasks (IO-bound).
    pub max_concurrency: std::num::NonZeroUsize,

    /// Maximum number of parallel block root merkleization (CPU-bound).
    pub max_parallelism: std::num::NonZeroUsize,

    /// Source-chain block encoding. Derived from CC3 supported-chain metadata by
    /// callers that know the chain; defaults to V1 (the only encoding today) so
    /// existing builders keep working.
    #[default(attestcoin_abi_encoding::common::EncodingVersion::V1)]
    pub encoding: attestcoin_abi_encoding::common::EncodingVersion,

    /// How often to poll `eth_blockNumber` alongside the `newHeads` subscription. The poll is
    /// the liveness floor: a subscription that acknowledges but stops delivering headers (seen
    /// through proxies and load balancers) no longer stalls the stream, and no work waits on
    /// a future header before it can start. Over an HTTP client it is the only head source,
    /// and with a block-tag maturity it is also how often the tag is resolved (see
    /// [`throttle_heads`]).
    #[default(DEFAULT_HEAD_POLL_INTERVAL)]
    pub head_poll_interval: std::time::Duration,

    /// Deadline for the individual RPC calls made while establishing the stream (subscribe,
    /// initial head). alloy transports have no default timeout, so without this a blackholed
    /// endpoint could hang construction indefinitely.
    #[default(DEFAULT_RPC_CALL_TIMEOUT)]
    pub rpc_call_timeout: std::time::Duration,

    /// End the stream instead of reconnecting when a block fetch fails in a way no retry can fix
    /// ([`eth::Error::is_unrecoverable`]), or keeps failing at the same height
    /// ([`MAX_STALLED_FAILURES`] block-level failures in a row). Reconnecting would only repeat
    /// it. The error is then available from [`StreamRoots::unrecoverable_slot`]. Off by default;
    /// whoever turns it on must read the slot when the stream ends.
    #[default(false)]
    pub stop_on_unrecoverable: bool,
}

/// Where a [`StreamRoots`] leaves why it ended: the error under [`Config::stop_on_unrecoverable`],
/// or that a user interrupt did. Shared with the streams [`stream_util::ChainData::reset`] builds
/// from it, so a caller can box the stream and still read why it ended.
#[derive(Clone, Default)]
pub struct UnrecoverableSlot {
    error: std::sync::Arc<std::sync::Mutex<Option<Error>>>,
    interrupted: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl UnrecoverableSlot {
    /// The error that ended the stream, if one did. Taking it empties the slot.
    pub fn take(&self) -> Option<Error> {
        self.lock().take()
    }

    /// Whether the stream ended because of a user interrupt, which is not a failure.
    pub fn interrupted(&self) -> bool {
        self.interrupted.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn set(&self, err: Error) {
        *self.lock() = Some(err);
    }

    fn set_interrupted(&self) {
        self.interrupted
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn clear(&self) {
        self.lock().take();
        self.interrupted
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Error>> {
        self.error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Times one height is fetched again after the endpoints answered but the block was unusable,
/// before the error is handed up. Each fetch already retries across endpoints for about two
/// minutes, so this multiplies the wait for a stuck height; the delay only spaces the attempts.
const HEIGHT_RETRIES: usize = 2;
const HEIGHT_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(2);

/// Block-level failures in a row at the same height after which the stream gives up under
/// [`Config::stop_on_unrecoverable`]: about 20 minutes with the retries above.
const MAX_STALLED_FAILURES: usize = 3;

/// Counts block-level failures in a row while waiting for the same next height.
#[derive(Default)]
struct Stall {
    height: u64,
    failures: usize,
}

impl Stall {
    /// Record a block-level failure while waiting for `next`. True once it is
    /// [`MAX_STALLED_FAILURES`] in a row without `next` having moved.
    fn record(&mut self, next: u64) -> bool {
        if self.failures == 0 || self.height != next {
            *self = Stall {
                height: next,
                failures: 0,
            };
        }
        self.failures += 1;
        self.failures >= MAX_STALLED_FAILURES
    }
}

/// The upper bound of the heights this stream fetches, and where it comes from.
///
/// Every source head the subscription delivers is turned into a candidate upper bound; the
/// heights between the last one fetched and that bound are what the stream fetches next. Only
/// how the bound is derived differs.
#[derive(Clone, Debug)]
pub enum Boundary {
    /// Resolve maturity against the source node itself, per head: a fixed lag behind it or the
    /// node's `safe` / `finalized` tag. This is what an attestor runs, because attestors *are*
    /// the maturity decision.
    Source(eth::Maturity),
    /// Follow a bound published by something else, as a high-water mark that only ever grows.
    /// The archiver runs this with the latest attested height for its chain key, so it can
    /// never hold a root the attestors have not agreed on and never needs a maturity policy of
    /// its own. `None` means no bound has been published yet; nothing is fetched until one is.
    /// Besides each source head, every change of the value is a candidate bound in its own
    /// right, so a bound advancing between heads is acted on immediately.
    Attested(tokio::sync::watch::Receiver<Option<u64>>),
}

impl std::fmt::Display for Boundary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Source(maturity) => write!(f, "source-resolved {maturity}"),
            Self::Attested(rx) => match *rx.borrow() {
                Some(height) => write!(f, "attested height (currently {height})"),
                None => write!(f, "attested height (none published yet)"),
            },
        }
    }
}

pub const DEFAULT_HEAD_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(12);
pub const DEFAULT_RPC_CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Ordered Eth root stream, backed by [`eth::Client`] under the hood.
///
/// This stream is optimized to make fast concurrent progress in chain tip polling, block fetching
/// and merkleization. Performance characteristics and backpressure can be tweaked via
/// [`Config::max_concurrency`] and [`Config::max_parallelism`].
///
/// It is generally beneficial for the async runtime being used to configure a number of worker
/// threads greater than or equal to the max concurrency + 1 for optimal throughput.
///
/// Implements capped exponential retry without unbounded attempts in order to handle RPC
/// disconnections. This stream can be considered infinite and will never return [`None`],
/// unless [`Config::stop_on_unrecoverable`] is set and a block cannot be fetched at all.
pub struct StreamRoots {
    stream: sync_wrapper::SyncStream<stream_util::BoxedStream<stream_util::RootInfo>>,
    config: Config,
    unrecoverable: UnrecoverableSlot,
}

impl StreamRoots {
    pub async fn new(config: Config) -> Self {
        Self::with_slot(config, UnrecoverableSlot::default()).await
    }

    async fn with_slot(mut config: Config, unrecoverable: UnrecoverableSlot) -> Self {
        use futures::StreamExt as _;

        let start_height = config.start_height;
        let max_parallelism = config.max_parallelism.get();
        let mut stream_blocks = stream_rpc(config.clone()).await;

        let mut next = start_height;
        let mut stall = Stall::default();
        let mut roots = tokio::task::JoinSet::<stream_util::RootInfo>::new();
        let mut heap = std::collections::BinaryHeap::with_capacity(max_parallelism);
        // Hash of the block at `next - 1` as delivered; kept across reconnects so a new
        // endpoint must continue the same chain (CSUB-2164).
        let mut prev_hash = None;
        // A failure that rebuilds the connection, handled once after the `select!`.
        let mut broken = None;

        let backup = config.clone();
        let stop_on_unrecoverable = config.stop_on_unrecoverable;
        let unrecoverable_slot = unrecoverable.clone();

        let stream = async_stream::stream! {
            loop {
                tokio::select! {
                    // TASK 1] Poll source chain blocks
                    block = stream_blocks.next() => {
                        match block {
                            Some(Ok(block)) => {
                                // Backpressure: limit the number of blocks being processed
                                // in parallel to `max_parallelism`
                                while roots.len() >= max_parallelism {

                                    // Spawn the root computation anyways if the block stream has
                                    // ended. That way we can drain existing roots before exiting.
                                    let Some(root) = roots.join_next().await else {
                                        break;
                                    };

                                    // Tries to drain existing roots to make space for new
                                    // computations.
                                    match root {
                                        Ok(info) => {

                                            // Since blocks roots are computed in parallel,
                                            // they need to be re-ordered manually
                                            heap.push(std::cmp::Reverse(info));
                                            while let Some(linked) =
                                                pop_linked(&mut heap, next, &mut prev_hash)
                                            {
                                                match linked {
                                                    Ok(info) => {
                                                        next += 1;
                                                        yield info;
                                                    }
                                                    Err(err) => {
                                                        broken = Some(err);
                                                        break;
                                                    }
                                                }
                                            }
                                            if broken.is_some() {
                                                break;
                                            }
                                        },
                                        Err(err) => {
                                            if err.is_panic() {
                                                std::panic::resume_unwind(err.into_panic());
                                            }
                                        },
                                    }
                                }

                                // Actual root computation. No more than `max_parallelism` roots
                                // may be computed at once.
                                roots.spawn_blocking(move || {
                                    stream_util::RootInfo {
                                        height: block.number(),
                                        root: eth::simple_merkle_tree(&block).root(),
                                        hash: attestor_primitives::Digest::from(*block.hash()),
                                        parent_hash: attestor_primitives::Digest::from(
                                            *block.parent_hash(),
                                        ),
                                    }
                                });
                            },
                            Some(Err(err)) if err.is_shutdown() => {
                                // User-initiated shutdown (Ctrl+C / service stop) propagated up
                                // from the inner block stream. This is NOT a connection failure:
                                // drain in-flight root computations and terminate the outer
                                // stream cleanly instead of reconnecting.
                                tracing::info!("Eth root stream shutting down on user interrupt");
                                abort_roots(&mut roots).await;
                                unrecoverable_slot.set_interrupted();
                                return;
                            },
                            Some(Err(err)) if stop_on_unrecoverable && err.is_unrecoverable() => {
                                // Fetching this height again fails the same way: end the stream
                                // and leave the error for the caller instead of reconnecting.
                                tracing::error!(%err, "⛔ Eth block cannot be fetched; ending the root stream");
                                abort_roots(&mut roots).await;
                                unrecoverable_slot.set(err);
                                return;
                            },
                            Some(Err(err)) => broken = Some(err),
                            None => {
                                // Eth block stream should never end. If it does this indicates an
                                // RPC error in which case we need to reconnect.
                                tracing::error!("Eth connection lost");
                                heap.clear();

                                abort_roots(&mut roots).await;

                                let (client, stream) = Self::reconnect(&config, next).await;

                                config.client = client;
                                stream_blocks = stream;
                            }
                        }
                    }
                    // TASK 2] Drain completed block roots
                    Some(root) = roots.join_next(), if !roots.is_empty() => {
                        match root {
                            Ok(info) => {
                                heap.push(std::cmp::Reverse(info));

                                // Drain as many roots as possible to deal with sporadic bursts in
                                // ordering.
                                while let Some(linked) = pop_linked(&mut heap, next, &mut prev_hash) {
                                    match linked {
                                        Ok(info) => {
                                            next += 1;
                                            yield info;
                                        }
                                        Err(err) => {
                                            broken = Some(err);
                                            break;
                                        }
                                    }
                                }
                            },
                            Err(err) => {
                                if err.is_panic() {
                                    std::panic::resume_unwind(err.into_panic())
                                }
                            }
                        }
                    }
                }

                if let Some(err) = broken.take() {
                    // Regenerate the stream, which refetches `next`. A block-level error only
                    // gets here after `retry_block_level` or when no retry can help, or as a
                    // parent mismatch; anything else is taken to be a dead connection.
                    if stop_on_unrecoverable && err.is_block_level() && stall.record(next) {
                        tracing::error!(
                            %err,
                            height = next,
                            "⛔ Eth block keeps failing at the same height; ending the root stream"
                        );
                        abort_roots(&mut roots).await;
                        unrecoverable_slot.set(err);
                        return;
                    }
                    if err.is_block_level() {
                        tracing::error!(
                            %err,
                            "Eth block cannot be used; rebuilding the connection"
                        );
                    } else {
                        tracing::error!(%err, "Eth connection error");
                    }
                    heap.clear();

                    abort_roots(&mut roots).await;

                    let (client, stream) = Self::reconnect(&config, next).await;

                    config.client = client;
                    stream_blocks = stream;
                }
            }
        }
        .boxed();

        Self {
            stream: sync_wrapper::SyncStream::new(stream),
            config: backup,
            unrecoverable,
        }
    }

    /// The error that ended this stream under [`Config::stop_on_unrecoverable`], if any. Check it
    /// once the stream returns [`None`]; `None` here means the stream ended for another reason.
    pub fn take_unrecoverable_error(&self) -> Option<Error> {
        self.unrecoverable.take()
    }

    /// A handle on the same slot [`Self::take_unrecoverable_error`] reads, for a caller that is
    /// about to give the stream away. The streams [`stream_util::ChainData::reset`] builds from
    /// this one share it.
    pub fn unrecoverable_slot(&self) -> UnrecoverableSlot {
        self.unrecoverable.clone()
    }

    async fn reconnect(
        config: &Config,
        next: attestor_primitives::Height,
    ) -> (
        eth::Client,
        stream_util::BoxedStream<Result<eth::OrderedBlock, Error>>,
    ) {
        let strategy = tokio_retry::strategy::ExponentialBackoff::from_millis(100)
            .max_delay(std::time::Duration::from_millis(5_000))
            .map(tokio_retry::strategy::jitter);

        let reconnect = || {
            tracing::warn!("Reconnecting to Eth...");

            let mut config = config.clone();
            config.start_height = next;

            async move {
                config.client.reconnect().await.map_err(Error::Client)?;
                let stream = stream_rpc(config.clone()).await;

                Ok::<_, Error>((config.client, stream))
            }
        };

        let retry = tokio_retry::Retry::spawn(strategy, reconnect);
        retry.await.expect("Unbounded retry cannot error")
    }
}

impl futures::Stream for StreamRoots {
    type Item = stream_util::RootInfo;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        use futures::StreamExt as _;
        self.stream.poll_next_unpin(cx)
    }
}

impl stream_util::ChainData<stream_util::RootInfo> for StreamRoots {
    async fn reset(&self, info: stream_util::AttestationInfo) -> Self {
        let mut config = self.config.clone();
        config.start_height = info.height;

        // A reset starts a new run, so what ended the one it replaces is stale.
        self.unrecoverable.clear();
        Self::with_slot(config, self.unrecoverable.clone()).await
    }
}

/// Pop the root at `next` off `heap`, if it is there, checking that it builds on the block
/// delivered before it. Without this an endpoint that switched forks would have its roots
/// chained onto the previous fork's digest. The first block of a run has nothing to link to.
fn pop_linked(
    heap: &mut std::collections::BinaryHeap<std::cmp::Reverse<stream_util::RootInfo>>,
    next: attestor_primitives::Height,
    prev_hash: &mut Option<attestor_primitives::Digest>,
) -> Option<Result<stream_util::RootInfo, Error>> {
    if heap.peek()?.0.height != next {
        return None;
    }
    let info = heap.pop().expect("Checked above").0;
    if let Some(expected) = *prev_hash {
        if info.parent_hash != expected {
            return Some(Err(Error::ParentMismatch {
                height: info.height,
                parent_hash: info.parent_hash,
                expected,
            }));
        }
    }
    *prev_hash = Some(info.hash);
    Some(Ok(info))
}

/// Cancel every pending root computation and wait for the tasks to finish, re-raising a panic
/// from any of them.
async fn abort_roots(roots: &mut tokio::task::JoinSet<stream_util::RootInfo>) {
    roots.abort_all();
    while let Some(result) = roots.join_next().await {
        if let Err(err) = result {
            if err.is_panic() {
                std::panic::resume_unwind(err.into_panic());
            }
        }
    }
}

async fn stream_rpc(
    mut config: Config,
) -> stream_util::BoxedStream<Result<eth::OrderedBlock, Error>> {
    use futures::StreamExt as _;

    // Initial subscribe + head read, repairing the client between attempts. This runs from
    // `new()` and from `reset()` (whose backup config's client may have died since
    // construction), and as the second layer under `StreamRoots::reconnect`. `eth::Client` is
    // a value clone — a dead connection inside it never self-heals — so a loop that only
    // re-`subscribe()`s can spin on a dead client forever, pinning production until the
    // watchdog restarts the pod. The repaired client stays in `config`, so the block fetches
    // in the stream body use it too. First attempt goes straight to `subscribe()` so a healthy
    // construction pays no extra dial.
    //
    // The starting head comes from `eth_blockNumber`, not from the first `newHeads` frame:
    // catch-up begins immediately, and a subscription that acknowledges but never delivers
    // (or a chain that is simply idle) cannot hold construction hostage. Each attempt is
    // bounded by `rpc_call_timeout`.
    let mut delays = tokio_retry::strategy::ExponentialBackoff::from_millis(100)
        .max_delay(std::time::Duration::from_millis(5_000))
        .map(tokio_retry::strategy::jitter);
    // Over HTTP there is no subscription to open: the head poll below is the only head source
    // (`Client::supports_subscriptions`). Everything downstream is the same stream of head
    // numbers, so an attestor or archiver behind an HTTP-only proxy runs this exact pipeline.
    let subscriptions = config.client.supports_subscriptions();
    let (stream_headers, head) = loop {
        let attempt = async {
            let headers = if subscriptions {
                Some(config.client.subscribe().await.map_err(Error::Client)?)
            } else {
                None
            };
            let head = config
                .client
                .get_last_block()
                .await
                .map_err(Error::Client)?;
            Ok::<_, Error>((headers, head))
        };
        match tokio::time::timeout(config.rpc_call_timeout, attempt).await {
            Ok(Ok(seed)) => break seed,
            Ok(Err(err)) => {
                tracing::warn!(
                    ?err,
                    "Eth subscribe/head read failed — repairing client and retrying"
                )
            }
            Err(_) => tracing::warn!(
                timeout = ?config.rpc_call_timeout,
                "Eth subscribe/head read timed out — repairing client and retrying"
            ),
        }
        if let Err(err) = config.client.reconnect().await {
            tracing::warn!(?err, "Eth client reconnect failed");
        }
        let delay = delays
            .next()
            .unwrap_or(std::time::Duration::from_millis(5_000));
        tokio::time::sleep(delay).await;
    };

    // Head numbers from the subscription, merged with a periodic `eth_blockNumber` poll. The
    // merged stream ends when the subscription ends (that is how a dead socket surfaces and
    // triggers reconnection); poll results only ever advance the bound. Without a subscription
    // (HTTP transport) the subscribed side never yields and never ends: the poll carries the
    // heads, and a dead endpoint surfaces through the silence watchdog's failing probe instead.
    let subscribed: stream_util::BoxedStream<Option<u64>> = match stream_headers {
        Some(headers) => headers.map(|header| Some(header.number)).boxed(),
        None => futures::stream::pending().boxed(),
    };
    let polled = polled_heads(
        config.client.clone(),
        config.head_poll_interval,
        config.rpc_call_timeout,
    );

    // Bound pipeline. Every source head — the first one above and each one the subscription
    // delivers — becomes a candidate upper bound through `config.bound`, and the block numbers
    // between the last fetched height and that bound are what this stream fetches next
    // (`heights_to_fetch`). With a fixed lag that is the classic `head - lag` walk, one block per
    // head, gaps backfilled; with a block tag or an attested bound the bound moves in jumps and
    // a whole range is released at once. A bound that cannot be resolved for a head is skipped:
    // the next head retries, and the walk guarantees no block is skipped or fetched twice.
    // The seed head was read above via `eth_blockNumber`, so it is handed to the watchdog as
    // its baseline: a subscription that dies right after it must still be caught. The watchdog
    // wraps the merged subscription + poll stream: while polls keep flowing it never fires, and
    // a dead socket still ends the merged stream and so reconnects.
    let heads = futures::stream::once(futures::future::ready(head)).chain(end_on_silence(
        merge_heads(subscribed, polled.map(Some)).boxed(),
        config.client.clone(),
        config.head_silence_timeout,
        Some(head),
    ));
    let bounds: stream_util::BoxedStream<Option<u64>> = match config.bound.clone() {
        Boundary::Source(maturity) => {
            let client = config.client.clone();
            // A block tag (`safe`, `finalized`) costs one RPC call per head and cannot move
            // faster than the chain's finality cadence, so on a sub-second chain resolving it
            // per head is wasted budget. Resolve at most once per head-poll interval; the heads
            // in between carry no information the next lookup will not. A fixed lag is
            // arithmetic and keeps per-head granularity.
            let heads: stream_util::BoxedStream<u64> = if maturity.needs_rpc() {
                throttle_heads(heads, config.head_poll_interval).boxed()
            } else {
                heads.boxed()
            };
            heads
                .then(move |head| {
                    let client = client.clone();
                    async move { (head, maturity.mature_height(&client, head).await) }
                })
                .map(move |(head, mature)| match mature {
                    Ok(mature) => mature,
                    Err(err) => {
                        tracing::info!(
                            head,
                            %maturity,
                            %err,
                            "could not resolve mature height for this head; retrying on the next one"
                        );
                        None
                    }
                })
                .boxed()
        }
        Boundary::Attested(rx) => {
            // Each head and each change of the published bound is a candidate, so an
            // attestation landing between heads is acted on without waiting. The bound is
            // clamped to the newest head *this* subscription has delivered: the attestors may be
            // ahead of the node we read from, and a released height above that node's head fails
            // its fetch, which the outer layer treats as a dead connection and tears the whole
            // batch down. Same invariant `Maturity::mature_height` keeps for block tags. The
            // stream ends when the heads end, so a silent subscription still reconnects.
            enum Obs {
                Head(u64),
                Bound(Option<u64>),
                End,
            }
            let on_heads = heads
                .map(Obs::Head)
                .chain(futures::stream::once(futures::future::ready(Obs::End)));
            let on_bounds = watch_values(rx).map(Obs::Bound);
            futures::stream::select(on_heads, on_bounds)
                .take_while(|obs| futures::future::ready(!matches!(obs, Obs::End)))
                .scan((None, None), |(head, bound), obs| {
                    match obs {
                        // High-water mark: heads arrive from the subscription and the poll
                        // interleaved, so a lagging poll can land after a newer head and must
                        // not pull the clamp back below what this node has already shown us.
                        Obs::Head(h) => *head = newest_head(*head, h),
                        Obs::Bound(b) => *bound = b,
                        Obs::End => unreachable!("filtered by take_while"),
                    }
                    futures::future::ready(Some(clamp_to_head(*bound, *head)))
                })
                .boxed()
        }
    };
    let mut stream_n = fetch_heights(config.start_height, bounds).boxed();

    let mut blocks = tokio::task::JoinSet::new();

    async_stream::stream! {
        loop {
            tokio::select! {
                // TASK 1] Poll source chain headers
                Some(n) = stream_n.next() => {

                    // Backpressure: limit the number of blocks which can be fetched
                    // concurrently to `max_concurrency`.
                    while blocks.len() >= config.max_concurrency.get() {

                        // Tries to drain existing blocks to make space for new ones.
                        if let Some(block) = blocks.join_next().await {
                            match block
                            {
                                Ok(Ok(block)) => yield Ok(block),
                                Ok(Err(Interrupt::Cont(err))) => yield Err(err),
                                // User-initiated shutdown: surface a typed `Shutdown` error and
                                // terminate the stream. The outer `StreamRoots` layer recognizes
                                // this and exits cleanly instead of treating the stream end as a
                                // connection failure and reconnecting.
                                Ok(Err(Interrupt::Stop)) => {
                                    yield Err(Error::Shutdown);
                                    return;
                                }
                                Err(err) => {
                                    if err.is_panic() {
                                        std::panic::resume_unwind(err.into_panic());
                                    }
                                }
                            }
                        }
                    }

                    let eth = config.client.clone();
                    let encoding = config.encoding;

                    // Actual block fetching. No more than `max_concurrency` blocks may be
                    // fetched at once. `n` is already a mature height.
                    blocks.spawn(async move {
                        retry_block_level(n, || eth.get_block(n, encoding))
                            .await
                            .map_interrupt(Error::Client)
                    });
                }
                // TASK 2] Drain fetched blocks (out-of-order)
                Some(block) = blocks.join_next(), if !blocks.is_empty() => {
                    match block
                    {
                        Ok(Ok(block)) => yield Ok(block),
                        Ok(Err(Interrupt::Cont(err))) => yield Err(err),
                        // User-initiated shutdown: surface a typed `Shutdown` error and terminate
                        // the stream so the outer layer exits cleanly rather than reconnecting.
                        Ok(Err(Interrupt::Stop)) => {
                            yield Err(Error::Shutdown);
                            return;
                        }
                        Err(err) => {
                            if err.is_panic() {
                                std::panic::resume_unwind(err.into_panic());
                            }
                        }
                    }
                }
                else => {
                    // Eth stream has terminated and all block fetching tasks have completed, it is
                    // safe to exit the stream now. This should not happen under normal
                    // circumstances as the eth stream is supposed to be infinite and should be
                    // treated by callers as a connection failure.
                    break;
                }
            }
        }
    }
    .boxed()
}

/// Fetch one height, again after a growing delay (up to [`HEIGHT_RETRIES`]) if the endpoints
/// answered but the block was unusable ([`eth::Error::is_block_level`]). An error leaving the
/// fetch loop rebuilds the pipeline and drops the finished roots of every later height. Dead
/// connections and unrecoverable blocks go up at once.
async fn retry_block_level<T, F, Fut>(height: u64, mut fetch: F) -> Result<T, Interrupt<eth::Error>>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, Interrupt<eth::Error>>>,
{
    let mut retries = 0;
    let mut delay = HEIGHT_RETRY_DELAY;
    loop {
        match fetch().await {
            Err(Interrupt::Cont(err))
                if err.is_block_level() && !err.is_unrecoverable() && retries < HEIGHT_RETRIES =>
            {
                retries += 1;
                tracing::warn!(
                    height,
                    retry = retries,
                    of = HEIGHT_RETRIES,
                    ?delay,
                    %err,
                    "block unusable; fetching this height again without resetting the pipeline"
                );
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    _ = tokio::signal::ctrl_c() => return Err(Interrupt::Stop),
                }
                delay *= 2;
            }
            outcome => return outcome,
        }
    }
}

/// [`heights_to_fetch`], fused, as the fetch loop consumes it.
///
/// The loop reads it from a `tokio::select!` branch. When the heads end while block fetches are
/// still in flight, `select!` disables that branch for one iteration only and polls it again on
/// the next; without the fuse that poll travels down to whatever ended the heads (#1441).
fn fetch_heights<B>(start: u64, bounds: B) -> impl futures::stream::FusedStream<Item = u64>
where
    B: futures::Stream<Item = Option<u64>>,
{
    use futures::StreamExt as _;
    heights_to_fetch(start, bounds).fuse()
}

/// The heights to fetch, in order, as candidate upper `bounds` arrive.
///
/// A bound of `None` (nothing resolvable yet) or one that does not advance past what has already
/// been released contributes nothing, so heads, tag lookups and attested-height changes can all
/// feed this freely and out of step with each other. Every height from `start` upwards is
/// released exactly once.
fn heights_to_fetch<B>(start: u64, bounds: B) -> impl futures::Stream<Item = u64>
where
    B: futures::Stream<Item = Option<u64>>,
{
    use futures::StreamExt as _;
    bounds
        .filter_map(futures::future::ready)
        .scan(start, |next_unfetched, bound| {
            let range = eth::Maturity::newly_mature(*next_unfetched, bound);
            if !range.is_empty() {
                *next_unfetched = bound + 1;
            }
            futures::future::ready(Some(futures::stream::iter(range)))
        })
        .flatten()
}

/// An externally published bound, limited to the newest head this subscription has seen.
/// `None` until both are known: a bound with no head to clamp against must not release anything.
fn clamp_to_head(bound: Option<u64>, head: Option<u64>) -> Option<u64> {
    Some(bound?.min(head?))
}

/// The newest head seen so far. Heads reach the attested pipeline from two sources, the
/// `newHeads` subscription and the periodic `eth_blockNumber` poll, and they interleave, so an
/// observation is only allowed to move the mark forward: a poll answered before a newer head
/// arrived must not lower the clamp and withhold heights that are already fetchable.
fn newest_head(seen: Option<u64>, observed: u64) -> Option<u64> {
    Some(seen.map_or(observed, |s| s.max(observed)))
}

/// What a silent `newHeads` subscription means once the node has been asked for its head.
#[derive(Debug, PartialEq, Eq)]
enum Silence {
    /// The node agrees nothing new has happened; keep waiting.
    QuietChain,
    /// The chain advanced (or the node is unreachable) while the subscription said nothing.
    DeadSubscription,
}

/// `baseline` is the newest head this stream knows about: the last one the subscription
/// delivered, or, when it has delivered nothing yet, the last probe. Returns the verdict and the
/// baseline to carry forward, so a subscription that is silent from the start is judged against
/// its own first probe on the next round rather than never.
fn judge_silence(baseline: Option<u64>, probe: Result<u64, String>) -> (Silence, Option<u64>) {
    match (baseline, probe) {
        (None, Ok(head)) => (Silence::QuietChain, Some(head)),
        (Some(seen), Ok(head)) if head <= seen => (Silence::QuietChain, Some(seen)),
        (_, Ok(head)) => (Silence::DeadSubscription, Some(head)),
        (seen, Err(_)) => (Silence::DeadSubscription, seen),
    }
}

/// Ends a head-number stream when it stays silent for `timeout` and the node, asked directly,
/// says the chain has moved on or cannot be reached. A chain that genuinely produced no block
/// (dev chains mining on demand, a stalled rollup) keeps the stream open. Ending the stream is
/// what makes the outer layer reconnect, so a dead socket surfaces as a reconnect instead of
/// as an endless "nothing new to fetch".
pub(crate) fn end_on_silence(
    heads: stream_util::BoxedStream<u64>,
    client: eth::Client,
    timeout: std::time::Duration,
    baseline: Option<u64>,
) -> impl futures::stream::FusedStream<Item = u64> {
    end_on_silence_with(
        heads,
        move || {
            let client = client.clone();
            async move {
                match tokio::time::timeout(timeout, client.get_last_block()).await {
                    Ok(Ok(head)) => Ok(head),
                    Ok(Err(err)) => Err(err.to_string()),
                    Err(_) => Err("head probe timed out".to_owned()),
                }
            }
        },
        timeout,
        baseline,
    )
}

/// [`end_on_silence`] with the "what is the node's head?" probe as a parameter, so the watchdog
/// can be exercised without a live client.
///
/// The result is fused: once it ends, further polls return `None`. Consumers do poll it again
/// (the fetch loop's `tokio::select!` re-polls a branch it disabled on the next iteration, and
/// `Chain`/`Then`/`Flatten` pass that poll straight through), and a bare `unfold` panics on a poll
/// after `Ready(None)` (#1441).
fn end_on_silence_with<P, F>(
    heads: stream_util::BoxedStream<u64>,
    probe: P,
    timeout: std::time::Duration,
    baseline: Option<u64>,
) -> impl futures::stream::FusedStream<Item = u64>
where
    P: Fn() -> F + Send + 'static,
    F: std::future::Future<Output = Result<u64, String>> + Send,
{
    use futures::StreamExt as _;
    futures::stream::unfold(
        (heads, probe, baseline),
        move |(mut heads, probe, mut baseline)| async move {
            loop {
                match tokio::time::timeout(timeout, heads.next()).await {
                    Ok(Some(head)) => return Some((head, (heads, probe, Some(head)))),
                    Ok(None) => return None,
                    Err(_) => {
                        let probe_result = probe().await;
                        let (verdict, next_baseline) =
                            judge_silence(baseline, probe_result.clone());
                        match verdict {
                            Silence::QuietChain => {
                                tracing::debug!(
                                    ?baseline,
                                    probe = ?probe_result,
                                    silent_for = ?timeout,
                                    "no new heads, and the node agrees the chain is quiet"
                                );
                                baseline = next_baseline;
                            }
                            Silence::DeadSubscription => {
                                tracing::warn!(
                                    ?baseline,
                                    probe = ?probe_result,
                                    silent_for = ?timeout,
                                    "newHeads subscription went silent while the chain moved on; \
                                     ending the stream so it reconnects"
                                );
                                return None;
                            }
                        }
                    }
                }
            }
        },
    )
    .fuse()
}

/// The current value of a watch channel, then every subsequent change, until the sender is gone.
fn watch_values<T: Copy + Send + Sync + 'static>(
    rx: tokio::sync::watch::Receiver<T>,
) -> impl futures::Stream<Item = T> {
    futures::stream::unfold((rx, true), |(mut rx, first)| async move {
        if !first && rx.changed().await.is_err() {
            return None;
        }
        let value = *rx.borrow_and_update();
        Some((value, (rx, false)))
    })
}

/// Pace heads to at most one per `interval`: the first passes immediately, a head arriving
/// inside the interval is held (the newest replaces an older held one) and released when the
/// interval elapses, and a head arriving after the interval passes at once. Nothing is lost:
/// a burst followed by silence still releases its last head, so a consumer that resolves a
/// block tag per head sees the newest height within one interval. A zero interval passes
/// everything. Ends when `heads` ends (flushing a held head first), so a dead subscription
/// still surfaces to the caller.
pub(crate) fn throttle_heads<S>(
    heads: S,
    interval: std::time::Duration,
) -> impl futures::Stream<Item = u64>
where
    S: futures::Stream<Item = u64> + Send + 'static,
{
    use futures::StreamExt as _;
    async_stream::stream! {
        let mut heads = heads.boxed();
        let mut last_release: Option<tokio::time::Instant> = None;
        let mut held: Option<u64> = None;
        loop {
            let release_at = match (held, last_release) {
                (Some(_), Some(last)) => Some(last + interval),
                _ => None,
            };
            tokio::select! {
                head = heads.next() => match head {
                    Some(head) => {
                        let now = tokio::time::Instant::now();
                        let due = interval.is_zero()
                            || last_release.is_none_or(|last| now.saturating_duration_since(last) >= interval);
                        if due {
                            last_release = Some(now);
                            held = None;
                            yield head;
                        } else {
                            held = Some(head);
                        }
                    }
                    None => {
                        if let Some(head) = held.take() {
                            yield head;
                        }
                        break;
                    }
                },
                _ = async { tokio::time::sleep_until(release_at.expect("guarded")).await }, if release_at.is_some() => {
                    if let Some(head) = held.take() {
                        last_release = Some(tokio::time::Instant::now());
                        yield head;
                    }
                }
            }
        }
    }
}

/// Head numbers read by polling `eth_blockNumber` every `interval`. Alongside a subscription it
/// is the liveness floor; over HTTP it is the only head source. Failed or timed-out polls yield
/// nothing and the next tick tries again.
pub(crate) fn polled_heads(
    client: eth::Client,
    interval: std::time::Duration,
    timeout: std::time::Duration,
) -> impl futures::Stream<Item = u64> {
    use futures::StreamExt as _;
    // `Delay` rather than tokio's default `Burst`: the consumer may not poll this stream while
    // it drains a seeded `start..=head` range, and after a long catch-up the missed ticks would
    // otherwise fire back-to-back as a flood of `eth_blockNumber` calls on the same connection
    // that carries block fetches.
    let mut ticker = tokio::time::interval(interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    futures::stream::unfold(ticker, |mut ticker| async move {
        ticker.tick().await;
        Some(((), ticker))
    })
    .skip(1) // the first tick fires immediately; callers seed the first head themselves
    .then(move |_| {
        let client = client.clone();
        async move {
            match tokio::time::timeout(timeout, client.get_last_block()).await {
                Ok(Ok(n)) => Some(n),
                Ok(Err(err)) => {
                    tracing::debug!(%err, "head poll failed; waiting for the next tick");
                    None
                }
                Err(_) => {
                    tracing::debug!("head poll timed out; waiting for the next tick");
                    None
                }
            }
        }
    })
    .filter_map(futures::future::ready)
}

/// Merge subscription head numbers with polled head numbers. `subscribed` yields `Some(n)` per
/// header and must be followed by a `None` sentinel when the subscription ends; the merged
/// stream ends there, so a dead socket still surfaces as "stream ended" to the caller. Polled
/// values are plain `Some(n)`.
fn merge_heads<S, P>(subscribed: S, polled: P) -> impl futures::Stream<Item = u64>
where
    S: futures::Stream<Item = Option<u64>>,
    P: futures::Stream<Item = Option<u64>>,
{
    use futures::StreamExt as _;
    let subscribed = subscribed.chain(futures::stream::once(futures::future::ready(None)));
    futures::stream::select(subscribed, polled)
        .take_while(|head| futures::future::ready(head.is_some()))
        .filter_map(futures::future::ready)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt as _;

    /// Head numbers that stay silent after `heads`, so the watchdog's timeout fires.
    fn then_silent(heads: Vec<u64>) -> stream_util::BoxedStream<u64> {
        futures::stream::iter(heads)
            .chain(futures::stream::pending())
            .boxed()
    }

    /// A probe reporting the chain at `head`: the node has moved on, so silence means a dead
    /// subscription and the watchdog ends the stream.
    fn chain_at(head: u64) -> impl Fn() -> futures::future::Ready<Result<u64, String>> + Send {
        move || futures::future::ready(Ok(head))
    }

    // Regression (3.138.0-devnet, #1441): after the watchdog ended the stream, the fetch loop's
    // `tokio::select!` polled it again while block fetches were still in flight. The unfold
    // underneath panicked with "Unfold must not be polled after it returned `Poll::Ready(None)`"
    // and took the attestor down on every ETH RPC disconnect.
    #[tokio::test]
    async fn the_silence_watchdog_can_be_polled_again_after_it_ends() {
        let mut heads = end_on_silence_with(
            then_silent(vec![10, 11]),
            chain_at(20),
            std::time::Duration::from_millis(20),
            None,
        )
        .boxed();
        assert_eq!(heads.next().await, Some(10));
        assert_eq!(heads.next().await, Some(11));
        assert_eq!(heads.next().await, None, "silence + a moving chain ends it");
        assert_eq!(heads.next().await, None, "polling again must not panic");
        assert_eq!(heads.next().await, None);
    }

    // The same, through the exact pipeline the source-maturity path builds: the seed head
    // chained before the watchdog, a per-head bound resolution, then `heights_to_fetch`.
    #[tokio::test]
    async fn the_fetch_heights_can_be_polled_again_after_the_heads_end() {
        let heads =
            futures::stream::once(futures::future::ready(10u64)).chain(end_on_silence_with(
                then_silent(vec![11, 12]),
                chain_at(20),
                std::time::Duration::from_millis(20),
                Some(10),
            ));
        let bounds = heads.then(|head| async move { Some(head) }).boxed();
        let mut stream_n = fetch_heights(10, bounds).boxed();
        let mut got = Vec::new();
        while let Some(n) = stream_n.next().await {
            got.push(n);
        }
        assert_eq!(got, vec![10, 11, 12]);
        // `tokio::select!` re-polls a disabled branch on the next loop iteration.
        assert_eq!(stream_n.next().await, None);
        assert_eq!(stream_n.next().await, None);
    }

    #[tokio::test]
    async fn heights_to_fetch_releases_each_height_once_and_ignores_non_advancing_bounds() {
        let bounds = futures::stream::iter([None, Some(5), Some(5), Some(3), None, Some(8)]);
        let got: Vec<u64> = heights_to_fetch(3, bounds).collect().await;
        assert_eq!(got, vec![3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn a_lagging_poll_never_lowers_the_observed_head() {
        assert_eq!(newest_head(None, 100), Some(100));
        assert_eq!(
            newest_head(Some(100), 105),
            Some(105),
            "newer head advances"
        );
        assert_eq!(
            newest_head(Some(105), 100),
            Some(105),
            "a stale poll answered late keeps the high-water mark"
        );
        assert_eq!(
            clamp_to_head(Some(104), newest_head(Some(105), 100)),
            Some(104),
            "so a bound already fetchable is not withheld by it"
        );
    }

    #[test]
    fn the_attested_bound_never_exceeds_the_observed_head() {
        assert_eq!(clamp_to_head(None, None), None);
        assert_eq!(
            clamp_to_head(Some(100), None),
            None,
            "no head yet: release nothing"
        );
        assert_eq!(clamp_to_head(None, Some(100)), None);
        assert_eq!(clamp_to_head(Some(100), Some(150)), Some(100));
        assert_eq!(
            clamp_to_head(Some(150), Some(100)),
            Some(100),
            "lagging node: clamp"
        );
    }

    #[test]
    fn silence_is_only_fatal_when_the_chain_moved_or_the_node_is_gone() {
        assert_eq!(
            judge_silence(Some(100), Ok(100)),
            (Silence::QuietChain, Some(100))
        );
        assert_eq!(
            judge_silence(Some(100), Ok(99)),
            (Silence::QuietChain, Some(100))
        );
        assert_eq!(
            judge_silence(Some(100), Ok(101)),
            (Silence::DeadSubscription, Some(101))
        );
        assert_eq!(
            judge_silence(Some(100), Err("connection refused".into())),
            (Silence::DeadSubscription, Some(100))
        );
    }

    /// A subscription silent from the very start has no head to compare against. The first
    /// probe becomes the baseline, so the *second* silent round catches a chain that moved.
    #[test]
    fn a_subscription_silent_from_the_start_is_judged_against_its_first_probe() {
        let (verdict, baseline) = judge_silence(None, Ok(5));
        assert_eq!((verdict, baseline), (Silence::QuietChain, Some(5)));
        assert_eq!(
            judge_silence(baseline, Ok(5)),
            (Silence::QuietChain, Some(5)),
            "still nothing happened"
        );
        assert_eq!(
            judge_silence(baseline, Ok(6)),
            (Silence::DeadSubscription, Some(6)),
            "the chain moved and the subscription said nothing"
        );
    }

    #[tokio::test]
    async fn heights_to_fetch_releases_nothing_below_start() {
        let bounds = futures::stream::iter([Some(2), Some(1)]);
        let got: Vec<u64> = heights_to_fetch(3, bounds).collect().await;
        assert!(got.is_empty());
    }

    /// An attested bound advancing releases the newly covered range without waiting for a source
    /// head, and the initial `None` holds everything back.
    #[tokio::test]
    async fn attested_bound_changes_drive_the_walk_on_their_own() {
        let (tx, rx) = tokio::sync::watch::channel(None);
        let mut heights = Box::pin(heights_to_fetch(10, watch_values(rx)));

        let nothing_yet =
            tokio::time::timeout(std::time::Duration::from_millis(50), heights.next()).await;
        assert!(
            nothing_yet.is_err(),
            "no bound published, nothing may be fetched"
        );

        tx.send(Some(12)).unwrap();
        let mut got = vec![];
        for _ in 0..3 {
            got.push(heights.next().await.unwrap());
        }
        assert_eq!(got, vec![10, 11, 12]);

        tx.send(Some(11)).unwrap(); // a bound moving backwards releases nothing
        tx.send(Some(13)).unwrap();
        assert_eq!(heights.next().await, Some(13));

        drop(tx);
        assert_eq!(heights.next().await, None, "sender gone, stream ends");
    }

    #[tokio::test]
    async fn merged_heads_keep_flowing_from_polls_while_the_subscription_is_silent() {
        // Subscription acknowledged but never delivers; polls carry the stream.
        let silent = futures::stream::pending::<Option<u64>>();
        let polls = futures::stream::iter(vec![Some(4u64), Some(6)]);
        let got: Vec<u64> = merge_heads(silent, polls).take(2).collect().await;
        assert_eq!(got, vec![4, 6]);
    }

    #[tokio::test(start_paused = true)]
    async fn throttled_heads_release_the_first_at_once_and_the_newest_after_the_interval() {
        // A burst of three heads: 1 passes immediately, 2 is superseded by 3 while held, and 3
        // is released when the interval elapses (the paused clock auto-advances to the timer).
        let heads = futures::stream::iter(vec![1u64, 2, 3]).chain(futures::stream::pending());
        let passed: Vec<u64> = throttle_heads(heads, std::time::Duration::from_secs(12))
            .take(2)
            .collect()
            .await;
        assert_eq!(passed, vec![1, 3]);
    }

    #[tokio::test(start_paused = true)]
    async fn throttled_heads_pass_spaced_heads_through_untouched() {
        let heads = futures::stream::unfold(0u64, |n| async move {
            if n == 3 {
                return None;
            }
            if n > 0 {
                tokio::time::sleep(std::time::Duration::from_secs(13)).await;
            }
            Some((n + 1, n + 1))
        });
        let passed: Vec<u64> = throttle_heads(heads, std::time::Duration::from_secs(12))
            .collect()
            .await;
        assert_eq!(passed, vec![1, 2, 3]);
    }

    #[tokio::test(start_paused = true)]
    async fn throttled_heads_flush_a_held_head_when_the_source_ends() {
        let heads = futures::stream::iter(vec![1u64, 2]);
        let passed: Vec<u64> = throttle_heads(heads, std::time::Duration::from_secs(12))
            .collect()
            .await;
        assert_eq!(passed, vec![1, 2]);
    }

    #[tokio::test]
    async fn a_zero_interval_throttles_nothing() {
        let heads = futures::stream::iter(vec![5u64, 6, 7]);
        let passed: Vec<u64> = throttle_heads(heads, std::time::Duration::ZERO)
            .collect()
            .await;
        assert_eq!(passed, vec![5, 6, 7]);
    }

    #[tokio::test]
    async fn merged_heads_flow_from_polls_alone_when_there_is_no_subscription() {
        // HTTP transport: the subscribed side is `pending()` — never yields, never ends — and
        // the polls are the only head source.
        let polled = futures::stream::iter(vec![Some(7), Some(8), Some(9)]);
        let merged = merge_heads(futures::stream::pending(), polled);
        let heads: Vec<u64> = merged.take(3).collect().await;
        assert_eq!(heads, vec![7, 8, 9]);
    }

    #[tokio::test]
    async fn merged_heads_end_when_the_subscription_ends() {
        let subscribed = futures::stream::iter(vec![Some(1u64), Some(2)]);
        let polls = futures::stream::pending::<Option<u64>>();
        let got: Vec<u64> = merge_heads(subscribed, polls).collect().await;
        assert_eq!(got, vec![1, 2]);
    }

    // ---- retrying one height instead of rebuilding the pipeline ----

    type Fetched = Result<u64, Interrupt<eth::Error>>;

    /// Run `retry_block_level` against scripted fetch outcomes, in order. Returns the result, how
    /// many times the height was fetched, and how long (on the paused clock) it waited.
    async fn run_scripted(outcomes: Vec<Fetched>) -> (Fetched, usize, std::time::Duration) {
        let calls = std::cell::Cell::new(0usize);
        let outcomes = std::cell::RefCell::new(outcomes.into_iter());
        let start = tokio::time::Instant::now();
        let result = retry_block_level(5, || {
            calls.set(calls.get() + 1);
            let next = outcomes
                .borrow_mut()
                .next()
                .expect("fetched more often than the script allows");
            async move { next }
        })
        .await;
        (result, calls.get(), start.elapsed())
    }

    fn unusable() -> Interrupt<eth::Error> {
        Interrupt::Cont(eth::Error::BlockHeaderRootsMismatch(5))
    }

    #[tokio::test(start_paused = true)]
    async fn an_unusable_block_is_fetched_again_with_a_growing_delay() {
        let (result, calls, waited) =
            run_scripted(vec![Err(unusable()), Err(unusable()), Ok(5)]).await;
        assert!(matches!(result, Ok(5)));
        assert_eq!(calls, 3);
        assert_eq!(waited, HEIGHT_RETRY_DELAY + HEIGHT_RETRY_DELAY * 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_block_that_stays_unusable_is_handed_up_after_the_retries() {
        let (result, calls, _) =
            run_scripted((0..=HEIGHT_RETRIES).map(|_| Err(unusable())).collect()).await;
        assert!(matches!(
            result,
            Err(Interrupt::Cont(eth::Error::BlockHeaderRootsMismatch(5)))
        ));
        assert_eq!(calls, HEIGHT_RETRIES + 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_block_the_endpoints_do_not_have_yet_is_retried_too() {
        let missing = || Err(Interrupt::Cont(eth::Error::FailedToGetBlock(5)));
        let (result, calls, _) = run_scripted(vec![missing(), Ok(5)]).await;
        assert!(matches!(result, Ok(5)));
        assert_eq!(calls, 2);
    }

    /// A dead connection, a block no retry can fix and a shutdown all go up on the first
    /// failure: retrying would only delay the reconnect, the typed error, or the exit.
    #[tokio::test(start_paused = true)]
    async fn only_block_level_failures_that_may_change_are_retried() {
        let connection = Err(Interrupt::Cont(eth::Error::FailedToGetChainId(
            "connection reset".into(),
        )));
        let (result, calls, waited) = run_scripted(vec![connection]).await;
        assert!(matches!(
            result,
            Err(Interrupt::Cont(eth::Error::FailedToGetChainId(_)))
        ));
        assert_eq!((calls, waited), (1, std::time::Duration::ZERO));

        let undecodable = Err(Interrupt::Cont(eth::Error::RawBlockDecode(
            5,
            "bad rlp".into(),
        )));
        let (result, calls, waited) = run_scripted(vec![undecodable]).await;
        assert!(matches!(
            result,
            Err(Interrupt::Cont(eth::Error::RawBlockDecode(..)))
        ));
        assert_eq!((calls, waited), (1, std::time::Duration::ZERO));

        let (result, calls, waited) = run_scripted(vec![Err(Interrupt::Stop)]).await;
        assert!(matches!(result, Err(Interrupt::Stop)));
        assert_eq!((calls, waited), (1, std::time::Duration::ZERO));
    }

    #[test]
    fn a_height_that_keeps_failing_ends_the_stream_and_progress_resets_the_count() {
        let mut stall = Stall::default();
        for _ in 1..MAX_STALLED_FAILURES {
            assert!(!stall.record(7));
        }
        assert!(
            stall.record(7),
            "the last allowed failure at one height gives up"
        );

        // The next height moved on, so a different block is failing: counted afresh.
        let mut stall = Stall::default();
        for _ in 1..MAX_STALLED_FAILURES {
            assert!(!stall.record(7));
        }
        for _ in 1..MAX_STALLED_FAILURES {
            assert!(!stall.record(8), "progress resets the count");
        }
        assert!(stall.record(8));
    }

    #[test]
    fn an_interrupt_is_recorded_apart_from_an_error_and_cleared_with_it() {
        let slot = UnrecoverableSlot::default();
        let held_by_the_caller = slot.clone();
        assert!(!held_by_the_caller.interrupted());

        slot.set_interrupted();
        assert!(held_by_the_caller.interrupted());
        assert!(
            held_by_the_caller.take().is_none(),
            "an interrupt is not an unrecoverable error"
        );

        slot.clear();
        assert!(!held_by_the_caller.interrupted());
    }

    #[test]
    fn the_unrecoverable_slot_is_shared_by_its_clones_and_emptied_by_taking() {
        let slot = UnrecoverableSlot::default();
        let held_by_the_caller = slot.clone();
        assert!(held_by_the_caller.take().is_none());

        // A stream built by `reset` writes through its own clone.
        slot.set(Error::Client(eth::Error::RawBlockDecode(
            9,
            "bad rlp".into(),
        )));
        let ended_by = held_by_the_caller
            .take()
            .expect("written through the clone");
        assert!(ended_by.is_unrecoverable());
        assert!(slot.take().is_none(), "taking empties it for every holder");
    }

    fn block(height: u64, hash: u64, parent: u64) -> stream_util::RootInfo {
        stream_util::RootInfo {
            height,
            hash: attestor_primitives::Digest::from_low_u64_be(hash),
            parent_hash: attestor_primitives::Digest::from_low_u64_be(parent),
            ..Default::default()
        }
    }

    fn heap_of(
        blocks: Vec<stream_util::RootInfo>,
    ) -> std::collections::BinaryHeap<std::cmp::Reverse<stream_util::RootInfo>> {
        blocks.into_iter().map(std::cmp::Reverse).collect()
    }

    #[test]
    fn a_linked_chain_is_delivered_in_order() {
        // Out of order, as the parallel root computations finish.
        let mut heap = heap_of(vec![
            block(12, 0xc, 0xb),
            block(10, 0xa, 0x9),
            block(11, 0xb, 0xa),
        ]);
        let mut prev_hash = None;
        let mut next = 10;
        while let Some(linked) = pop_linked(&mut heap, next, &mut prev_hash) {
            assert_eq!(linked.expect("linked").height, next);
            next += 1;
        }
        assert_eq!(next, 13);
        assert_eq!(
            prev_hash,
            Some(attestor_primitives::Digest::from_low_u64_be(0xc))
        );
    }

    #[test]
    fn a_root_waits_for_its_height() {
        let mut heap = heap_of(vec![block(11, 0xb, 0xa)]);
        assert!(pop_linked(&mut heap, 10, &mut None).is_none());
        assert_eq!(heap.len(), 1);
    }

    #[test]
    fn a_block_from_another_fork_is_not_delivered() {
        // Block 10 was delivered; the endpoint then serves an 11 that builds on a different 10.
        let mut prev_hash = Some(attestor_primitives::Digest::from_low_u64_be(0xa));
        let mut heap = heap_of(vec![block(11, 0xb, 0xf)]);
        let err = pop_linked(&mut heap, 11, &mut prev_hash)
            .expect("height 11 is ready")
            .expect_err("does not link to block 10");
        assert!(matches!(err, Error::ParentMismatch { height: 11, .. }));
        // Counts towards the stall limit, so a persistent mismatch ends the stream.
        assert!(err.is_block_level() && !err.is_unrecoverable());
        assert_eq!(
            prev_hash,
            Some(attestor_primitives::Digest::from_low_u64_be(0xa)),
            "the refetch must still link to the block already delivered"
        );
    }
}
