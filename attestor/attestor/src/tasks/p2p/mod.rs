//! libp2p gossip task.
//!
//! Differences from v1:
//!
//! - Gossips **lightweight votes** (`attestor_pool::Vote`), not full attestations.
//! - Receives outgoing votes via an `mpsc::Receiver<Vote>`, not a broadcast channel
//!   (we have one consumer, not many).
//! - Verifies incoming votes via the local `proof_cache` (peers must have produced their own
//!   AttestationData at that height to verify a remote BLS signature).

pub(crate) mod admission;
pub mod behavior;
mod identify_addrs;
pub mod protocols;

use std::sync::Arc;

use parity_scale_codec::{DecodeAll, Encode};
use tokio::sync::mpsc;

use attestor_pool::Vote;
use attestor_primitives::AttestorId;

use crate::error::Error;
use crate::shared::Shared;
use crate::vote::{verify_vote, VerifyResult};

/// Consecutive failed pings on a single connection before we reap it.
const MAX_PING_FAILURES: u32 = 3;

/// Consecutive failed *dials* to a peer before we drop it from the Kademlia routing table.
/// Kademlia never evicts on dial failure by itself, and peers re-share stale records with each
/// other, so a node that shut down while still registered on-chain would otherwise be redialed
/// forever (the deny-list only covers attestors that were chilled/kicked). Eviction is safe: if
/// the peer comes back it re-announces via identify/kad discovery and is re-added as usual.
const MAX_DIAL_FAILURES: u32 = 5;

/// Upper bound on locally-produced votes retained in the re-gossip outbox (see `outbox` in
/// [`run`]). Overflow drops the *oldest* entry — the height most likely to finalize without our
/// broadcast anyway.
const MAX_OUTBOX: usize = 256;

/// How often unfinalized local votes are re-gossiped while the outbox is non-empty. Re-sends also
/// fire immediately when gossip publishing first becomes possible again (mesh regained).
const RETRY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

/// How often reserved peers (boot, configured and finalized committee peers) that are not
/// connected are dialed again. Without it, a link closed by a network blip only comes back at
/// Kademlia's next periodic bootstrap, minutes later.
const REDIAL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(10);

/// Longest wait between redials of a reserved peer whose dials keep failing (a retired boot node
/// left in config, or a boot address now answering as another peer).
const REDIAL_BACKOFF_MAX: std::time::Duration = std::time::Duration::from_secs(300);

/// Per-peer redial backoff. After a failed dial, a reserved peer is next redialed after a delay
/// that doubles from [`REDIAL_INTERVAL`] up to [`REDIAL_BACKOFF_MAX`]; an established connection
/// clears it. Only reserved peers are tracked, so it stays committee-sized.
#[derive(Default)]
struct RedialBackoff(
    std::collections::HashMap<libp2p::PeerId, (std::time::Instant, std::time::Duration)>,
);

impl RedialBackoff {
    /// Whether `peer` may be redialed at `now`.
    fn ready(&self, peer: &libp2p::PeerId, now: std::time::Instant) -> bool {
        self.0.get(peer).is_none_or(|(next, _)| now >= *next)
    }

    /// Records a failed dial to `peer` at `now`; returns whether it is the first in a row.
    fn failed(&mut self, peer: libp2p::PeerId, now: std::time::Instant) -> bool {
        let (next, delay) = self
            .0
            .entry(peer)
            .or_insert((now, std::time::Duration::ZERO));
        let first = delay.is_zero();
        *delay = if first {
            REDIAL_INTERVAL
        } else {
            (*delay * 2).min(REDIAL_BACKOFF_MAX)
        };
        *next = now + *delay;
        first
    }

    fn connected(&mut self, peer: &libp2p::PeerId) {
        self.0.remove(peer);
    }
}

/// Votes for attestors with no known BLS key that one neighbour may relay in a burst before
/// [`UNKNOWN_VOTE_REFILL_PER_SEC`] applies. Honest relays only forward votes they verified, so
/// they send these only while our key store trails an election: at most one per new attestor per
/// height. A relay can also hand over a backlog at once: gossipsub keeps ~50 s of messages
/// (5 heartbeats of 10 s) for IHAVE/IWANT. The burst covers that window for a full 100-member
/// committee at the fastest (~1 s) heights net of refill (5,000 - 50 x 32 = 3,400). Screening such a
/// vote costs only its header decode, so a generous burst costs little.
const UNKNOWN_VOTE_BURST: f64 = 4096.0;

/// Steady rate at which a neighbour's [`UNKNOWN_VOTE_BURST`] budget refills: above a full
/// 100-member committee unknown to us at 5 s heights, or 25 members at the fastest (~1 s) heights.
const UNKNOWN_VOTE_REFILL_PER_SEC: f64 = 32.0;

/// After an eviction, how long further spent votes from the same peer are taken to be what was
/// already queued on its closing connections rather than a new flood.
const EVICTION_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// Peers tracked by [`UnknownVoteBudget`] before entries whose budget has refilled are dropped.
const UNKNOWN_VOTE_TRACKED_PEERS: usize = 1024;

/// Per-neighbour token bucket for gossiped votes naming an attestor we hold no BLS key for. Such
/// a vote is ignored, not rejected (our key store may lag an election), so gossipsub scoring never
/// sees it; this budget is what stops an unregistered peer from sending them without limit.
/// A peer keeps its spent budget across a disconnect, so reconnecting does not buy a new burst.
#[derive(Default)]
struct UnknownVoteBudget(std::collections::HashMap<libp2p::PeerId, PeerVoteBudget>);

struct PeerVoteBudget {
    tokens: f64,
    at: std::time::Instant,
    /// When the peer was last evicted. Within [`EVICTION_GRACE`] after it, further spent votes are
    /// what was already queued on the closing connections, not a new flood.
    evicted_at: Option<std::time::Instant>,
}

impl UnknownVoteBudget {
    fn refilled(tokens: f64, at: std::time::Instant, now: std::time::Instant) -> f64 {
        (tokens + now.saturating_duration_since(at).as_secs_f64() * UNKNOWN_VOTE_REFILL_PER_SEC)
            .min(UNKNOWN_VOTE_BURST)
    }

    /// Charges one unknown-attestor vote to `peer` at `now`; false once its budget is spent.
    fn spend(&mut self, peer: libp2p::PeerId, now: std::time::Instant) -> bool {
        if self.0.len() >= UNKNOWN_VOTE_TRACKED_PEERS && !self.0.contains_key(&peer) {
            self.0
                .retain(|_, b| Self::refilled(b.tokens, b.at, now) < UNKNOWN_VOTE_BURST);
        }
        let b = self.0.entry(peer).or_insert(PeerVoteBudget {
            tokens: UNKNOWN_VOTE_BURST,
            at: now,
            evicted_at: None,
        });
        b.tokens = Self::refilled(b.tokens, b.at, now);
        b.at = now;
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Records that `peer` is evicted at `now`; returns false if it already was within
    /// [`EVICTION_GRACE`], so what was queued on the closing connections is not a second eviction.
    /// Time-based rather than tied to connection events: a reconnect racing the close must neither
    /// reopen the guard early nor hold it shut.
    fn mark_evicted(&mut self, peer: &libp2p::PeerId, now: std::time::Instant) -> bool {
        let Some(b) = self.0.get_mut(peer) else {
            return false;
        };
        if b.evicted_at
            .is_some_and(|at| now.saturating_duration_since(at) < EVICTION_GRACE)
        {
            return false;
        }
        b.evicted_at = Some(now);
        true
    }
}

#[derive(builder::Builder)]
pub struct Config {
    pub boot_nodes: Vec<libp2p::Multiaddr>,
    /// Trusted committee peer IDs, admitted before any vote binds an attestor to a peer.
    /// These reserve inbound capacity only; discovery and BLS vote verification are unchanged.
    #[default(Vec::new())]
    pub reserved_peers: Vec<libp2p::PeerId>,
    pub public_addr: Option<String>,
    pub port: u16,
    #[default(false)]
    pub no_mdns: bool,

    #[specify_later]
    pub keypair: libp2p::identity::Keypair,
    #[specify_later]
    pub chain_key: attestor_primitives::ChainKey,
}

pub async fn run(
    shared: Arc<Shared>,
    cfg: Config,
    mut gossip_rx: mpsc::UnboundedReceiver<Vote>,
    mut peer_deactivated_rx: mpsc::UnboundedReceiver<crate::shared::PeerDeactivated>,
    mut peer_registry_rx: tokio::sync::watch::Receiver<Arc<crate::peer_registry::Registry>>,
) -> Result<(), Error> {
    use futures::StreamExt as _;

    let enable_mdns = !cfg.no_mdns;
    let chain_key = cfg.chain_key;
    let mut peer_registry = peer_registry_rx.borrow_and_update().clone();
    let mut minimum_registry_number = peer_registry.finalized_number;

    // Built before the swarm because the behavior needs the topic hash to install its
    // gossipsub peer-scoring topic parameters.
    let topic = libp2p::gossipsub::IdentTopic::new(format!("{chain_key}/attest"));

    let mut swarm = libp2p::SwarmBuilder::with_existing_identity(cfg.keypair)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default(),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )
        .map_err(|e| Error::P2p(e.into()))?
        .with_quic()
        .with_dns()
        .map_err(|e| Error::P2p(e.into()))?
        .with_behaviour(|k| behavior::P2PBehavior::new(k, enable_mdns, &topic))
        .map_err(|e| Error::P2p(anyhow::anyhow!("{e}")))?
        // libp2p's default idle_connection_timeout is ZERO: a connection holding no active
        // protocol stream is torn down immediately. Attestation topics are per-chain, so a
        // connection to an attestor serving a *different* chain never carries a gossipsub
        // stream — under the default it closes the instant identify finishes, mdns rediscovers
        // the peer, and the pair redials forever (observed in CI: ~300 reconnects per peer over
        // 28 minutes, destabilizing the local mesh during the genesis window). A real timeout
        // lets such connections sit idle instead of thrashing.
        .with_swarm_config(|c| c.with_idle_connection_timeout(std::time::Duration::from_secs(60)))
        .build();

    tracing::info!(%topic, "📫 subscribing to lightweight attestation gossip");
    swarm
        .behaviour_mut()
        .gossipsub
        .subscribe(&topic)
        .map_err(|e| Error::P2p(anyhow::anyhow!("{e}")))?;

    // Configured boot nodes are exempt from dial-failure eviction below: they are the rendezvous
    // points the mesh reforms through, so a temporarily-down bootnode must keep being retried
    // rather than dropped from the routing table.
    let mut boot_peers: std::collections::HashSet<libp2p::PeerId> =
        std::collections::HashSet::new();
    // Kept so the redial tick can put a boot address back if it was dropped.
    let mut boot_addrs: Vec<(libp2p::PeerId, libp2p::Multiaddr)> = Vec::new();
    let local_peer_id = *swarm.local_peer_id();
    for address in cfg.boot_nodes {
        let Some(peer_id) = address.iter().find_map(|p| match p {
            libp2p::multiaddr::Protocol::P2p(pid) => Some(pid),
            _ => None,
        }) else {
            tracing::error!(%address, "missing peer id in multiaddr");
            continue;
        };
        if peer_id == local_peer_id {
            tracing::warn!(%address, "ignoring own peer id in boot node multiaddr");
            continue;
        }
        boot_peers.insert(peer_id);
        boot_addrs.push((peer_id, address.clone()));
        swarm.behaviour_mut().kad.add_address(&peer_id, address);
    }

    // Reserve trusted inbound peers before listening. A seed with no boot peers cannot rely on
    // learning committee bindings from votes: Sybils may fill the unreserved pool first, leaving
    // legitimate attestors unable to connect and send the very vote that would reserve them.
    swarm.behaviour_mut().admission.set_committee_peers(
        peer_registry
            .registered_peers()
            .filter(|peer| *peer != local_peer_id),
        peer_registry.registration_required,
    );
    configure_bootstrap_admission(
        &mut swarm.behaviour_mut().admission,
        &boot_peers,
        &cfg.reserved_peers,
        local_peer_id,
        enable_mdns,
        cfg.public_addr.is_some(),
        &peer_registry,
    )
    .map_err(Error::P2p)?;

    if let Some(dns) = cfg.public_addr {
        let external: libp2p::Multiaddr = format!("/dns4/{}/tcp/{}", dns, cfg.port)
            .parse()
            .map_err(|e: libp2p::multiaddr::Error| Error::P2p(e.into()))?;
        tracing::info!(%external, "📰 broadcasting external address");
        swarm.add_external_address(external);
    }

    let listen_addr: libp2p::Multiaddr = format!("/ip4/0.0.0.0/tcp/{}", cfg.port)
        .parse()
        .map_err(|e: libp2p::multiaddr::Error| Error::P2p(e.into()))?;
    swarm
        .listen_on(listen_addr.clone())
        .map_err(|e| Error::P2p(e.into()))?;

    // Mesh-visibility hint: "≥1 gossipsub mesh peer on the attest topic", recomputed after every
    // swarm event. Used ONLY as the edge trigger for eagerly flushing the retry queue when the
    // mesh (re)forms — never as a gate on publishing. Gating publishes on it wedged the node
    // whenever the mesh regained peers without a swarm event (heartbeat GRAFTs, score recovery):
    // the flag stayed false, both publish paths were short-circuited, and the node never even
    // attempted to publish again. `try_publish`'s own error is the authoritative "no peers"
    // signal (and with flood_publish, topic peers — not mesh membership — are what publishing
    // actually needs).
    let mut can_broadcast = false;

    // Per-height pending buffer for incoming votes that arrived before our local production
    // reached that height. Drained when `shared.local_produced_rx` changes.
    //
    // Keyed by attestor within each height so a peer flooding garbage votes that *claim* active
    // attestor identities can occupy at most one slot per claimed attestor — it can no longer
    // push legitimate early votes out of a shared per-height queue (one-vote-per-attestor holds
    // even before BLS verification is possible).
    //
    // The per-height cap must cover the *whole* committee: a lagging node can receive every peer's
    // vote for a height before it produces local data, and quorum for a full committee is well
    // above any smaller cap. Spillover is dropped with `Acceptance::Ignore`, and under gossipsub
    // Strict validation an `Ignore`d message stays in the seen-cache and is *never* redelivered —
    // so a dropped vote is lost to this node permanently and the height can miss quorum. Sizing
    // from `MAX_ATTESTORS` (the runtime committee bound) guarantees we never drop a distinct
    // attestor's early vote, while the per-attestor keying still bounds memory to the committee.
    const MAX_PENDING_PER_HEIGHT: usize = common::constants::MAX_ATTESTORS;
    let mut pending_votes: PendingVotes = std::collections::HashMap::new();

    // Modern libp2p ping no longer tears down a connection on repeated failures; we do it
    // ourselves. Tracks consecutive failed pings per connection and reaps the connection once it
    // crosses MAX_PING_FAILURES so a wedged socket can't silently starve the mesh.
    let mut ping_failures: std::collections::HashMap<libp2p::swarm::ConnectionId, u32> =
        std::collections::HashMap::new();

    // Consecutive failed dial attempts per peer (transport-level failures only — timeouts,
    // refused, handshake errors). Cleared the moment any connection to the peer is established,
    // so only genuinely unreachable peers accumulate towards MAX_DIAL_FAILURES. Bounded by the
    // set of peers we actually dial (committee-sized), and entries are removed on eviction.
    let mut dial_failures: std::collections::HashMap<libp2p::PeerId, u32> =
        std::collections::HashMap::new();
    let mut redial_backoff = RedialBackoff::default();
    let mut unknown_votes = UnknownVoteBudget::default();

    // Finalized controller → networking identity bindings take priority over gossip. During
    // rollout, BLS-verified votes may supply a temporary binding only for active controllers
    // with no registered key. Retained inactive bindings support eviction and a bounded deny
    // history; a controller's new finalized key replaces its previous binding.
    let mut peers_by_attestor: Vec<(AttestorId, libp2p::PeerId)> = Vec::new();
    apply_peer_registry(
        &mut swarm,
        &mut peers_by_attestor,
        &peer_registry,
        &cfg.reserved_peers,
        &mut minimum_registry_number,
    );
    ensure_local_peer_key(&peer_registry, &shared.attestor_id, local_peer_id)
        .map_err(Error::P2p)?;

    let mut local_produced_rx = shared.local_produced_rx.clone();
    let mut latest_finalized_rx = shared.latest_finalized_rx.clone();

    // Outbox of locally-produced votes, re-gossiped on a fixed interval (and when the mesh
    // re-forms) until their height finalizes on-chain. A vote used to leave the queue on publish
    // *success* — but gossipsub returning Ok only means the message was handed to ≥1 connection,
    // not that any peer received it. During the CI genesis deadlock all three chain-4 attestors
    // "successfully" published their genesis vote seconds after boot, every copy evaporated in
    // connection churn, and with no re-send the 3-vote quorum could never assemble: each attestor
    // waited on BlockAttested(genesis) forever while anvil kept mining. Keeping votes queued
    // until *finalization* (pruned by the `latest_finalized_rx` arm below) makes any single lost
    // publish self-healing at the next tick instead of permanent.
    let mut outbox: std::collections::VecDeque<Vote> = std::collections::VecDeque::new();
    let mut retry_tick = tokio::time::interval(RETRY_INTERVAL);
    retry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut redial_tick = tokio::time::interval(REDIAL_INTERVAL);
    redial_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            biased;
            _ = shared.token.cancelled() => return Ok(()),

            result = peer_registry_rx.changed() => {
                if result.is_err() {
                    return Err(Error::P2p(anyhow::anyhow!("finalized peer registry task stopped")));
                }
                let next = peer_registry_rx.borrow_and_update().clone();
                if next.finalized_number < minimum_registry_number {
                    tracing::debug!(observed = next.finalized_number, minimum = minimum_registry_number,
                        "ignoring registry older than observed membership removal");
                    continue;
                }
                ensure_local_peer_key(&next, &shared.attestor_id, local_peer_id).map_err(Error::P2p)?;
                update_peer_registry(&mut swarm, &mut peers_by_attestor, &peer_registry, &next,
                    &cfg.reserved_peers, &mut minimum_registry_number);
                peer_registry = next;
            }

            // Outgoing — production gives us a freshly built local vote to gossip. Always drain
            // the channel (even while peerless): the channel is unbounded, so draining
            // unconditionally is what keeps it from growing; anything unpublishable goes to the
            // bounded retry queue. Always *attempt* the publish — `try_publish` failing is the
            // authoritative no-peers signal; pre-gating on the mesh hint wedged publishing
            // whenever the hint went stale-false (see `can_broadcast`).
            Some(vote) = gossip_rx.recv() => {
                // Publish eagerly, but queue regardless of the result: Ok is not delivery (see
                // the outbox comment above), so the vote stays until its height finalizes.
                let solo = shared.bls_store.is_sole_member(shared.attestor_id.account_id());
                try_publish(&mut swarm, &topic, &vote, solo);
                enqueue_unfinalized(&mut outbox, vote);
            }

            // Periodic re-gossip of every unfinalized local vote. Unconditional attempt — a
            // publish failing is the authoritative no-peers signal; the sweep stops at the first
            // failure, so a peerless tick costs one publish call per 30s. Steady state keeps this
            // cheap: only the handful of in-flight heights are queued, and peers' pools dedup
            // repeats by (height, attestor).
            _ = retry_tick.tick(), if !outbox.is_empty() => {
                let solo = shared.bls_store.is_sole_member(shared.attestor_id.account_id());
                republish_outbox(&mut outbox, |vote| try_publish(&mut swarm, &topic, vote, solo));
            }

            // Local production cached new AttestationData → drain every buffered height up to
            // the latest notification that now has local data. `watch` coalesces updates, so a
            // catch-up burst may wake us at height N after production also emitted N-1, N-2, ...
            // Draining only N would silently discard those now-verifiable votes.
            res = local_produced_rx.changed() => {
                if res.is_err() { return Ok(()); }
                let Some(h) = *local_produced_rx.borrow() else { continue; };
                let ready = drain_pending_votes(&mut pending_votes, h, |height| {
                    shared.proof_cache.local_data(height).is_some()
                });
                for vote in ready {
                    retry_pending_vote(&shared, vote).await;
                }
            }

            // An attestation finalized on chain → drop every buffered vote at or below it. Bounds
            // the buffer even when our local production schedule never reaches the heights a peer
            // buffered (e.g. it stalled, or the votes were just shy of producible). Unpublished
            // votes at or below the finalized height no longer need propagation either.
            res = latest_finalized_rx.changed() => {
                if res.is_err() { return Ok(()); }
                let finalized = latest_finalized_rx.borrow().map(|info| info.height);
                if let Some(fin) = finalized {
                    pending_votes.retain(|&height, _| height > fin);
                    outbox.retain(|vote| vote.height > fin);
                }
            }

            // Production observed a chill/kick on chain and refreshed the active set — evict the
            // deactivated attestor's peer (if we know it) and keep it out until it reactivates.
            Some(event) = peer_deactivated_rx.recv() => {
                handle_peer_deactivated(
                    &mut swarm,
                    &mut peers_by_attestor,
                    &peer_registry,
                    &mut minimum_registry_number,
                    &event,
                    |id| shared.bls_store.pubkey(id.account_id()).is_some(),
                );
            }

            _ = redial_tick.tick() => {
                redial_reserved_peers(&mut swarm, &boot_addrs, &redial_backoff, |peer| {
                    is_peer_denied(&shared, &peers_by_attestor, peer)
                });
            }

            // Incoming events from the swarm.
            event = swarm.select_next_some() => {
                let could_broadcast = can_broadcast;
                handle_swarm(
                    &shared,
                    &mut swarm,
                    &mut pending_votes,
                    MAX_PENDING_PER_HEIGHT,
                    &mut ping_failures,
                    &mut dial_failures,
                    &mut redial_backoff,
                    &mut unknown_votes,
                    &boot_peers,
                    &mut peers_by_attestor,
                    &peer_registry,
                    event,
                ).await;
                // Recompute the mesh hint after *every* event rather than inside selected event
                // handlers: the mesh can change with no dedicated event (heartbeat GRAFT/PRUNE),
                // so any event-driven update goes stale. This is a cheap in-memory lookup.
                can_broadcast = swarm
                    .behaviour()
                    .gossipsub
                    .mesh_peers(&topic.hash())
                    .next()
                    .is_some();
                // Mesh just (re)formed — flush queued votes immediately rather than waiting for
                // the next retry tick.
                if !could_broadcast && can_broadcast && !outbox.is_empty() {
                    let solo = shared.bls_store.is_sole_member(shared.attestor_id.account_id());
                    republish_outbox(&mut outbox, |vote| try_publish(&mut swarm, &topic, vote, solo));
                }
            }
        }
    }
}

/// Startup waiting and admission must apply the same policy to each finalized registry snapshot.
pub(crate) fn can_bootstrap_seed(
    local_peer: libp2p::PeerId,
    has_boot_peers: bool,
    reserved_peers: &[libp2p::PeerId],
    registry: &crate::peer_registry::Registry,
) -> bool {
    has_boot_peers
        || registry.has_bootstrap_peers(local_peer)
        || (!registry.registration_required
            && reserved_peers.iter().any(|peer| *peer != local_peer))
}

/// Configure admission independently of discovery: a seed needs trusted peer IDs, but does not
/// need their addresses or an outbound boot route. Configured IDs are authenticated by libp2p's
/// transport handshake; merely claiming an attestor identity in a vote cannot obtain a slot.
fn configure_bootstrap_admission(
    admission: &mut admission::Behaviour,
    boot_peers: &std::collections::HashSet<libp2p::PeerId>,
    reserved_peers: &[libp2p::PeerId],
    local_peer: libp2p::PeerId,
    enable_mdns: bool,
    has_public_addr: bool,
    registry: &crate::peer_registry::Registry,
) -> anyhow::Result<()> {
    let has_boot_peers = boot_peers.iter().any(|peer| *peer != local_peer);

    if has_public_addr && !can_bootstrap_seed(local_peer, has_boot_peers, reserved_peers, registry)
    {
        if registry.registration_required {
            anyhow::bail!(
                "a public seed without usable boot nodes must wait for finalized committee \
                 networking keys; peer registration is required, so --reserved-peers / \
                 ATTESTOR_RESERVED_PEERS / p2p.reserved_peers are ignored"
            );
        }
        anyhow::bail!(
            "a public seed without usable boot nodes requires trusted committee peer IDs in \
             --reserved-peers / ATTESTOR_RESERVED_PEERS / p2p.reserved_peers; otherwise \
             untrusted inbound connections can prevent committee peers from connecting \
             before their first verified vote (the local peer ID does not count)"
        );
    }

    // Reserved peer IDs are not discovery addresses. Without mDNS, a non-seed still needs an
    // outbound bootstrap route; public seeds can instead be dialed by their reserved peers.
    if !has_boot_peers && !enable_mdns && !has_public_addr {
        anyhow::bail!(
            "no usable boot nodes (list empty or every multiaddr missing its /p2p/<peer-id> \
             suffix or referring to this node), mdns is disabled, and no public_addr is set — \
             this node can neither discover a peer nor be discovered as a seed"
        );
    }

    for peer in boot_peers {
        if *peer != local_peer {
            admission.pin(*peer);
        }
    }
    let reserved_peers = if registry.registration_required {
        &[][..]
    } else {
        reserved_peers
    };
    admission.set_configured_peers(
        reserved_peers
            .iter()
            .copied()
            .filter(|peer| *peer != local_peer),
    );
    Ok(())
}

fn ensure_local_peer_key(
    registry: &crate::peer_registry::Registry,
    attestor: &AttestorId,
    local: libp2p::PeerId,
) -> anyhow::Result<()> {
    if registry.peer(attestor).is_some_and(|peer| peer != local) {
        anyhow::bail!("this instance's finalized networking key was rotated; restart with the matching p2p secret");
    }
    Ok(())
}

/// Advance freshness without rebuilding identical reservations. An eviction since the last
/// applied view requires reconciliation even if a removal and reactivation coalesced back to
/// the same membership: that newer state must clear the waiting member's deny binding.
fn update_peer_registry(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    bindings: &mut Vec<(AttestorId, libp2p::PeerId)>,
    current: &crate::peer_registry::Registry,
    next: &crate::peer_registry::Registry,
    fallback: &[libp2p::PeerId],
    minimum_registry_number: &mut u64,
) -> bool {
    if next.finalized_number < *minimum_registry_number {
        return false;
    }
    if !current.same_reservations(next) || *minimum_registry_number > current.finalized_number {
        apply_peer_registry(swarm, bindings, next, fallback, minimum_registry_number)
    } else {
        *minimum_registry_number = next.finalized_number;
        true
    }
}

/// Rebuild dynamic reservations from one finalized view. Gossip may fill missing legacy
/// bindings during rollout, but cannot overwrite a registered networking identity.
fn apply_peer_registry(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    bindings: &mut Vec<(AttestorId, libp2p::PeerId)>,
    registry: &crate::peer_registry::Registry,
    fallback: &[libp2p::PeerId],
    minimum_registry_number: &mut u64,
) -> bool {
    // A removal event may arrive before the independently refreshed registry. Never undo its
    // eviction with a snapshot from before that finalized block (or regress an accepted view).
    if registry.finalized_number < *minimum_registry_number {
        return false;
    }
    *minimum_registry_number = registry.finalized_number;
    let local = *swarm.local_peer_id();
    let previously_reserved = swarm.behaviour().admission.reserved_peers();
    // Waiting identities may connect before election. Do not feed them into the inactive-peer
    // deny gate until they join the voting committee or produce a verified, eligible vote.
    bindings.retain(|(id, peer)| {
        !registry.waiting_attestors.iter().any(|(waiting, key)| {
            waiting == id || key.is_some_and(|waiting_peer| waiting_peer == *peer)
        })
    });
    for (attestor, peer) in &registry.attestors {
        if let Some(peer) = peer {
            note_attestor_peer(bindings, attestor.clone(), *peer);
        }
    }
    // A deactivation revokes the manual fallback for its peer. This snapshot is at or after
    // every accepted deactivation, so a fallback peer tied only to attestors outside it must
    // stay revoked rather than regain a reservation on every refresh.
    let fallback: Vec<libp2p::PeerId> = fallback
        .iter()
        .copied()
        .filter(|peer| {
            !registry.registration_required
                && *peer != local
                && !deny_decision(
                    bindings
                        .iter()
                        .filter(|(_, bound)| bound == peer)
                        .map(|(id, _)| id),
                    |id| registry.is_member(id),
                )
        })
        .collect();
    let admission = &mut swarm.behaviour_mut().admission;
    admission.set_committee_peers(
        registry.registered_peers().filter(|peer| *peer != local),
        registry.registration_required,
    );
    admission.set_configured_peers(fallback);
    admission.set_learned_peers(
        bindings
            .iter()
            .filter(|(id, _)| registry.is_legacy_member(id))
            .map(|(_, peer)| *peer),
    );
    for peer in previously_reserved {
        if !swarm.behaviour().admission.is_reserved(&peer) {
            swarm.behaviour_mut().kad.remove_peer(&peer);
            let _ = swarm.disconnect_peer_id(peer);
        }
    }
    // Retain a bounded history for the existing chilled-peer deny gate, plus every current
    // committee binding. Otherwise repeated elections would grow this vector forever.
    let mut retired = 0;
    let mut kept = Vec::with_capacity(bindings.len());
    for binding in bindings.drain(..).rev() {
        let active = registry.attestors.iter().any(|(id, _)| *id == binding.0);
        if active || retired < common::constants::MAX_ATTESTORS {
            retired += usize::from(!active);
            kept.push(binding);
        }
    }
    kept.reverse();
    *bindings = kept;
    true
}

/// Pending buffer for votes that arrived before local production reached their height:
/// `height -> (attestor -> vote)`. See the construction site in [`run`] for the admission rules.
type PendingVotes = std::collections::HashMap<
    attestor_primitives::Height,
    std::collections::HashMap<AttestorId, Vote>,
>;

/// Remove buffered heights at or below `produced_through`. Votes whose local data exists are
/// returned for verification; the rest are stale/off-schedule and are dropped. Taking all ready
/// heights, rather than only `produced_through`, makes the pending buffer robust to `watch`
/// coalescing during catch-up bursts.
fn drain_pending_votes(
    pending_votes: &mut PendingVotes,
    produced_through: attestor_primitives::Height,
    mut has_local_data: impl FnMut(attestor_primitives::Height) -> bool,
) -> Vec<Vote> {
    let heights = pending_votes
        .keys()
        .copied()
        .filter(|height| *height <= produced_through)
        .collect::<Vec<_>>();
    let mut ready = Vec::new();

    for height in heights {
        let Some(queued) = pending_votes.remove(&height) else {
            continue;
        };
        if has_local_data(height) {
            ready.extend(queued.into_values());
        }
    }

    ready
}

#[allow(clippy::too_many_arguments)]
async fn handle_swarm(
    shared: &Arc<Shared>,
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    pending_votes: &mut PendingVotes,
    max_pending_per_height: usize,
    ping_failures: &mut std::collections::HashMap<libp2p::swarm::ConnectionId, u32>,
    dial_failures: &mut std::collections::HashMap<libp2p::PeerId, u32>,
    redial_backoff: &mut RedialBackoff,
    unknown_votes: &mut UnknownVoteBudget,
    boot_peers: &std::collections::HashSet<libp2p::PeerId>,
    peers_by_attestor: &mut Vec<(AttestorId, libp2p::PeerId)>,
    peer_registry: &crate::peer_registry::Registry,
    event: libp2p::swarm::SwarmEvent<behavior::P2PBehaviorEvent>,
) {
    use behavior::P2PBehaviorEvent;
    use libp2p::swarm::SwarmEvent;

    match event {
        SwarmEvent::Behaviour(P2PBehaviorEvent::Identify(libp2p::identify::Event::Received {
            peer_id,
            info: libp2p::identify::Info { listen_addrs, .. },
            connection_id,
        })) => {
            tracing::debug!(%peer_id, %connection_id, "🛰️ discovered peer");
            // Deny-list gate: don't re-populate the routing table for a peer belonging to a
            // deactivated attestor. Without this, discovery would silently undo the eviction the
            // moment a still-running chilled node re-announces itself.
            if is_peer_denied(shared, peers_by_attestor, &peer_id) {
                tracing::info!(%peer_id, "🚫 ignoring discovery for denied (chilled/kicked) peer");
                evict_peer(swarm, peer_id);
                return;
            }
            let (known, dropped) =
                add_identify_addrs(&mut swarm.behaviour_mut().kad, &peer_id, listen_addrs);
            if dropped > 0 {
                tracing::debug!(%peer_id, known, dropped, "skipping identify addresses");
            }
        }
        SwarmEvent::Behaviour(P2PBehaviorEvent::Mdns(libp2p::mdns::Event::Discovered(peers))) => {
            for (peer_id, address) in peers {
                if is_peer_denied(shared, peers_by_attestor, &peer_id) {
                    tracing::info!(%peer_id, "🚫 ignoring mdns discovery for denied peer");
                    evict_peer(swarm, peer_id);
                    continue;
                }
                tracing::info!(%peer_id, %address, "🛰️ local mdns peer");
                swarm.behaviour_mut().kad.add_address(&peer_id, address);
            }
        }
        SwarmEvent::Behaviour(P2PBehaviorEvent::Kad(libp2p::kad::Event::RoutingUpdated {
            peer,
            is_new_peer,
            addresses,
            old_peer,
            ..
        })) => {
            if is_new_peer {
                tracing::info!(peer_id = %peer, addrs = addresses.len(), "📋 new routing peer");
                shared.metrics.note_routing_peer_added();
            }
            if let Some(evicted) = old_peer {
                tracing::info!(peer_id = %evicted, "📋 evicted routing peer");
                shared.metrics.note_routing_peer_evicted();
            }
        }
        SwarmEvent::Behaviour(P2PBehaviorEvent::Ping(libp2p::ping::Event {
            peer,
            connection,
            result,
        })) => match result {
            Ok(rtt) => {
                ping_failures.remove(&connection);
                tracing::debug!(peer_id = %peer, %connection, rtt_ms = rtt.as_millis(), "🔔 pong")
            }
            Err(err) => {
                let failures = *ping_failures
                    .entry(connection)
                    .and_modify(|count| *count += 1)
                    .or_insert(1);
                tracing::error!(peer_id = %peer, %connection, failures, %err, "🔕 ping failed");
                if failures >= MAX_PING_FAILURES {
                    tracing::warn!(
                        peer_id = %peer,
                        %connection,
                        failures,
                        "✂️  closing connection after repeated ping failures",
                    );
                    ping_failures.remove(&connection);
                    swarm.close_connection(connection);
                }
            }
        },
        SwarmEvent::Behaviour(P2PBehaviorEvent::Gossipsub(libp2p::gossipsub::Event::Message {
            propagation_source,
            message_id,
            message,
        })) => {
            shared.metrics.increase_gossipsub_message_count();

            let (acceptance, learned, unknown_attestor) = handle_vote_msg(
                shared,
                pending_votes,
                max_pending_per_height,
                peers_by_attestor,
                message.source,
                &message.data,
            )
            .await;

            // During backfill, legacy bindings use the original signed publisher rather than
            // the relaying neighbour. Registered controllers always use the finalized mapping.
            // Never from our own attestor id: our own binding comes only from the registry, so a
            // peer re-publishing our votes cannot be bound to us.
            let learned = learned.filter(|attestor| *attestor != shared.attestor_id);
            if let (Some(attestor), Some(source)) = (learned, message.source) {
                // A valid BLS vote can be republished by another transport identity. Once
                // registered, only the finalized on-chain mapping grants reserved capacity.
                if let Some(old) = note_verified_vote_peer(
                    &mut swarm.behaviour_mut().admission,
                    peers_by_attestor,
                    peer_registry,
                    attestor,
                    source,
                ) {
                    evict_replaced_peer(swarm, peers_by_attestor, peer_registry, old);
                }
            }

            let decision = match acceptance {
                Acceptance::Accept => libp2p::gossipsub::MessageAcceptance::Accept,
                Acceptance::Ignore => libp2p::gossipsub::MessageAcceptance::Ignore,
                Acceptance::Reject => {
                    shared.metrics.increase_invalid_gossipsub_count();
                    libp2p::gossipsub::MessageAcceptance::Reject
                }
            };
            if let Err(err) = swarm
                .behaviour_mut()
                .gossipsub
                .report_message_validation_result(&message_id, &propagation_source, decision)
            {
                tracing::warn!(%message_id, %err, "gossipsub validation-result report failed");
            }

            if unknown_attestor
                && charge_unknown_vote(
                    swarm,
                    unknown_votes,
                    propagation_source,
                    std::time::Instant::now(),
                )
            {
                shared.metrics.increase_unknown_attestor_vote_flood_count();
            }
        }
        // Subscription and gossipsub-support events. These carry no vote, but the absence of
        // them is the signature of a stalled set. Topics are per-chain, so a peer from a
        // *different* attestor set never subscribes to your topic and that is normal: only a
        // missing `Subscribed` from a peer of your own set is a signal. Such a peer has
        // negotiated a TCP/QUIC connection without a working gossipsub substream, so it never
        // enters the topic's `topic_peers` and never receives or forwards a vote. Publishing can
        // still return `Ok` while other topic peers exist, so this is invisible from the message
        // counters alone; if the stalled peer is the only one on the topic, `publish` returns
        // `InsufficientPeers` instead.
        SwarmEvent::Behaviour(P2PBehaviorEvent::Gossipsub(
            libp2p::gossipsub::Event::Subscribed { peer_id, topic },
        )) => {
            tracing::info!(%peer_id, %topic, "📬 gossipsub subscribed");
        }
        SwarmEvent::Behaviour(P2PBehaviorEvent::Gossipsub(
            libp2p::gossipsub::Event::Unsubscribed { peer_id, topic },
        )) => {
            tracing::info!(%peer_id, %topic, "📭 gossipsub unsubscribed");
        }
        // Fires when the connection is up but the peer never negotiated the gossipsub protocol
        // on it, which is the dead-substream case above: connection-up counts, subscription
        // exchange never happens, no vote is ever delivered in either direction. Unlike a missing
        // `Subscribed`, this one is unambiguous, since it says nothing about which topic is
        // involved.
        SwarmEvent::Behaviour(P2PBehaviorEvent::Gossipsub(
            libp2p::gossipsub::Event::GossipsubNotSupported { peer_id },
        )) => {
            shared.metrics.increase_gossipsub_unsupported_peer_count();
            tracing::warn!(%peer_id, "🚫 peer does not support gossipsub");
        }
        SwarmEvent::ConnectionClosed {
            connection_id,
            num_established,
            ..
        } => {
            // Only decrement the per-peer gauge when this was the *last* connection to the
            // remote peer (`num_established` is the post-close count). The swarm allows multiple
            // simultaneous transports (TCP + QUIC) and up to a per-peer connection limit, so
            // a single peer can produce several ConnectionEstablished / ConnectionClosed pairs.
            // Counting all of them would inflate the gauge and let it diverge from “distinct
            // peers I'm actually talking to right now”.
            if num_established == 0 {
                shared.metrics.note_peer_disconnected();
                shared.health.note_peer_disconnected();
            }
            ping_failures.remove(&connection_id);
            // The mesh hint (`can_broadcast`) is recomputed in the run loop after every event —
            // no per-event update needed here.
        }
        SwarmEvent::NewListenAddr {
            listener_id,
            address,
        } => {
            if let Ok(address) = address.with_p2p(*swarm.local_peer_id()) {
                tracing::info!(%listener_id, %address, "🔍 new listen addr");
            }
        }
        SwarmEvent::ConnectionEstablished {
            peer_id,
            connection_id,
            num_established,
            ..
        } => {
            tracing::info!(%peer_id, %connection_id, "🔗 connection up");
            // Track *distinct* connected peers — only bump the gauge when this is the first
            // established connection to the remote peer (`num_established == 1` includes this
            // one). The swarm enables both TCP and QUIC and allows multiple simultaneous
            // connections per peer, so a single peer can fire ConnectionEstablished several
            // times; counting each one would have the gauge measure connections, not peers.
            // Separate from the Kademlia routing-table gauge (`note_routing_peer_added`),
            // which can hold a peer with no live connection.
            if num_established.get() == 1 {
                shared.metrics.note_peer_connected();
                shared.health.note_peer_connected();
            }
            // Any established connection (either direction) proves the peer reachable — restart
            // its dial-failure count from a clean slate.
            dial_failures.remove(&peer_id);
            redial_backoff.connected(&peer_id);
            // Deny-list gate for *incoming* connections: a chilled node that keeps running will
            // dial us. We disconnect *after* the gauge bump above so the paired
            // `ConnectionClosed` decrement keeps the connected-peer count balanced (it's an
            // unsigned gauge — an unbalanced `dec()` would underflow). Its gossip is already
            // rejected via the BLS allow-set; this stops it from holding a connection slot.
            if is_peer_denied(shared, peers_by_attestor, &peer_id) {
                tracing::info!(%peer_id, %connection_id, "🚫 dropping connection from denied peer");
                evict_peer(swarm, peer_id);
            }
        }
        SwarmEvent::OutgoingConnectionError {
            peer_id,
            connection_id,
            error,
        } => {
            // A reserved peer that keeps failing is redialed on a backoff; only the first failure
            // in a row is a warning.
            let repeat = peer_id
                .filter(|p| swarm.behaviour().admission.reserved_peers().contains(p))
                .is_some_and(|p| !redial_backoff.failed(p, std::time::Instant::now()));
            if repeat {
                tracing::debug!(?peer_id, %connection_id, %error, "⛔ outgoing connection error (repeated)");
            } else {
                tracing::warn!(?peer_id, %connection_id, %error, "⛔ outgoing connection error");
            }
            shared.metrics.increase_connection_failure_count();
            match error {
                // The address answered with another identity, most often our own through an
                // advertised loopback address. That address is wrong for this peer; its other
                // addresses may be fine, so only this one is dropped.
                libp2p::swarm::DialError::WrongPeerId { obtained, endpoint } => {
                    if let Some(p) = peer_id {
                        let address = endpoint.get_remote_address();
                        tracing::debug!(peer_id = %p, %obtained, %address, "dropping an address that reached another peer");
                        remove_routing_address(&mut swarm.behaviour_mut().kad, &p, address);
                    }
                }
                // Refused by one of our own behaviours (e.g. admission) — drop the peer (v1 logic).
                libp2p::swarm::DialError::Denied { .. } => {
                    if let Some(p) = peer_id {
                        swarm.behaviour_mut().kad.remove_peer(&p);
                        dial_failures.remove(&p);
                    }
                }
                // Transport-level failure (timeout, refused, handshake error) — genuine evidence
                // of unreachability. Count it, and once a peer racks up MAX_DIAL_FAILURES in a
                // row without a single established connection, drop it from the routing table so
                // we stop redialing a node that shut down while still registered on-chain.
                // Deliberately NOT counted: `DialPeerConditionFalse` (dial suppressed, nothing
                // attempted), `NoAddresses` (nothing to evict), `Aborted`/`LocalPeerId` (not
                // reachability evidence).
                libp2p::swarm::DialError::Transport(_) => {
                    if let Some(p) = peer_id {
                        if note_dial_failure(dial_failures, boot_peers, p) {
                            tracing::info!(
                                peer_id = %p,
                                failures = MAX_DIAL_FAILURES,
                                "🧹 evicting unreachable peer after repeated dial failures"
                            );
                            swarm.behaviour_mut().kad.remove_peer(&p);
                        }
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

// ------------------------------------* publish + retry *-------------------------------------- //

/// Publish one vote to the gossip topic. Returns `true` when the vote needs no further retry:
/// either it was published, or gossipsub reports it a duplicate (already in the message cache
/// from a previous successful publish). Any other failure returns `false` so the caller can
/// queue the vote for retry.
///
/// `solo` is `true` when this attestor is the only elected member of its set. It then reaches
/// quorum on its own vote and has no peer to gossip to, so `InsufficientPeers` is the expected
/// answer and is logged at debug instead of warn. Retry behaviour does not change.
fn try_publish(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    topic: &libp2p::gossipsub::IdentTopic,
    vote: &Vote,
    solo: bool,
) -> bool {
    match swarm
        .behaviour_mut()
        .gossipsub
        .publish(topic.hash(), vote.encode())
    {
        Ok(_) => {
            tracing::info!(
                digest = ?vote.digest,
                height = vote.height,
                attestor = %vote.attestor,
                "✉️ gossiped vote",
            );
            true
        }
        Err(libp2p::gossipsub::PublishError::Duplicate) => true,
        Err(err) if publish_failure_is_expected(&err, solo) => {
            tracing::debug!(
                digest = ?vote.digest,
                height = vote.height,
                %err,
                "✉️ no gossip peers: this attestor is the only elected member, so there is nobody \
                 to broadcast to",
            );
            false
        }
        Err(err) => {
            tracing::warn!(
                digest = ?vote.digest,
                height = vote.height,
                %err,
                "✉️ gossip publish failed — vote stays in the outbox for re-gossip",
            );
            false
        }
    }
}

/// A solo attestor's publish fails with `InsufficientPeers` on every vote and every retry tick.
/// That is expected, not a broken mesh; any other error, or the same error in a real set, is not.
fn publish_failure_is_expected(err: &libp2p::gossipsub::PublishError, solo: bool) -> bool {
    solo && matches!(err, libp2p::gossipsub::PublishError::InsufficientPeers)
}

/// Append a vote to the bounded outbox, dropping the oldest entry on overflow (lowest height —
/// the one most likely to finalize without our broadcast).
fn enqueue_unfinalized(outbox: &mut std::collections::VecDeque<Vote>, vote: Vote) {
    if outbox.len() >= MAX_OUTBOX {
        if let Some(dropped) = outbox.pop_front() {
            tracing::warn!(
                digest = ?dropped.digest,
                height = dropped.height,
                cap = MAX_OUTBOX,
                "🗑️ outbox full — dropping oldest unfinalized vote"
            );
        }
    }
    outbox.push_back(vote);
}

/// Re-gossip queued votes in order (oldest first), stopping at the first failure — which usually
/// means the mesh went away again; the rest wait for the next trigger. Votes are NOT removed on
/// publish success: gossipsub Ok is hand-off, not delivery, and the entry only leaves the outbox
/// when its height finalizes on-chain (the `latest_finalized_rx` prune). Takes the publisher as a
/// closure so the resend policy is testable without a swarm.
fn republish_outbox(
    outbox: &mut std::collections::VecDeque<Vote>,
    mut publish: impl FnMut(&Vote) -> bool,
) -> usize {
    let mut published = 0;
    for vote in outbox.iter() {
        if publish(vote) {
            published += 1;
        } else {
            break;
        }
    }
    if published > 0 {
        tracing::debug!(
            published,
            queued = outbox.len(),
            "📤 re-gossiped unfinalized vote backlog"
        );
    }
    published
}

// -------------------------------------* peer deny-list *-------------------------------------- //

/// Opportunistic vote-authorship bindings exist only for unregistered members during rollout.
/// A copied valid vote cannot override or reserve a finalized registered transport identity.
/// Returns the peer that lost its learned reservation because the attestor moved off it.
fn note_verified_vote_peer(
    admission: &mut admission::Behaviour,
    bindings: &mut Vec<(AttestorId, libp2p::PeerId)>,
    registry: &crate::peer_registry::Registry,
    attestor: AttestorId,
    source: libp2p::PeerId,
) -> Option<libp2p::PeerId> {
    if let Some(peer) = registry.peer(&attestor) {
        // A waiting member can be elected before the next registry refresh. A verified vote
        // then installs its canonical binding, so a later deactivation is still evicted. A
        // learned peer it held before registering is released like a legacy move.
        let released = note_attestor_peer(bindings, attestor, peer)
            .and_then(|old| release_learned_peer(admission, bindings, registry, old));
        admission.reserve(peer);
        return released;
    }
    if !registry.is_legacy_member(&attestor) {
        return None;
    }
    let released = note_attestor_peer(bindings, attestor, source)
        .and_then(|old| release_learned_peer(admission, bindings, registry, old));
    admission.reserve(source);
    released
}

/// Drop the learned reservation of `old` once no legacy member still maps to it, returning it
/// for [`evict_replaced_peer`]. Committee and configured reservations are separate sources that
/// [`admission::Behaviour::unreserve`] leaves intact.
fn release_learned_peer(
    admission: &mut admission::Behaviour,
    bindings: &[(AttestorId, libp2p::PeerId)],
    registry: &crate::peer_registry::Registry,
    old: libp2p::PeerId,
) -> Option<libp2p::PeerId> {
    if bindings
        .iter()
        .any(|(id, peer)| *peer == old && registry.is_legacy_member(id))
    {
        return None;
    }
    admission.unreserve(&old);
    Some(old)
}

/// After a vote moved an attestor off `old`: drop `old` from the routing table and close its
/// connection if it holds no other reservation and only maps to attestors that are no longer
/// members. A peer with no mapping is left alone, as the deny gate never targets those.
fn evict_replaced_peer(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    bindings: &[(AttestorId, libp2p::PeerId)],
    registry: &crate::peer_registry::Registry,
    old: libp2p::PeerId,
) {
    if swarm.behaviour().admission.is_reserved(&old) {
        return;
    }
    let mapped = bindings
        .iter()
        .filter(|(_, peer)| *peer == old)
        .map(|(id, _)| id);
    if deny_decision(mapped, |id| registry.is_member(id)) {
        evict_peer(swarm, old);
    }
}

/// Record one peer per attestor, returning its previous peer ID after a rotation.
fn note_attestor_peer(
    peers_by_attestor: &mut Vec<(AttestorId, libp2p::PeerId)>,
    attestor: AttestorId,
    peer_id: libp2p::PeerId,
) -> Option<libp2p::PeerId> {
    // `position` (shared borrow) then index (mutable borrow) keeps the two borrows disjoint, so
    // the `push` in the not-found case is accepted without relying on Polonius.
    if let Some(pos) = peers_by_attestor.iter().position(|(a, _)| *a == attestor) {
        let existing = &mut peers_by_attestor[pos].1;
        if *existing != peer_id {
            tracing::info!(%attestor, old = %existing, new = %peer_id, "🔁 attestor peer id changed");
            return Some(std::mem::replace(existing, peer_id));
        }
    } else {
        tracing::debug!(%attestor, %peer_id, "🪪 learned attestor peer id");
        peers_by_attestor.push((attestor, peer_id));
    }
    None
}

/// Pure deny decision, split out so it can be unit tested without a live swarm or chain.
///
/// A peer is denied iff we have mapped it to at least one attestor **and none** of those attestors
/// is currently active. A peer we've never associated with an attestor is never denied — we only
/// gate peers we can positively tie to a removed attestor, never arbitrary addresses. Keying on
/// attestor identity (not network address) is deliberate: the same address can host an unrelated,
/// legitimate peer, and a node that re-registers under a new active attestor id sharing one peer id
/// stays allowed because that active mapping short-circuits the decision.
fn deny_decision<'a>(
    mapped_attestors: impl Iterator<Item = &'a AttestorId>,
    is_active: impl Fn(&AttestorId) -> bool,
) -> bool {
    let mut mapped = false;
    for attestor in mapped_attestors {
        mapped = true;
        if is_active(attestor) {
            return false;
        }
    }
    mapped
}

/// The addresses a live routing-table entry holds for `peer`; `None` when `peer` has no live
/// entry (absent, or waiting in a full bucket's pending slot, whose addresses are not readable).
fn routing_addrs(
    kad: &mut libp2p::kad::Behaviour<libp2p::kad::store::MemoryStore>,
    peer: &libp2p::PeerId,
) -> Option<Vec<libp2p::Multiaddr>> {
    kad.kbucket(*peer).and_then(|bucket| {
        bucket
            .iter()
            .find(|entry| entry.node.key.preimage() == peer)
            .map(|entry| entry.node.value.iter().cloned().collect())
    })
}

/// Adds the addresses `peer` announced over identify to the routing table, filtered and capped by
/// [`identify_addrs::select`]. Returns how many addresses were already known and how many were
/// dropped.
///
/// A peer without a live entry may still sit in a full bucket's pending slot, which keeps
/// appending addresses. Its pending entry is dropped first, so it is rebuilt from this
/// announcement alone and stays within the cap.
fn add_identify_addrs(
    kad: &mut libp2p::kad::Behaviour<libp2p::kad::store::MemoryStore>,
    peer: &libp2p::PeerId,
    listen_addrs: Vec<libp2p::Multiaddr>,
) -> (usize, usize) {
    let known = routing_addrs(kad, peer).unwrap_or_else(|| {
        kad.remove_peer(peer);
        Vec::new()
    });
    let (addrs, dropped) = identify_addrs::select(peer, listen_addrs, &known);
    for a in addrs {
        kad.add_address(peer, a);
    }
    (known.len(), dropped)
}

/// [`deny_decision`] wired to live state: "is this attestor active" is answered by `bls_store`,
/// which the production task refreshes on every chill/kick/election, so this needs no separate
/// deny-list state to keep in sync — it always reflects current on-chain status.
fn is_peer_denied(
    shared: &Arc<Shared>,
    peers_by_attestor: &[(AttestorId, libp2p::PeerId)],
    peer_id: &libp2p::PeerId,
) -> bool {
    deny_decision(
        peers_by_attestor
            .iter()
            .filter(|(_, p)| p == peer_id)
            .map(|(a, _)| a),
        |a| shared.bls_store.pubkey(a.account_id()).is_some(),
    )
}

/// Charges a vote for an unknown attestor to the neighbour that relayed it, and evicts that
/// neighbour once its [`UnknownVoteBudget`] is spent. Reserved peers (boot, configured and
/// committee peers) are never charged: their relays are the votes we need when our key store
/// catches up after an election. Returns whether the neighbour was evicted. Messages already
/// queued on the closing connection are dropped without another eviction; a neighbour that
/// reconnects keeps its spent budget, so its next unknown-attestor vote evicts it again.
fn charge_unknown_vote(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    budget: &mut UnknownVoteBudget,
    peer: libp2p::PeerId,
    now: std::time::Instant,
) -> bool {
    if swarm.behaviour().admission.is_reserved(&peer)
        || budget.spend(peer, now)
        || !budget.mark_evicted(&peer, now)
    {
        return false;
    }
    tracing::warn!(
        peer_id = %peer,
        "🌊 peer keeps relaying votes for unknown attestors — disconnecting"
    );
    evict_peer(swarm, peer);
    true
}

/// Remove a peer from the Kademlia routing table and force-close any live connection to it.
/// Only the vote-learned reservation is released: the deny gate reads `bls_store`, which can
/// trail the finalized registry, so finalized committee capacity is revoked solely by
/// [`handle_peer_deactivated`] and registry refreshes. Takes the [`PeerId`] by value because
/// `disconnect_peer_id` consumes it and `PeerId` is not `Copy`.
///
/// [`PeerId`]: libp2p::PeerId
fn evict_peer(swarm: &mut libp2p::Swarm<behavior::P2PBehavior>, peer_id: libp2p::PeerId) {
    swarm.behaviour_mut().admission.unreserve(&peer_id);
    swarm.behaviour_mut().kad.remove_peer(&peer_id);
    if swarm.disconnect_peer_id(peer_id).is_ok() {
        tracing::info!(%peer_id, "✂️  closed connection to denied peer");
    }
}

/// Dial every reserved peer that is not connected, not denied (a chilled or kicked attestor
/// stays out even when it is a configured boot peer) and not waiting out a [`RedialBackoff`]. A boot peer whose routing entry has lost
/// every address gets all its configured addresses back first; one that still has an address is left
/// alone, so an address removed because it answered as another peer is not put back. Peers with
/// no known address fail with `NoAddresses`; unreachable ones are counted by
/// `note_dial_failure`.
fn redial_reserved_peers(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    boot_addrs: &[(libp2p::PeerId, libp2p::Multiaddr)],
    backoff: &RedialBackoff,
    is_denied: impl Fn(&libp2p::PeerId) -> bool,
) {
    use libp2p::swarm::dial_opts::{DialOpts, PeerCondition};
    let now = std::time::Instant::now();
    // Decide per peer before adding anything, so every configured address of a peer that lost
    // them all comes back, not only the first.
    let mut restore = std::collections::HashSet::new();
    for (peer, _) in boot_addrs {
        if !is_denied(peer) && !has_routing_entry(&mut swarm.behaviour_mut().kad, peer) {
            restore.insert(*peer);
        }
    }
    for (peer, address) in boot_addrs {
        if restore.contains(peer) {
            swarm.behaviour_mut().kad.add_address(peer, address.clone());
        }
    }
    let local = *swarm.local_peer_id();
    let peers = swarm.behaviour().admission.reserved_peers();
    for peer in peers {
        if peer == local
            || swarm.is_connected(&peer)
            || is_denied(&peer)
            || !backoff.ready(&peer, now)
        {
            continue;
        }
        let opts = DialOpts::peer_id(peer)
            .condition(PeerCondition::DisconnectedAndNotDialing)
            .build();
        if let Err(err) = swarm.dial(opts) {
            tracing::trace!(%peer, %err, "redial skipped");
        }
    }
}

/// Whether `peer` has an entry, with at least one address, in the routing table.
fn has_routing_entry(
    kad: &mut libp2p::kad::Behaviour<libp2p::kad::store::MemoryStore>,
    peer: &libp2p::PeerId,
) -> bool {
    kad.kbucket(*peer)
        .is_some_and(|bucket| bucket.iter().any(|entry| entry.node.key.preimage() == peer))
}

/// Remove `address` from `peer`'s routing entry. Kademlia matches it with or without the
/// `/p2p/<peer>` suffix and drops the peer only when this was its last address.
fn remove_routing_address(
    kad: &mut libp2p::kad::Behaviour<libp2p::kad::store::MemoryStore>,
    peer: &libp2p::PeerId,
    address: &libp2p::Multiaddr,
) {
    let _ = kad.remove_address(peer, address);
}

/// Records one transport-level dial failure for `peer_id` and reports whether the peer just
/// crossed [`MAX_DIAL_FAILURES`] and should be evicted from the routing table. On eviction the
/// counter is cleared so a later rediscovery of the same peer starts a fresh count instead of
/// being evicted on its first failure. Boot nodes never evict — they are the rendezvous points
/// the mesh reforms through, so their counter isn't even tracked. Split out from the swarm arm
/// so the counting/threshold logic is unit-testable without a live swarm.
fn note_dial_failure(
    dial_failures: &mut std::collections::HashMap<libp2p::PeerId, u32>,
    boot_peers: &std::collections::HashSet<libp2p::PeerId>,
    peer_id: libp2p::PeerId,
) -> bool {
    if boot_peers.contains(&peer_id) {
        return false;
    }
    let count = dial_failures.entry(peer_id).or_insert(0);
    *count += 1;
    if *count >= MAX_DIAL_FAILURES {
        dial_failures.remove(&peer_id);
        return true;
    }
    false
}

/// Handle a production nudge that an attestor was chilled/kicked: evict every peer we've mapped to
/// it that is now denied. We keep the `(attestor, peer)` binding afterwards so the discovery /
/// connection gates keep rejecting the peer while it stays chilled; once it reactivates,
/// `bls_store` reports it active again, [`is_peer_denied`] returns false, and ordinary discovery
/// lets it back in — no explicit "re-add" path needed. A peer id shared with a still-active
/// attestor is left untouched.
fn handle_peer_deactivated(
    swarm: &mut libp2p::Swarm<behavior::P2PBehavior>,
    peers_by_attestor: &mut Vec<(AttestorId, libp2p::PeerId)>,
    registry: &crate::peer_registry::Registry,
    minimum_registry_number: &mut u64,
    event: &crate::shared::PeerDeactivated,
    is_active: impl Fn(&AttestorId) -> bool,
) {
    // A registry at/after this event already contains its post-block state. Replaying an old
    // removal must not revoke a subsequent reactivation (including one in the same block), but
    // a peer that redialed before `bls_store` caught up is still evicted when neither view
    // keeps it.
    let covered = event.finalized_number <= registry.finalized_number;
    let attestor = &event.attestor;
    if !covered {
        *minimum_registry_number = (*minimum_registry_number).max(event.finalized_number);
        // Waiting members have a reservation before any vote, but deliberately do not enter
        // the inactive-voter deny map. An explicit deactivation now supplies that binding.
        if let Some(peer) = registry.peer(attestor) {
            note_attestor_peer(peers_by_attestor, attestor.clone(), peer);
        }
    }
    let peers: Vec<libp2p::PeerId> = peers_by_attestor
        .iter()
        .filter(|(a, _)| a == attestor)
        .map(|(_, p)| *p)
        .collect();

    if peers.is_empty() {
        tracing::debug!(%attestor, "🚫 deactivated attestor has no known peer — nothing to evict");
        return;
    }

    for peer_id in peers {
        if !deny_decision(
            peers_by_attestor
                .iter()
                .filter(|(_, peer)| *peer == peer_id)
                .map(|(id, _)| id),
            &is_active,
        ) {
            tracing::debug!(%attestor, %peer_id, "↩️  peer still maps to an active attestor — keeping");
            continue;
        }
        if covered {
            if registry.registered_peers().any(|peer| peer == peer_id) {
                continue;
            }
        } else {
            swarm.behaviour_mut().admission.revoke(&peer_id);
        }
        tracing::info!(%attestor, %peer_id, "🚫 evicting peer for deactivated attestor");
        evict_peer(swarm, peer_id);
    }
}

enum Acceptance {
    Accept,
    Ignore,
    Reject,
}

async fn handle_vote_msg(
    shared: &Arc<Shared>,
    pending_votes: &mut PendingVotes,
    max_pending_per_height: usize,
    peers_by_attestor: &[(AttestorId, libp2p::PeerId)],
    source: Option<libp2p::PeerId>,
    bytes: &[u8],
) -> (Acceptance, Option<AttestorId>, bool) {
    let (vote, pubkey) = match screen_vote(bytes, shared.chain_key, |attestor| {
        shared.bls_store.pubkey(attestor.account_id())
    }) {
        Screened::Malformed => {
            tracing::warn!("⛔ failed to decode vote");
            return (Acceptance::Reject, None, false);
        }
        Screened::WrongChain(chain_key) => {
            tracing::warn!(?chain_key, "🌐 wrong chain key");
            return (Acceptance::Reject, None, false);
        }
        Screened::UnknownAttestor { attestor, height } => {
            // Ignore, NOT Reject: "unknown" means *our* bls_store has no pubkey for the claimed
            // attestor, which is just as often our own staleness (an election we haven't
            // processed, a missing on-chain BLS key registration) as a bogus identity. Rejecting
            // would P4-penalize whoever relayed it (see the pool-error arm below). Debug plus a
            // counter, not a WARN per vote: anyone on the topic can send these; the caller
            // charges them to the relaying peer's `UnknownVoteBudget`.
            shared.metrics.increase_unknown_attestor_vote_count();
            tracing::debug!(%attestor, height, "👤 unknown attestor — dropping");
            return (Acceptance::Ignore, None, true);
        }
        Screened::Known(vote, pubkey) => (*vote, pubkey),
    };

    let local = shared.proof_cache.local_data(vote.height);
    let result = verify_vote(&vote, shared.chain_key, local.as_ref(), Some(&pubkey));

    // Only trust (and later act on) the peer → attestor binding for the first copy of a vote that
    // BLS-verified as genuinely this attestor's and that the pool took in. A re-publish of a vote
    // the pool already holds never binds: anyone can copy a valid vote under their own identity.
    let mut learned = None;

    let acceptance = match result {
        VerifyResult::Accept => match shared.pool_send.send(vote.clone()) {
            Some(Ok(())) => {
                learned = Some(vote.attestor.clone());
                Acceptance::Accept
            }
            Some(Err(err)) => {
                err.log_error(vote.digest);
                use attestor_pool::Error as PoolError;
                match err {
                    // A copy of a vote we already hold. Relay it only when its author's own peer
                    // published it (production re-gossips unfinalized votes, and peers that missed
                    // the first copy need the relay); a copy under any other identity is Ignored,
                    // so re-publishing votes is neither amplified across the mesh nor penalized.
                    PoolError::Duplicate(..) => {
                        match duplicate_relay(
                            peers_by_attestor,
                            &shared.attestor_id,
                            &vote.attestor,
                            source,
                        ) {
                            DuplicateRelay::Relay => Acceptance::Accept,
                            // The pool took the first copy without a publisher to bind (it was
                            // buffered before local data existed), so this verified copy binds
                            // first-come, as a fresh vote would.
                            DuplicateRelay::RelayAndBind => {
                                learned = Some(vote.attestor.clone());
                                Acceptance::Accept
                            }
                            DuplicateRelay::Drop => {
                                shared.metrics.increase_republished_vote_count();
                                Acceptance::Ignore
                            }
                        }
                    }
                    // Out of catch-up window or below finalization — ignore (not malicious).
                    PoolError::InvalidHeight(..) => Acceptance::Ignore,
                    // Equivocation — ignore (don't help propagate).
                    PoolError::Equivocation(..) => {
                        shared.metrics.increase_equivocation_count();
                        Acceptance::Ignore
                    }
                    // Ignore, NOT Reject: both verdicts depend on *our local view* of chain
                    // state, not on anything provably wrong with the message — and the vote
                    // already BLS-verified, so the sender is a real attestor. `Unauthorized`
                    // can be our allow-set lagging an election; `KnownInvalid` a fork we
                    // tombstoned that peers legitimately voted on. Reject feeds gossipsub's
                    // P4 penalty (weight −10, squared, ~10 min decay): three of these inside
                    // the window graylists an honest committee peer — quorum-relevant at
                    // small committee sizes, and a negative retained score also blocks the
                    // peer's mesh re-entry after a reconnect. Reject is reserved for
                    // provable invalidity (decode failure, bad signature, wrong chain,
                    // spoofed identity claim).
                    PoolError::Unauthorized(..) | PoolError::KnownInvalid(..) => Acceptance::Ignore,
                }
            }
            None => Acceptance::Ignore,
        },
        VerifyResult::NoLocal => {
            // We haven't produced at this height yet. Before buffering, gate on cheap checks
            // so a peer can't grow this map without bound:
            //   * membership — we can't BLS-verify without local data, but the sender is in the
            //     active attestor set: `screen_vote` already dropped votes naming an attestor we
            //     hold no key for, so none of them is buffered.
            //   * producible height — the height must be one we could actually produce locally
            //     (on the attestation schedule and within the catch-up window). Off-schedule or
            //     far-future heights never gain local data, so buffering them is pure memory-
            //     attack surface; drop them (Ignore) instead.
            //   * sender identity — the vote's BLS signature can't be checked yet, so a peer
            //     could otherwise occupy pending slots by *claiming* an active attestor's
            //     identity. If we've already learned the attestor's libp2p peer id (from an
            //     earlier BLS-verified vote), require the gossipsub-authenticated original
            //     publisher (`message.source`, which survives relaying — NOT the relaying
            //     `propagation_source`) to match it; a mismatch is a spoofed claim and is
            //     rejected. Without a binding yet we can't authenticate, so we admit
            //     first-come per `(height, attestor)` — the per-attestor keying still bounds
            //     the damage to one contested slot per claimed identity.
            if !worth_buffering(shared, vote.height) {
                tracing::debug!(
                    digest = ?vote.digest,
                    height = vote.height,
                    "🚮 no-local vote outside producible window — dropping"
                );
                Acceptance::Ignore
            } else {
                admit_pending_vote(
                    pending_votes,
                    max_pending_per_height,
                    peers_by_attestor,
                    source,
                    vote,
                )
            }
        }
        VerifyResult::DivergentDigest => {
            tracing::warn!(digest = ?vote.digest, height = vote.height, "↯ divergent digest from peer");
            // We cannot verify this vote: its BLS signature is over the *signer's* local
            // AttestationData at this height, which differs from ours (that's what makes the
            // digest divergent), so we have no trustworthy bytes to check it against. `Ignore`
            // (not `Reject`) because a genuine source-chain fork is not provable misbehavior —
            // same stance as the `UnknownAttestor` arm below.
            //
            // NOTE: `Ignore` does NOT re-propagate the message (only `Accept` does, under
            // gossipsub's `validate_messages()` — this dead-ends the vote here). That is
            // deliberate: forwarding a payload we could not verify would relay unverified data
            // (spam amplification) and let a peer get a forged divergent vote propagated in an
            // honest attestor's name. It is also not admitted to the pool for the same reason —
            // an unverifiable vote must not seed equivocation state that could frame its
            // claimed signer. Legitimate fork votes still reach every node that shares the
            // divergent digest (and can therefore verify + `Accept`+forward them): in the
            // bootnode-meshed validator set the same-digest holders are mutually reachable
            // without transiting a divergent-digest node, so quorum still forms on each side.
            Acceptance::Ignore
        }
        VerifyResult::BadSignature => {
            tracing::warn!(digest = ?vote.digest, height = vote.height, "🔏 bad bls sig");
            Acceptance::Reject
        }
        // `screen_vote` already returned for both (it only hands over votes on our chain from an
        // attestor whose key we hold); kept with the same verdicts so the match stays total.
        VerifyResult::WrongChain => Acceptance::Reject,
        VerifyResult::UnknownAttestor => Acceptance::Ignore,
    };

    (acceptance, learned, false)
}

/// The fields a [`Vote`] encodes before its signature, in the same order, so a gossiped vote can
/// be checked against our chain and key store before the signature bytes are touched.
#[derive(parity_scale_codec::Decode)]
struct VoteHeader {
    chain_key: attestor_primitives::ChainKey,
    height: attestor_primitives::Height,
    #[allow(dead_code)]
    digest: attestor_primitives::Digest,
    attestor: AttestorId,
}

enum Screened {
    /// Not a canonically encoded vote.
    Malformed,
    /// A vote for another chain.
    WrongChain(attestor_primitives::ChainKey),
    /// A vote naming an attestor we hold no BLS key for; its signature was never decoded.
    UnknownAttestor {
        attestor: AttestorId,
        height: attestor_primitives::Height,
    },
    /// A fully decoded vote and the key of the attestor it names.
    Known(Box<Vote>, bls_signatures::PublicKey),
}

/// Decodes a gossiped vote in two steps. Decoding the BLS signature decompresses a G2 point,
/// which costs far more than the rest of the message, so the chain and the attestor's key are
/// checked on the header first and only votes we could verify pay for the signature.
/// `decode_all` then enforces canonical SCALE consumption: trailing bytes are malformed gossip.
fn screen_vote(
    bytes: &[u8],
    chain_key: attestor_primitives::ChainKey,
    pubkey_of: impl FnOnce(&AttestorId) -> Option<bls_signatures::PublicKey>,
) -> Screened {
    use parity_scale_codec::Decode;
    let Ok(header) = VoteHeader::decode(&mut &bytes[..]) else {
        return Screened::Malformed;
    };
    if header.chain_key != chain_key {
        return Screened::WrongChain(header.chain_key);
    }
    let Some(pubkey) = pubkey_of(&header.attestor) else {
        return Screened::UnknownAttestor {
            attestor: header.attestor,
            height: header.height,
        };
    };
    match Vote::decode_all(&mut &bytes[..]) {
        Ok(vote) => Screened::Known(Box::new(vote), pubkey),
        Err(_) => Screened::Malformed,
    }
}

/// The peer `attestor` is bound to: its registered networking identity, or during rollout the
/// publisher of its first verified vote.
fn bound_peer(
    peers_by_attestor: &[(AttestorId, libp2p::PeerId)],
    attestor: &AttestorId,
) -> Option<libp2p::PeerId> {
    peers_by_attestor
        .iter()
        .find(|(a, _)| a == attestor)
        .map(|(_, p)| *p)
}

/// What to do with a copy of a vote the pool already holds.
#[derive(Debug, PartialEq, Eq)]
enum DuplicateRelay {
    /// Published by the attestor's bound peer: relay it.
    Relay,
    /// No binding yet: relay it and bind its publisher, first-come.
    RelayAndBind,
    /// Published by any other identity, or unauthenticated: drop it.
    Drop,
}

/// Copies are relayed only from the attestor's own bound peer. Registered members are bound from
/// the registry up front; a member with no binding yet (its first vote was buffered before local
/// data existed) binds the first verified copy's publisher, as a fresh vote would. Copies of our
/// own votes are never relayed: we publish those ourselves and never bind our id from gossip.
fn duplicate_relay(
    peers_by_attestor: &[(AttestorId, libp2p::PeerId)],
    local: &AttestorId,
    attestor: &AttestorId,
    source: Option<libp2p::PeerId>,
) -> DuplicateRelay {
    if attestor == local {
        return DuplicateRelay::Drop;
    }
    match (bound_peer(peers_by_attestor, attestor), source) {
        (_, None) => DuplicateRelay::Drop,
        (None, Some(_)) => DuplicateRelay::RelayAndBind,
        (Some(bound), Some(src)) if bound == src => DuplicateRelay::Relay,
        (Some(_), Some(_)) => DuplicateRelay::Drop,
    }
}

/// Admit a `NoLocal` vote into the pending buffer, enforcing one slot per `(height, attestor)`
/// and — when we've already learned the claimed attestor's peer id — that the authenticated
/// gossipsub publisher matches it. Always `Ignore`: we never propagate a vote we haven't
/// BLS-verified yet. A publisher that does not match the binding is dropped without taking the
/// slot, but not Rejected: the vote may be a genuine one re-published under another identity, and
/// Reject would penalize the honest neighbour that relayed it.
fn admit_pending_vote(
    pending_votes: &mut PendingVotes,
    max_pending_per_height: usize,
    peers_by_attestor: &[(AttestorId, libp2p::PeerId)],
    source: Option<libp2p::PeerId>,
    vote: Vote,
) -> Acceptance {
    let authenticated = match (bound_peer(peers_by_attestor, &vote.attestor), source) {
        // Known binding and the signed publisher matches — authenticated claim.
        (Some(bound), Some(src)) if src == bound => true,
        // Known binding but another publisher: not buffered, so it cannot take the slot. Ignore,
        // NOT Reject: a valid vote re-published under another identity is relayed by honest
        // neighbours that already hold local data, and Reject would penalize them for it. Debug,
        // not WARN: anyone on the topic can send these.
        (Some(bound), _) => {
            tracing::debug!(
                attestor = %vote.attestor,
                height = vote.height,
                expected_peer = %bound,
                source = ?source,
                "🎭 pending vote published by a peer other than its attestor's — ignoring"
            );
            return Acceptance::Ignore;
        }
        // No binding learned yet — can't authenticate the claim.
        (None, _) => false,
    };

    let entry = pending_votes.entry(vote.height).or_default();
    if entry.contains_key(&vote.attestor) {
        // An authenticated vote replaces whatever occupied the slot (e.g. an earlier spoof
        // that raced in before we had the binding). An unauthenticated one never displaces
        // an existing entry — first-come wins so a flooder can't overwrite a real vote.
        if authenticated {
            entry.insert(vote.attestor.clone(), vote);
        } else {
            tracing::debug!(
                digest = ?vote.digest,
                height = vote.height,
                "🕳️ pending slot already taken for this attestor — dropping"
            );
        }
    } else if entry.len() < max_pending_per_height {
        tracing::debug!(
            digest = ?vote.digest,
            height = vote.height,
            queued = entry.len() + 1,
            "🕳️ no local data yet — queuing vote"
        );
        entry.insert(vote.attestor.clone(), vote);
    } else {
        tracing::warn!(
            digest = ?vote.digest,
            height = vote.height,
            cap = max_pending_per_height,
            "🕳️ pending buffer full — dropping vote"
        );
    }
    Acceptance::Ignore
}

/// Whether a `NoLocal` vote at `height` is worth buffering. It must sit on the local attestation
/// schedule (so matching local data could ever exist for it) and inside the same admission window
/// the pool itself uses. Anything off-schedule or out-of-window can never become verifiable and
/// would only grow the pending buffer — the call sites drop those.
fn worth_buffering(shared: &Arc<Shared>, height: attestor_primitives::Height) -> bool {
    let interval = shared.attestation_interval().get();
    let max_catchup = shared.max_catchup().get();
    let finalized = shared.latest_finalized_rx.borrow().map(|info| info.height);
    is_bufferable(
        height,
        shared.genesis,
        interval,
        max_catchup,
        finalized,
        shared.start_height,
    )
}

/// Pure predicate behind [`worth_buffering`], split out so the schedule/window logic is unit
/// testable without a full [`Shared`].
fn is_bufferable(
    height: attestor_primitives::Height,
    genesis: attestor_primitives::Height,
    interval: attestor_primitives::Height,
    max_catchup: attestor_primitives::Height,
    finalized: Option<attestor_primitives::Height>,
    start_height: attestor_primitives::Height,
) -> bool {
    // `StreamAttestation` emits the genesis attestation once and every later attestation at an
    // absolute multiple of the interval (`next - next % interval`). A height that is neither can
    // never gain local data.
    if height != genesis && height % interval != 0 {
        return false;
    }
    // Bound to the window the pool would admit (see `ValidateQuorum::height_admissible`):
    // above the last finalized attestation and within `max_catchup` *blocks* of it
    // (`max_catchup` is a block-count bound, matching the runtime storage docs and
    // `StreamAttestation` — production never emits further ahead than that). `max(interval)`
    // keeps the next interval-aligned target admissible when the configured bound is smaller
    // than the interval. Anchoring on the finalized height (not local production, which only
    // climbs) keeps the buffer bounded.
    let window = max_catchup.max(interval);
    match finalized {
        Some(finalized) => height > finalized && height <= finalized.saturating_add(window),
        // Nothing attested on-chain yet. The floor must be *inclusive* of `start_height` here:
        // at a cold-start bootstrap `start_height == genesis`, and the genesis votes peers
        // gossip are exactly the ones we must hold until our own genesis data is built. An
        // exclusive floor (the old `unwrap_or(start_height)` collapse) dropped them — and a
        // gossipsub `Ignore` is terminal (the message is marked seen and never redelivered;
        // production emits its genesis vote once), so staggered/parallel cold starts could
        // leave every attestor short of genesis quorum.
        None => height >= start_height && height <= start_height.saturating_add(window),
    }
}

/// Re-process a vote that was previously queued because local data was missing. Local data
/// should now be present (production just signaled us); this is the same verify + pool-send
/// pipeline `handle_vote_msg` runs, minus the queueing fallback.
async fn retry_pending_vote(shared: &Arc<Shared>, vote: Vote) {
    let local = shared.proof_cache.local_data(vote.height);
    let pubkey = shared.bls_store.pubkey(vote.attestor.account_id());
    match verify_vote(&vote, shared.chain_key, local.as_ref(), pubkey.as_ref()) {
        VerifyResult::Accept => {
            if let Some(Err(err)) = shared.pool_send.send(vote.clone()) {
                err.log_error(vote.digest);
            }
        }
        // Anything other than Accept at retry time is a real problem (divergent digest from
        // a peer who saw a different eth block, bad sig, etc.) — log and drop. NoLocal here
        // would mean production raced its own signal; harmless, just drop.
        result => {
            tracing::debug!(
                digest = ?vote.digest,
                height = vote.height,
                ?result,
                "🕳️ pending vote no longer admissible at retry"
            );
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_pending_routing_entry_stays_within_the_address_cap() {
        use libp2p::kad::{store::MemoryStore, Behaviour, Config, RoutingUpdate, K_VALUE};
        use libp2p::swarm::{
            behaviour::ConnectionEstablished, ConnectionId, FromSwarm, NetworkBehaviour,
        };
        use libp2p::{identity::Keypair, Multiaddr, PeerId};

        let local = PeerId::random();
        let mut kad = Behaviour::with_config(
            local,
            MemoryStore::new(local),
            Config::new(libp2p::StreamProtocol::new("/test/kad/1")),
        );
        let addr = |n: u32| -> Multiaddr {
            format!(
                "/ip4/10.{}.{}.{}/tcp/30333",
                n >> 16 & 255,
                n >> 8 & 255,
                n & 255
            )
            .parse()
            .unwrap()
        };
        // Fill the first random peer's bucket with K disconnected peers. A further peer for that
        // bucket can then only take the pending slot, and only while connected (identify only
        // arrives over a connection).
        let random_peer = || Keypair::generate_ed25519().public().to_peer_id();
        let range = kad.kbucket(random_peer()).unwrap().range();
        let mut same_bucket = std::iter::repeat_with(random_peer)
            .filter(|peer| kad.kbucket(*peer).unwrap().range() == range);
        let peers: Vec<PeerId> = same_bucket.by_ref().take(K_VALUE.get() + 1).collect();
        let mut n = 0u32;
        for peer in &peers[..K_VALUE.get()] {
            n += 1;
            assert!(matches!(
                kad.add_address(peer, addr(n)),
                RoutingUpdate::Success
            ));
        }
        let pending_peer = peers[K_VALUE.get()];
        n += 1;
        let endpoint = libp2p::core::ConnectedPoint::Dialer {
            address: addr(n),
            role_override: libp2p::core::Endpoint::Dialer,
            port_use: libp2p::core::transport::PortUse::New,
        };
        kad.on_swarm_event(FromSwarm::ConnectionEstablished(ConnectionEstablished {
            peer_id: pending_peer,
            connection_id: ConnectionId::new_unchecked(0),
            endpoint: &endpoint,
            failed_addresses: &[],
            other_established: 0,
        }));
        assert!(matches!(
            kad.add_address(&pending_peer, addr(n)),
            RoutingUpdate::Pending
        ));
        assert!(super::routing_addrs(&mut kad, &pending_peer).is_none());

        for _ in 0..4 {
            let announced = (0..super::identify_addrs::MAX_ADDRS_PER_PEER as u32)
                .map(|_| {
                    n += 1;
                    addr(n)
                })
                .collect();
            super::add_identify_addrs(&mut kad, &pending_peer, announced);
        }

        let entry = kad.remove_peer(&pending_peer).expect("still pending");
        assert!(entry.node.value.len() <= super::identify_addrs::MAX_ADDRS_PER_PEER);
    }

    #[test]
    fn insufficient_peers_is_expected_only_for_a_solo_attestor() {
        use libp2p::gossipsub::PublishError;
        assert!(super::publish_failure_is_expected(
            &PublishError::InsufficientPeers,
            true
        ));
        // In a real set the same error is the stalled-mesh signal and must stay a warning.
        assert!(!super::publish_failure_is_expected(
            &PublishError::InsufficientPeers,
            false
        ));
        // Other failures are never expected, solo or not.
        assert!(!super::publish_failure_is_expected(
            &PublishError::MessageTooLarge,
            true
        ));
    }

    use super::{
        apply_peer_registry, deny_decision, drain_pending_votes, ensure_local_peer_key,
        is_bufferable, note_attestor_peer, note_verified_vote_peer, update_peer_registry,
        PendingVotes,
    };
    use attestor_primitives::AttestorId;

    fn att(n: u8) -> AttestorId {
        AttestorId::from_public([n; 32])
    }

    pub(super) fn registry(
        required: bool,
        attestors: Vec<(AttestorId, Option<libp2p::PeerId>)>,
    ) -> crate::peer_registry::Registry {
        crate::peer_registry::Registry {
            genesis_hash: Default::default(),
            registration_required: required,
            attestors,
            waiting_attestors: vec![],
            finalized_hash: Default::default(),
            finalized_number: 0,
        }
    }

    #[test]
    fn sole_registered_public_seed_bootstraps_during_rollout_and_enforcement() {
        let local = libp2p::PeerId::random();
        for required in [false, true] {
            let registry = registry(required, vec![(att(1), Some(local))]);
            // Startup and admission consume the same finalized-registry decision. This also
            // covers a restart after every other committee member has been chilled.
            assert!(registry.has_bootstrap_peers(local));
            let mut admission = super::admission::Behaviour::new(2);
            super::configure_bootstrap_admission(
                &mut admission,
                &std::collections::HashSet::new(),
                &[],
                local,
                false,
                true,
                &registry,
            )
            .unwrap();
            assert!(!admission.is_reserved(&local));
        }
    }

    #[test]
    fn incomplete_committee_cannot_bootstrap_a_public_seed_with_only_its_own_key() {
        let local = libp2p::PeerId::random();
        for attestors in [
            vec![],
            vec![(att(1), None)],
            vec![(att(1), Some(local)), (att(2), None)],
        ] {
            let registry = registry(false, attestors);
            assert!(!registry.has_bootstrap_peers(local));
            assert!(super::configure_bootstrap_admission(
                &mut super::admission::Behaviour::new(2),
                &std::collections::HashSet::new(),
                &[],
                local,
                false,
                true,
                &registry,
            )
            .is_err());
        }
    }

    #[test]
    fn public_seed_waits_past_leftover_fallback_peers_until_a_key_finalizes() {
        let local = libp2p::PeerId::random();
        let stale = libp2p::PeerId::random();
        let remote = libp2p::PeerId::random();
        let configured = [local, stale];
        let boot_peers = std::collections::HashSet::new();
        let mut registry = registry(true, vec![]);
        let mut admission = super::admission::Behaviour::new(2);

        assert!(!super::can_bootstrap_seed(
            local,
            false,
            &configured,
            &registry
        ));
        let error = super::configure_bootstrap_admission(
            &mut admission,
            &boot_peers,
            &configured,
            local,
            false,
            true,
            &registry,
        )
        .unwrap_err();
        assert!(error
            .to_string()
            .contains("finalized committee networking keys"));
        assert!(error.to_string().contains("are ignored"));
        assert!(!admission.is_reserved(&stale));

        // A fresh finalized snapshot, including a waiting candidate, releases the startup wait.
        for waiting in [false, true] {
            registry.attestors.clear();
            registry.waiting_attestors.clear();
            if waiting {
                registry.waiting_attestors.push((att(1), Some(remote)));
            } else {
                registry.attestors.push((att(1), Some(remote)));
            }
            assert!(super::can_bootstrap_seed(
                local,
                false,
                &configured,
                &registry
            ));
            super::configure_bootstrap_admission(
                &mut admission,
                &boot_peers,
                &configured,
                local,
                false,
                true,
                &registry,
            )
            .unwrap();
            assert!(!admission.is_reserved(&stale));
        }
    }

    #[test]
    fn public_seed_fallback_stops_working_when_enforcement_finalizes() {
        let local = libp2p::PeerId::random();
        let remote = libp2p::PeerId::random();
        let mut registry = registry(false, vec![]);
        let mut admission = super::admission::Behaviour::new(2);

        assert!(!super::can_bootstrap_seed(
            local,
            false,
            &[local],
            &registry
        ));
        assert!(super::can_bootstrap_seed(
            local,
            false,
            &[local, remote],
            &registry
        ));
        super::configure_bootstrap_admission(
            &mut admission,
            &std::collections::HashSet::new(),
            &[local, remote],
            local,
            false,
            true,
            &registry,
        )
        .unwrap();
        assert!(admission.is_reserved(&remote));
        assert!(!admission.is_reserved(&local));

        registry.registration_required = true;
        assert!(!super::can_bootstrap_seed(
            local,
            false,
            &[local, remote],
            &registry
        ));
    }

    #[test]
    fn enforced_public_seed_keeps_boot_nodes_without_reserving_fallback_peers() {
        let local = libp2p::PeerId::random();
        let boot = libp2p::PeerId::random();
        let fallback = libp2p::PeerId::random();
        let registry = registry(true, vec![]);
        let mut admission = super::admission::Behaviour::new(2);

        assert!(super::can_bootstrap_seed(
            local,
            true,
            &[fallback],
            &registry
        ));
        super::configure_bootstrap_admission(
            &mut admission,
            &std::collections::HashSet::from([boot]),
            &[fallback],
            local,
            false,
            true,
            &registry,
        )
        .unwrap();
        assert!(admission.is_reserved(&boot));
        assert!(!admission.is_reserved(&fallback));
    }

    fn swarm() -> libp2p::Swarm<super::behavior::P2PBehavior> {
        let topic = libp2p::gossipsub::IdentTopic::new("1/attest");
        libp2p::SwarmBuilder::with_new_identity()
            .with_tokio()
            .with_tcp(
                libp2p::tcp::Config::default(),
                libp2p::noise::Config::new,
                libp2p::yamux::Config::default,
            )
            .unwrap()
            .with_behaviour(|key| super::behavior::P2PBehavior::new(key, false, &topic))
            .unwrap()
            .build()
    }

    fn routing_addrs_of(
        swarm: &mut libp2p::Swarm<super::behavior::P2PBehavior>,
        peer: &libp2p::PeerId,
    ) -> Vec<libp2p::Multiaddr> {
        swarm
            .behaviour_mut()
            .kad
            .kbucket(*peer)
            .and_then(|bucket| {
                bucket
                    .iter()
                    .find(|e| e.node.key.preimage() == peer)
                    .map(|e| e.node.value.iter().cloned().collect())
            })
            .unwrap_or_default()
    }

    #[tokio::test]
    async fn a_boot_address_is_restored_only_when_the_peer_has_none_left() {
        let mut swarm = swarm();
        let boot_peer = libp2p::PeerId::random();
        let configured: libp2p::Multiaddr = "/ip4/10.0.0.9/tcp/1".parse().unwrap();
        let learned: libp2p::Multiaddr = "/ip4/10.0.0.10/tcp/1".parse().unwrap();
        let second: libp2p::Multiaddr = "/ip4/10.0.0.11/tcp/1".parse().unwrap();
        let boot = vec![(boot_peer, configured.clone()), (boot_peer, second.clone())];

        // The configured address was dropped (it answered as another peer); a learned one
        // remains, so the configured one is not put back.
        swarm
            .behaviour_mut()
            .kad
            .add_address(&boot_peer, learned.clone());
        super::redial_reserved_peers(&mut swarm, &boot, &Default::default(), |_| false);
        assert_eq!(
            routing_addrs_of(&mut swarm, &boot_peer),
            vec![learned.clone().with_p2p(boot_peer).unwrap()]
        );

        // Every address gone: all configured ones come back.
        swarm.behaviour_mut().kad.remove_peer(&boot_peer);
        super::redial_reserved_peers(&mut swarm, &boot, &Default::default(), |_| false);
        assert_eq!(
            routing_addrs_of(&mut swarm, &boot_peer),
            vec![
                configured.with_p2p(boot_peer).unwrap(),
                second.with_p2p(boot_peer).unwrap()
            ]
        );
    }

    #[tokio::test]
    async fn a_denied_boot_peer_is_neither_restored_nor_dialed() {
        let mut swarm = swarm();
        let boot_peer = libp2p::PeerId::random();
        swarm.behaviour_mut().admission.pin(boot_peer);
        let boot = vec![(boot_peer, "/ip4/10.0.0.9/tcp/1".parse().unwrap())];
        super::redial_reserved_peers(&mut swarm, &boot, &Default::default(), |peer| {
            *peer == boot_peer
        });
        assert!(routing_addrs_of(&mut swarm, &boot_peer).is_empty());
        assert_eq!(
            swarm
                .network_info()
                .connection_counters()
                .num_pending_outgoing(),
            0
        );
    }

    #[tokio::test]
    async fn a_peer_in_redial_backoff_is_not_dialed() {
        let mut swarm = swarm();
        let peer = libp2p::PeerId::random();
        swarm.behaviour_mut().admission.pin(peer);
        swarm
            .behaviour_mut()
            .kad
            .add_address(&peer, "/ip4/10.0.0.9/tcp/1".parse().unwrap());
        let pending = |swarm: &libp2p::Swarm<super::behavior::P2PBehavior>| {
            swarm
                .network_info()
                .connection_counters()
                .num_pending_outgoing()
        };

        let mut backoff = super::RedialBackoff::default();
        backoff.failed(peer, std::time::Instant::now());
        super::redial_reserved_peers(&mut swarm, &[], &backoff, |_| false);
        assert_eq!(pending(&swarm), 0);

        backoff.connected(&peer);
        super::redial_reserved_peers(&mut swarm, &[], &backoff, |_| false);
        assert_eq!(pending(&swarm), 1);
    }

    #[test]
    fn redial_backoff_doubles_up_to_the_cap_and_clears_on_connect() {
        use super::{RedialBackoff, REDIAL_BACKOFF_MAX, REDIAL_INTERVAL};
        let peer = libp2p::PeerId::random();
        let t0 = std::time::Instant::now();
        let mut backoff = RedialBackoff::default();
        assert!(backoff.ready(&peer, t0));

        assert!(backoff.failed(peer, t0));
        assert!(!backoff.ready(&peer, t0 + REDIAL_INTERVAL / 2));
        assert!(backoff.ready(&peer, t0 + REDIAL_INTERVAL));

        assert!(!backoff.failed(peer, t0));
        assert!(!backoff.ready(&peer, t0 + REDIAL_INTERVAL));
        assert!(backoff.ready(&peer, t0 + REDIAL_INTERVAL * 2));

        for _ in 0..20 {
            backoff.failed(peer, t0);
        }
        assert!(!backoff.ready(&peer, t0 + REDIAL_BACKOFF_MAX / 2));
        assert!(backoff.ready(&peer, t0 + REDIAL_BACKOFF_MAX));

        backoff.connected(&peer);
        assert!(backoff.ready(&peer, t0));
    }

    #[tokio::test]
    async fn a_wrong_peer_address_is_removed_but_the_peer_stays() {
        let mut swarm = swarm();
        let peer = libp2p::PeerId::random();
        let good: libp2p::Multiaddr = "/ip4/10.0.0.1/tcp/1".parse().unwrap();
        let wrong: libp2p::Multiaddr = "/ip4/127.0.0.1/tcp/1".parse().unwrap();
        swarm.behaviour_mut().kad.add_address(&peer, good.clone());
        swarm.behaviour_mut().kad.add_address(&peer, wrong.clone());
        assert_eq!(routing_addrs_of(&mut swarm, &peer).len(), 2);

        // The dial endpoint carries the /p2p suffix; the stored form is matched either way.
        let dialed = wrong.with_p2p(peer).unwrap();
        super::remove_routing_address(&mut swarm.behaviour_mut().kad, &peer, &dialed);
        assert_eq!(
            routing_addrs_of(&mut swarm, &peer),
            vec![good.with_p2p(peer).unwrap()]
        );
    }

    async fn until_connected(
        node: &mut libp2p::Swarm<super::behavior::P2PBehavior>,
        seed: &mut libp2p::Swarm<super::behavior::P2PBehavior>,
        seed_id: libp2p::PeerId,
    ) -> Result<(), tokio::time::error::Elapsed> {
        use futures::StreamExt as _;
        use libp2p::swarm::SwarmEvent;
        tokio::time::timeout(std::time::Duration::from_secs(20), async {
            loop {
                tokio::select! {
                    event = node.select_next_some() => {
                        if let SwarmEvent::ConnectionEstablished { peer_id, .. } = event {
                            if peer_id == seed_id { break; }
                        }
                    }
                    _ = seed.select_next_some() => {}
                }
            }
        })
        .await
    }

    #[tokio::test]
    async fn a_closed_link_to_a_reserved_peer_is_redialed() {
        use futures::StreamExt as _;
        use libp2p::swarm::SwarmEvent;

        let mut seed = swarm();
        let mut node = swarm();
        seed.listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
            .unwrap();
        let seed_addr = loop {
            if let SwarmEvent::NewListenAddr { address, .. } = seed.select_next_some().await {
                break address;
            }
        };
        let seed_id = *seed.local_peer_id();
        let node_id = *node.local_peer_id();
        seed.behaviour_mut().admission.pin(node_id);
        node.behaviour_mut().admission.pin(seed_id);
        let boot = vec![(seed_id, seed_addr.with_p2p(seed_id).unwrap())];

        super::redial_reserved_peers(&mut node, &boot, &Default::default(), |_| false);
        until_connected(&mut node, &mut seed, seed_id)
            .await
            .expect("first connection");

        // Drop the link from the seed's side, as a network blip would.
        let _ = seed.disconnect_peer_id(node_id);
        tokio::time::timeout(std::time::Duration::from_secs(20), async {
            loop {
                tokio::select! {
                    event = node.select_next_some() => {
                        if let SwarmEvent::ConnectionClosed { peer_id, num_established: 0, .. } = event {
                            if peer_id == seed_id { break; }
                        }
                    }
                    _ = seed.select_next_some() => {}
                }
            }
        })
        .await
        .expect("link closed");
        assert!(!node.is_connected(&seed_id));

        super::redial_reserved_peers(&mut node, &boot, &Default::default(), |_| false);
        until_connected(&mut node, &mut seed, seed_id)
            .await
            .expect("the reserved peer is dialed again");
    }

    #[tokio::test]
    async fn kademlia_does_not_store_records_sent_by_other_peers() {
        use super::behavior::P2PBehaviorEvent;
        use futures::StreamExt as _;
        use libp2p::kad::{store::RecordStore as _, Event, InboundRequest, Quorum, Record};
        use libp2p::swarm::SwarmEvent;

        let mut server = swarm();
        let mut sender = swarm();
        server
            .behaviour_mut()
            .kad
            .set_mode(Some(libp2p::kad::Mode::Server));
        server
            .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
            .unwrap();
        let server_addr = loop {
            if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
                break address;
            }
        };
        let server_id = *server.local_peer_id();
        sender
            .behaviour_mut()
            .kad
            .add_address(&server_id, server_addr);

        let key = libp2p::kad::RecordKey::new(&b"record");
        let record = Record::new(key.clone(), vec![7; 1024]);

        // The first connection can close before the request goes out (connection setup races
        // with admission), so resend until the server reports the request.
        let mut resend = tokio::time::interval(std::time::Duration::from_secs(2));
        tokio::time::timeout(std::time::Duration::from_secs(60), async {
            loop {
                tokio::select! {
                    _ = resend.tick() => {
                        sender.behaviour_mut().kad.put_record_to(
                            record.clone(),
                            std::iter::once(server_id),
                            Quorum::One,
                        );
                    }
                    event = server.select_next_some() => {
                        if let SwarmEvent::Behaviour(P2PBehaviorEvent::Kad(Event::InboundRequest {
                            request: InboundRequest::PutRecord { .. },
                        })) = event
                        {
                            break;
                        }
                    }
                    _ = sender.select_next_some() => {}
                }
            }
        })
        .await
        .expect("server receives the record");

        // Provider announcements go through the same `StoreInserts::FilterBoth` setting.
        let store = server.behaviour_mut().kad.store_mut();
        assert!(store.get(&key).is_none());
        assert_eq!(store.records().count(), 0);
    }

    #[tokio::test]
    async fn registered_identity_cannot_be_rebound_by_a_republished_valid_vote() {
        let mut swarm = swarm();
        let (registered, attacker) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let registry = registry(false, vec![(att(1), Some(registered))]);
        let mut bindings = Vec::new();
        apply_peer_registry(&mut swarm, &mut bindings, &registry, &[], &mut 0);
        note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            attacker,
        );
        assert_eq!(bindings, vec![(att(1), registered)]);
        assert!(!swarm.behaviour().admission.is_reserved(&attacker));
    }

    #[tokio::test]
    async fn waiting_peer_is_admitted_before_election_and_eviction_revokes_cached_reservations() {
        use libp2p::swarm::{ConnectionId, NetworkBehaviour as _};
        let mut swarm = swarm();
        // Saturate the public pool without opening real sockets.
        swarm.behaviour_mut().admission = super::admission::Behaviour::new(0);
        let (member, old, republisher) = (
            libp2p::PeerId::random(),
            libp2p::PeerId::random(),
            libp2p::PeerId::random(),
        );
        let mut registry = registry(false, vec![]);
        registry.waiting_attestors = vec![(att(1), Some(member))];
        let mut bindings = vec![(att(1), old)];
        apply_peer_registry(&mut swarm, &mut bindings, &registry, &[member], &mut 0);
        assert!(
            bindings.is_empty(),
            "waiting must not enter the inactive-voter deny gate"
        );
        let addr = "/ip4/127.0.0.1/tcp/9000".parse().unwrap();
        assert!(swarm
            .behaviour_mut()
            .admission
            .handle_established_inbound_connection(
                ConnectionId::new_unchecked(1),
                member,
                &addr,
                &addr
            )
            .is_ok());
        assert!(swarm
            .behaviour_mut()
            .admission
            .handle_established_inbound_connection(
                ConnectionId::new_unchecked(2),
                republisher,
                &addr,
                &addr
            )
            .is_err());

        // Election and a valid BLS vote can precede the next registry refresh. Keep the
        // registered transport identity even if another peer republishes that vote.
        note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            republisher,
        );
        assert_eq!(bindings, vec![(att(1), member)]);
        super::handle_peer_deactivated(
            &mut swarm,
            &mut bindings,
            &registry,
            &mut 0,
            &crate::shared::PeerDeactivated {
                attestor: att(1),
                finalized_number: 1,
            },
            |_| false,
        );
        assert!(!swarm.behaviour().admission.is_reserved(&member));
        assert!(swarm
            .behaviour_mut()
            .admission
            .handle_established_inbound_connection(
                ConnectionId::new_unchecked(3),
                member,
                &addr,
                &addr
            )
            .is_err());
    }

    #[tokio::test]
    async fn registry_refresh_keeps_a_deactivated_fallback_peer_revoked() {
        let mut swarm = swarm();
        let member = libp2p::PeerId::random();
        let mut bindings = vec![(att(1), member)];
        let mut minimum = 0;
        let current = registry(false, vec![(att(1), None)]);
        apply_peer_registry(&mut swarm, &mut bindings, &current, &[member], &mut minimum);
        assert!(swarm.behaviour().admission.is_reserved(&member));

        super::handle_peer_deactivated(
            &mut swarm,
            &mut bindings,
            &current,
            &mut minimum,
            &crate::shared::PeerDeactivated {
                attestor: att(1),
                finalized_number: 1,
            },
            |_| false,
        );
        assert!(!swarm.behaviour().admission.is_reserved(&member));

        // The next finalized snapshot no longer lists the attestor: the manual fallback must
        // not hand the evicted peer its reservation back.
        let mut after = registry(false, vec![]);
        after.finalized_number = 1;
        assert!(apply_peer_registry(
            &mut swarm,
            &mut bindings,
            &after,
            &[member],
            &mut minimum
        ));
        assert!(!swarm.behaviour().admission.is_reserved(&member));

        // Rejoining restores the fallback reservation.
        let mut rejoined = registry(false, vec![(att(1), None)]);
        rejoined.finalized_number = 2;
        assert!(apply_peer_registry(
            &mut swarm,
            &mut bindings,
            &rejoined,
            &[member],
            &mut minimum
        ));
        assert!(swarm.behaviour().admission.is_reserved(&member));
    }

    #[tokio::test]
    async fn waiting_deactivation_uses_registered_identity_before_first_vote() {
        for required in [false, true] {
            for other_active in [false, true] {
                let mut swarm = swarm();
                let member = libp2p::PeerId::random();
                let mut registry = registry(required, vec![]);
                registry.waiting_attestors = vec![(att(1), Some(member))];
                let mut bindings = Vec::new();
                apply_peer_registry(&mut swarm, &mut bindings, &registry, &[member], &mut 0);
                assert!(bindings.is_empty());
                assert!(swarm.behaviour().admission.is_reserved(&member));
                if other_active {
                    note_attestor_peer(&mut bindings, att(2), member);
                }
                let is_active = |id: &AttestorId| other_active && *id == att(2);
                super::handle_peer_deactivated(
                    &mut swarm,
                    &mut bindings,
                    &registry,
                    &mut 0,
                    &crate::shared::PeerDeactivated {
                        attestor: att(1),
                        finalized_number: 1,
                    },
                    is_active,
                );
                assert!(bindings.contains(&(att(1), member)));
                assert_eq!(
                    swarm.behaviour().admission.is_reserved(&member),
                    other_active
                );
                assert_eq!(
                    deny_decision(
                        bindings
                            .iter()
                            .filter(|(_, peer)| *peer == member)
                            .map(|(id, _)| id),
                        is_active,
                    ),
                    !other_active
                );
            }
        }
    }

    #[tokio::test]
    async fn stale_registry_cannot_undo_deactivation_but_later_reactivation_can() {
        for required in [false, true] {
            let mut swarm = swarm();
            let member = libp2p::PeerId::random();
            let mut current = registry(required, vec![]);
            current.finalized_number = 10;
            current.waiting_attestors = vec![(att(1), Some(member))];
            let mut bindings = Vec::new();
            let mut minimum = 0;
            assert!(apply_peer_registry(
                &mut swarm,
                &mut bindings,
                &current,
                &[member],
                &mut minimum
            ));
            assert!(swarm.behaviour().admission.is_reserved(&member));

            let removal = crate::shared::PeerDeactivated {
                attestor: att(1),
                finalized_number: 20,
            };
            super::handle_peer_deactivated(
                &mut swarm,
                &mut bindings,
                &current,
                &mut minimum,
                &removal,
                |_| false,
            );
            assert_eq!(minimum, 20);
            assert!(!swarm.behaviour().admission.is_reserved(&member));

            // A refresh can be newer than our last registry but still predate the removal.
            let mut next = current.clone();
            next.finalized_number = 15;
            assert!(!apply_peer_registry(
                &mut swarm,
                &mut bindings,
                &next,
                &[member],
                &mut minimum
            ));
            assert_eq!(bindings, vec![(att(1), member)]);
            assert!(!swarm.behaviour().admission.is_reserved(&member));

            next.finalized_number = 20;
            next.waiting_attestors.clear();
            assert!(apply_peer_registry(
                &mut swarm,
                &mut bindings,
                &next,
                &[],
                &mut minimum
            ));
            assert!(!swarm.behaviour().admission.is_reserved(&member));

            // Reactivation clears the deny binding and restores capacity. A delayed/backfilled
            // removal notification must not undo this already-finalized post-block state.
            next.finalized_number = 21;
            next.waiting_attestors = vec![(att(1), Some(member))];
            assert!(apply_peer_registry(
                &mut swarm,
                &mut bindings,
                &next,
                &[member],
                &mut minimum
            ));
            current = next;
            super::handle_peer_deactivated(
                &mut swarm,
                &mut bindings,
                &current,
                &mut minimum,
                &removal,
                |_| false,
            );
            assert!(bindings.is_empty());
            assert!(swarm.behaviour().admission.is_reserved(&member));
        }
    }

    #[tokio::test]
    async fn unchanged_reservations_still_advance_the_removal_watermark() {
        let mut swarm = swarm();
        let member = libp2p::PeerId::random();
        let mut current = registry(true, vec![(att(1), Some(member))]);
        current.finalized_number = 10;
        let mut bindings = Vec::new();
        let mut minimum = 0;
        apply_peer_registry(&mut swarm, &mut bindings, &current, &[], &mut minimum);
        let mut next = current.clone();
        next.finalized_number = 20;
        next.finalized_hash = cc_client::H256::repeat_byte(1);
        assert!(current.same_reservations(&next));
        assert!(update_peer_registry(
            &mut swarm,
            &mut bindings,
            &current,
            &next,
            &[],
            &mut minimum
        ));
        assert_eq!(minimum, 20);
        // A delayed event already covered by the newer view must not evict its active peer.
        super::handle_peer_deactivated(
            &mut swarm,
            &mut bindings,
            &next,
            &mut minimum,
            &crate::shared::PeerDeactivated {
                attestor: att(1),
                finalized_number: 15,
            },
            |_| false,
        );
        assert!(swarm.behaviour().admission.is_reserved(&member));
    }

    #[tokio::test]
    async fn coalesced_removal_and_reactivation_reconcile_even_when_membership_is_identical() {
        for required in [false, true] {
            let mut swarm = swarm();
            let member = libp2p::PeerId::random();
            let mut current = registry(required, vec![]);
            current.finalized_number = 10;
            current.waiting_attestors = vec![(att(1), Some(member))];
            let mut bindings = Vec::new();
            let mut minimum = 0;
            apply_peer_registry(&mut swarm, &mut bindings, &current, &[member], &mut minimum);
            let removal = crate::shared::PeerDeactivated {
                attestor: att(1),
                finalized_number: 20,
            };
            super::handle_peer_deactivated(
                &mut swarm,
                &mut bindings,
                &current,
                &mut minimum,
                &removal,
                |_| false,
            );
            assert!(!swarm.behaviour().admission.is_reserved(&member));
            let mut next = current.clone();
            next.finalized_number = 15;
            assert!(!update_peer_registry(
                &mut swarm,
                &mut bindings,
                &current,
                &next,
                &[member],
                &mut minimum
            ));
            assert!(!swarm.behaviour().admission.is_reserved(&member));

            next.finalized_number = 21;
            assert!(current.same_reservations(&next));
            assert!(update_peer_registry(
                &mut swarm,
                &mut bindings,
                &current,
                &next,
                &[member],
                &mut minimum
            ));
            assert!(bindings.is_empty());
            assert!(swarm.behaviour().admission.is_reserved(&member));
            super::handle_peer_deactivated(
                &mut swarm,
                &mut bindings,
                &next,
                &mut minimum,
                &removal,
                |_| false,
            );
            assert!(swarm.behaviour().admission.is_reserved(&member));
        }
    }

    fn in_routing_table(
        swarm: &mut libp2p::Swarm<super::behavior::P2PBehavior>,
        peer: &libp2p::PeerId,
    ) -> bool {
        swarm
            .behaviour_mut()
            .kad
            .kbuckets()
            .any(|bucket| bucket.iter().any(|entry| entry.node.key.preimage() == peer))
    }

    #[tokio::test]
    async fn deny_gate_eviction_keeps_a_finalized_committee_reservation() {
        for required in [false, true] {
            let mut swarm = swarm();
            let member = libp2p::PeerId::random();
            let mut current = registry(required, vec![(att(1), Some(member))]);
            current.finalized_number = 10;
            let mut bindings = Vec::new();
            let mut minimum = 0;
            apply_peer_registry(&mut swarm, &mut bindings, &current, &[], &mut minimum);
            // The registry can finalize an election before production refreshes the BLS store,
            // so the deny gate briefly reports the newly elected member as inactive.
            assert!(deny_decision(
                bindings
                    .iter()
                    .filter(|(_, peer)| *peer == member)
                    .map(|(id, _)| id),
                |_| false
            ));
            super::evict_peer(&mut swarm, member);
            // Identical membership skips the rebuild, so the eviction must not have dropped it.
            let mut next = current.clone();
            next.finalized_number = 11;
            update_peer_registry(
                &mut swarm,
                &mut bindings,
                &current,
                &next,
                &[],
                &mut minimum,
            );
            assert!(swarm.behaviour().admission.is_reserved(&member));
        }
    }

    #[tokio::test]
    async fn delayed_deactivation_evicts_a_peer_readmitted_before_the_bls_refresh() {
        for required in [false, true] {
            let mut swarm = swarm();
            let chilled = libp2p::PeerId::random();
            let mut current = registry(required, vec![(att(1), Some(chilled))]);
            current.finalized_number = 10;
            let mut bindings = Vec::new();
            let mut minimum = 0;
            apply_peer_registry(&mut swarm, &mut bindings, &current, &[], &mut minimum);
            // The registry finalizes the chill first and releases the slot.
            let mut next = registry(required, vec![]);
            next.finalized_number = 20;
            update_peer_registry(
                &mut swarm,
                &mut bindings,
                &current,
                &next,
                &[],
                &mut minimum,
            );
            assert!(!swarm.behaviour().admission.is_reserved(&chilled));
            // The peer is rediscovered while the stale BLS store still reports it active.
            assert!(!deny_decision(
                bindings
                    .iter()
                    .filter(|(_, peer)| *peer == chilled)
                    .map(|(id, _)| id),
                |_| true
            ));
            swarm
                .behaviour_mut()
                .kad
                .add_address(&chilled, "/ip4/127.0.0.1/tcp/9000".parse().unwrap());
            assert!(in_routing_table(&mut swarm, &chilled));
            super::handle_peer_deactivated(
                &mut swarm,
                &mut bindings,
                &next,
                &mut minimum,
                &crate::shared::PeerDeactivated {
                    attestor: att(1),
                    finalized_number: 20,
                },
                |_| false,
            );
            assert!(!in_routing_table(&mut swarm, &chilled));
            assert_eq!(minimum, 20);
        }
    }

    #[tokio::test]
    async fn registry_rotation_replaces_legacy_and_configured_reservations() {
        let mut swarm = swarm();
        let (old, new, boot) = (
            libp2p::PeerId::random(),
            libp2p::PeerId::random(),
            libp2p::PeerId::random(),
        );
        swarm.behaviour_mut().admission.pin(boot);
        let mut bindings = Vec::new();
        let legacy = registry(false, vec![(att(1), None)]);
        note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &legacy,
            att(1),
            old,
        );
        apply_peer_registry(
            &mut swarm,
            &mut bindings,
            &registry(true, vec![(att(1), Some(new))]),
            &[old],
            &mut 0,
        );
        assert_eq!(bindings, vec![(att(1), new)]);
        assert!(!swarm.behaviour().admission.is_reserved(&old));
        assert!(swarm.behaviour().admission.is_reserved(&new));
        assert!(swarm.behaviour().admission.is_reserved(&boot));
    }

    /// A member that voted from a learned peer and then registered a different one releases the
    /// learned reservation as soon as a verified vote installs the registered peer.
    #[tokio::test]
    async fn registering_a_new_peer_releases_the_learned_one() {
        let mut swarm = swarm();
        let (learned, registered) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let mut bindings = Vec::new();
        note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry(false, vec![(att(1), None)]),
            att(1),
            learned,
        );
        assert!(swarm.behaviour().admission.is_reserved(&learned));

        let released = note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry(false, vec![(att(1), Some(registered))]),
            att(1),
            learned,
        );
        assert_eq!(released, Some(learned));
        assert_eq!(bindings, vec![(att(1), registered)]);
        assert!(!swarm.behaviour().admission.is_reserved(&learned));
        assert!(swarm.behaviour().admission.is_reserved(&registered));
    }

    /// Releasing a learned binding leaves the committee reservation of a registered member that
    /// uses the same peer.
    #[tokio::test]
    async fn releasing_a_learned_peer_keeps_a_registered_members_reservation() {
        let mut swarm = swarm();
        let (shared, new) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let registry = registry(false, vec![(att(1), None), (att(3), Some(shared))]);
        swarm
            .behaviour_mut()
            .admission
            .set_committee_peers(registry.registered_peers(), false);
        let mut bindings = vec![(att(3), shared)];
        note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            shared,
        );

        let released = note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            new,
        );
        assert_eq!(released, Some(shared));
        assert!(swarm.behaviour().admission.is_reserved(&shared));
        super::evict_replaced_peer(&mut swarm, &bindings, &registry, shared);
        assert!(swarm.behaviour().admission.is_reserved(&shared));
    }

    /// `old` is bound to a legacy member (att 1) and to a former member (att 2) whose binding is
    /// kept for the deny gate. Returns the swarm, bindings and registry with `old` in Kademlia.
    fn co_bound_peer(
        extra_members: Vec<AttestorId>,
        old: libp2p::PeerId,
    ) -> (
        libp2p::Swarm<super::behavior::P2PBehavior>,
        Vec<(AttestorId, libp2p::PeerId)>,
        crate::peer_registry::Registry,
    ) {
        let mut swarm = swarm();
        let mut bindings = vec![(att(2), old)];
        let members = std::iter::once(att(1)).chain(extra_members);
        let registry = registry(false, members.map(|id| (id, None)).collect());
        for (id, _) in registry.attestors.clone() {
            note_verified_vote_peer(
                &mut swarm.behaviour_mut().admission,
                &mut bindings,
                &registry,
                id,
                old,
            );
        }
        swarm
            .behaviour_mut()
            .kad
            .add_address(&old, "/ip4/127.0.0.1/tcp/9000".parse().unwrap());
        assert!(in_routing_table(&mut swarm, &old));
        (swarm, bindings, registry)
    }

    #[tokio::test]
    async fn vote_replacement_evicts_a_peer_that_only_maps_to_former_members() {
        let (old, new) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let (mut swarm, mut bindings, registry) = co_bound_peer(vec![], old);

        let released = note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            new,
        );
        assert_eq!(released, Some(old));
        super::evict_replaced_peer(&mut swarm, &bindings, &registry, old);

        assert!(!in_routing_table(&mut swarm, &old));
        assert!(!swarm.behaviour().admission.is_reserved(&old));
        assert!(swarm.behaviour().admission.is_reserved(&new));
    }

    #[tokio::test]
    async fn vote_replacement_keeps_a_peer_another_active_member_still_uses() {
        let (old, new) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let (mut swarm, mut bindings, registry) = co_bound_peer(vec![att(3)], old);

        let released = note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            new,
        );
        assert_eq!(released, None);

        assert!(in_routing_table(&mut swarm, &old));
        assert!(swarm.behaviour().admission.is_reserved(&old));
    }

    #[tokio::test]
    async fn vote_replacement_keeps_a_peer_that_holds_another_reservation() {
        let (old, new) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let (mut swarm, mut bindings, registry) = co_bound_peer(vec![], old);
        swarm.behaviour_mut().admission.pin(old);

        let released = note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            new,
        );
        assert_eq!(released, Some(old));
        super::evict_replaced_peer(&mut swarm, &bindings, &registry, old);

        assert!(in_routing_table(&mut swarm, &old));
        assert!(swarm.behaviour().admission.is_reserved(&old));
    }

    /// The deny gate only targets peers tied to a former member, so a peer that no attestor maps
    /// to any more is left as an ordinary peer.
    #[tokio::test]
    async fn vote_replacement_leaves_an_unmapped_peer_alone() {
        let (old, new) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let (mut swarm, mut bindings, registry) = co_bound_peer(vec![], old);
        bindings.retain(|(id, _)| *id != att(2));

        let released = note_verified_vote_peer(
            &mut swarm.behaviour_mut().admission,
            &mut bindings,
            &registry,
            att(1),
            new,
        );
        assert_eq!(released, Some(old));
        super::evict_replaced_peer(&mut swarm, &bindings, &registry, old);

        assert!(in_routing_table(&mut swarm, &old));
    }

    #[tokio::test]
    async fn deactivated_member_loses_capacity_and_keeps_a_bounded_deny_binding() {
        let mut swarm = swarm();
        let old = libp2p::PeerId::random();
        let mut bindings = Vec::new();
        apply_peer_registry(
            &mut swarm,
            &mut bindings,
            &registry(true, vec![(att(1), Some(old))]),
            &[],
            &mut 0,
        );
        apply_peer_registry(
            &mut swarm,
            &mut bindings,
            &registry(true, vec![]),
            &[],
            &mut 0,
        );
        assert!(!swarm.behaviour().admission.is_reserved(&old));
        assert!(deny_decision(
            bindings
                .iter()
                .filter(|(_, peer)| *peer == old)
                .map(|(id, _)| id),
            |_| false
        ));
    }

    #[test]
    fn an_instance_stops_if_its_own_finalized_key_changes() {
        let (old, new) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let registry = registry(true, vec![(att(1), Some(new))]);
        assert!(ensure_local_peer_key(&registry, &att(1), old).is_err());
        assert!(ensure_local_peer_key(&registry, &att(1), new).is_ok());
    }

    // ------------------------------* attestor peer map *------------------------------ //

    #[test]
    fn note_attestor_peer_reports_the_replaced_peer_id() {
        let mut map = Vec::new();
        let (first, second) = (libp2p::PeerId::random(), libp2p::PeerId::random());

        assert_eq!(note_attestor_peer(&mut map, att(1), first), None);
        assert_eq!(note_attestor_peer(&mut map, att(1), first), None);
        assert_eq!(note_attestor_peer(&mut map, att(1), second), Some(first));
        assert_eq!(map, vec![(att(1), second)]);
    }

    // ------------------------------* deny-list decision *------------------------------ //

    #[test]
    fn unmapped_peer_is_never_denied() {
        // No attestor mapped to the peer → we can't tie it to a removed attestor → allow.
        let active: Vec<AttestorId> = vec![];
        let mapped: [AttestorId; 0] = [];
        assert!(!deny_decision(mapped.iter(), |a| active.contains(a)));
    }

    #[test]
    fn peer_mapped_only_to_inactive_attestor_is_denied() {
        let active: Vec<AttestorId> = vec![];
        let mapped = [att(1)];
        assert!(deny_decision(mapped.iter(), |a| active.contains(a)));
    }

    #[test]
    fn peer_mapped_to_active_attestor_is_allowed() {
        let active: Vec<AttestorId> = vec![att(1)];
        let mapped = [att(1)];
        assert!(!deny_decision(mapped.iter(), |a| active.contains(a)));
    }

    #[test]
    fn shared_peer_with_one_active_attestor_is_allowed() {
        // Same peer id bound to a chilled id (1) and a re-registered active id (2): the active
        // mapping must win, so a node that re-registers under a new active attestor id keeps
        // connectivity even though its old id is still chilled.
        let active: Vec<AttestorId> = vec![att(2)];
        let mapped = [att(1), att(2)];
        assert!(!deny_decision(mapped.iter(), |a| active.contains(a)));
    }

    #[test]
    fn shared_peer_with_all_inactive_attestors_is_denied() {
        let active: Vec<AttestorId> = vec![];
        let mapped = [att(1), att(2)];
        assert!(deny_decision(mapped.iter(), |a| active.contains(a)));
    }

    // ---------------------------* dial-failure eviction *--------------------------- //

    use super::{note_dial_failure, MAX_DIAL_FAILURES};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn peer_evicts_only_after_max_consecutive_dial_failures() {
        let mut failures = HashMap::new();
        let boot = HashSet::new();
        let peer = libp2p::PeerId::random();
        for _ in 0..MAX_DIAL_FAILURES - 1 {
            assert!(!note_dial_failure(&mut failures, &boot, peer));
        }
        assert!(note_dial_failure(&mut failures, &boot, peer));
    }

    #[test]
    fn eviction_clears_the_counter_for_a_fresh_start() {
        let mut failures = HashMap::new();
        let boot = HashSet::new();
        let peer = libp2p::PeerId::random();
        for _ in 0..MAX_DIAL_FAILURES {
            note_dial_failure(&mut failures, &boot, peer);
        }
        // Counter was cleared on eviction: the peer must survive another full round of failures
        // before evicting again (rediscovery is not punished for the old streak).
        assert!(!failures.contains_key(&peer));
        assert!(!note_dial_failure(&mut failures, &boot, peer));
    }

    #[test]
    fn boot_nodes_are_never_evicted_and_never_tracked() {
        let mut failures = HashMap::new();
        let peer = libp2p::PeerId::random();
        let boot: HashSet<_> = [peer].into();
        for _ in 0..MAX_DIAL_FAILURES * 2 {
            assert!(!note_dial_failure(&mut failures, &boot, peer));
        }
        assert!(failures.is_empty());
    }

    #[test]
    fn dial_failures_are_tracked_per_peer() {
        let mut failures = HashMap::new();
        let boot = HashSet::new();
        let a = libp2p::PeerId::random();
        let b = libp2p::PeerId::random();
        for _ in 0..MAX_DIAL_FAILURES - 1 {
            assert!(!note_dial_failure(&mut failures, &boot, a));
        }
        // b's single failure must not tip a over the threshold or vice versa.
        assert!(!note_dial_failure(&mut failures, &boot, b));
        assert!(note_dial_failure(&mut failures, &boot, a));
    }

    // ---------------------------* unfinalized-vote outbox *--------------------------- //

    use super::{enqueue_unfinalized, republish_outbox, MAX_OUTBOX};
    use attestor_pool::Vote;

    fn vote_at(height: u64) -> Vote {
        let sk = bls_signatures::PrivateKey::new([1u8; 32]);
        Vote {
            chain_key: 1,
            height,
            digest: attestor_primitives::Digest::from([0xAA; 32]),
            attestor: att(1),
            signature_bls: attestor_primitives::bls::WrapEncode(sk.sign([0u8; 1])),
        }
    }

    #[test]
    fn coalesced_local_production_drains_every_ready_height() {
        let mut pending = PendingVotes::new();
        pending.entry(100).or_default().insert(att(1), vote_at(100));
        pending.entry(110).or_default().insert(att(1), vote_at(110));
        pending.entry(120).or_default().insert(att(1), vote_at(120));
        pending.entry(130).or_default().insert(att(1), vote_at(130));

        // Simulate watch coalescing: p2p observes only the latest production update (120), while
        // proof data for 100 and 120 is already cached. Height 110 was skipped locally and is
        // stale; 130 is still in the future and must remain buffered.
        let mut drained =
            drain_pending_votes(&mut pending, 120, |height| matches!(height, 100 | 120));
        drained.sort_unstable_by_key(|vote| vote.height);

        assert_eq!(
            drained.iter().map(|vote| vote.height).collect::<Vec<_>>(),
            vec![100, 120]
        );
        assert_eq!(pending.keys().copied().collect::<Vec<_>>(), vec![130]);
    }

    #[test]
    fn outbox_is_bounded_and_drops_oldest_first() {
        let mut outbox = std::collections::VecDeque::new();
        for h in 0..(MAX_OUTBOX as u64 + 2) {
            enqueue_unfinalized(&mut outbox, vote_at(h));
        }
        assert_eq!(outbox.len(), MAX_OUTBOX);
        // The two oldest entries (h=0, h=1) were displaced; the newest survives at the back.
        assert_eq!(outbox.front().map(|v| v.height), Some(2));
        assert_eq!(outbox.back().map(|v| v.height), Some(MAX_OUTBOX as u64 + 1));
    }

    // The CI genesis deadlock: all three chain-4 attestors "successfully" published their genesis
    // vote once, every copy was lost to connection churn, and nothing ever re-sent — quorum could
    // never assemble. The outbox therefore must NOT treat publish success as removal; a vote only
    // leaves via the finalization prune.
    #[test]
    fn a_published_vote_stays_queued_until_finalized() {
        let mut outbox = std::collections::VecDeque::new();
        enqueue_unfinalized(&mut outbox, vote_at(0));
        enqueue_unfinalized(&mut outbox, vote_at(10));

        // Every re-gossip sweep publishes the full backlog and removes nothing.
        for _ in 0..2 {
            let published = republish_outbox(&mut outbox, |_| true);
            assert_eq!(published, 2);
            assert_eq!(outbox.len(), 2, "publish success must not dequeue");
        }

        // Only finalization prunes (mirrors the `latest_finalized_rx` arm in `run`).
        outbox.retain(|vote| vote.height > 0);
        assert_eq!(
            outbox.iter().map(|v| v.height).collect::<Vec<_>>(),
            vec![10]
        );
    }

    // Peerless sweep: stop at the first failure so an empty mesh costs one publish per tick, and
    // report zero published — nothing is lost, everything waits for the next trigger.
    #[test]
    fn republish_stops_at_the_first_failure_and_keeps_everything() {
        let mut outbox = std::collections::VecDeque::new();
        enqueue_unfinalized(&mut outbox, vote_at(0));
        enqueue_unfinalized(&mut outbox, vote_at(10));
        let mut attempts = 0;
        let published = republish_outbox(&mut outbox, |_| {
            attempts += 1;
            false
        });
        assert_eq!((published, attempts), (0, 1));
        assert_eq!(outbox.len(), 2);
    }

    // The admission window is `max(max_catchup, interval)` *blocks* above the finalized height
    // (`max_catchup` is a block-count bound, like the runtime's `MaxCatchup`).
    const INTERVAL: u64 = 30;
    const MAX_CATCHUP: u64 = 500;
    const GENESIS: u64 = 100;

    #[test]
    fn aligned_height_in_window_is_bufferable() {
        // 150 is a multiple of 30, above finalized (120), well within the window.
        assert!(is_bufferable(
            150,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(120),
            GENESIS
        ));
    }

    #[test]
    fn misaligned_height_is_rejected() {
        // 151 is neither genesis nor a multiple of the interval — production never emits there.
        assert!(!is_bufferable(
            151,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(120),
            GENESIS
        ));
    }

    #[test]
    fn genesis_height_is_allowed_even_if_not_interval_aligned() {
        // genesis (100) is not a multiple of 30 but is produced once; allow it while still
        // unfinalized.
        assert!(is_bufferable(
            GENESIS,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(90),
            GENESIS
        ));
    }

    #[test]
    fn height_at_or_below_finalized_is_rejected() {
        // Equal to finalized — already attested, nothing to wait for.
        assert!(!is_bufferable(
            120,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(120),
            GENESIS
        ));
        // Below finalized.
        assert!(!is_bufferable(
            90,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(120),
            GENESIS
        ));
    }

    #[test]
    fn window_edge_is_inclusive_but_beyond_is_rejected() {
        // 120 + 500 = 620 is not interval-aligned; the highest aligned height inside the window
        // is 600. One interval later (630) is out of the window.
        assert!(is_bufferable(
            600,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(120),
            GENESIS
        ));
        assert!(!is_bufferable(
            630,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            Some(120),
            GENESIS
        ));
    }

    #[test]
    fn next_target_stays_admissible_when_max_catchup_is_below_interval() {
        // With max_catchup < interval, the window widens to one interval so the next aligned
        // target (150) is still bufferable.
        assert!(is_bufferable(
            150,
            GENESIS,
            INTERVAL,
            10,
            Some(120),
            GENESIS
        ));
        assert!(!is_bufferable(
            180,
            GENESIS,
            INTERVAL,
            10,
            Some(120),
            GENESIS
        ));
    }

    /// Cold-start bootstrap: nothing attested on-chain yet (`finalized = None`) and
    /// `start_height == genesis`. A peer's genesis vote arriving before our own genesis data is
    /// built MUST be bufferable — production gossips it exactly once and a gossipsub `Ignore`
    /// is terminal, so dropping it here can permanently starve genesis quorum on
    /// staggered/parallel cold starts.
    #[test]
    fn genesis_vote_is_bufferable_before_anything_finalized() {
        assert!(is_bufferable(
            GENESIS,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            None,
            GENESIS
        ));
        // Later aligned heights within the window are admissible too...
        assert!(is_bufferable(
            150,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            None,
            GENESIS
        ));
        // ...but below the start floor or beyond the window stays rejected.
        assert!(!is_bufferable(
            60,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            None,
            GENESIS
        ));
        assert!(!is_bufferable(
            630,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            None,
            GENESIS
        ));
    }

    /// Restart mid-chain before the first `BlockAttested` observation: `finalized` is still
    /// `None` but `start_height` reflects the resume point — the floor is inclusive there as
    /// well (production may re-produce at exactly `start_height`).
    #[test]
    fn resume_floor_is_inclusive_while_unobserved() {
        assert!(is_bufferable(
            300,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            None,
            300
        ));
        assert!(!is_bufferable(
            270,
            GENESIS,
            INTERVAL,
            MAX_CATCHUP,
            None,
            300
        ));
    }

    // ---------------------------* vote copies *--------------------------- //

    fn copy_test_vote(attestor: &attestor_primitives::AttestorId) -> attestor_pool::Vote {
        let sk = bls_signatures::PrivateKey::new([1u8; 32]);
        attestor_pool::Vote {
            chain_key: 1,
            height: 100,
            digest: attestor_primitives::Digest::from([0xAA; 32]),
            attestor: attestor.clone(),
            signature_bls: attestor_primitives::bls::WrapEncode(sk.sign([0u8; 1])),
        }
    }

    #[test]
    fn a_pending_vote_from_another_publisher_is_ignored_and_does_not_take_the_slot() {
        use super::{admit_pending_vote, Acceptance, PendingVotes};
        let attestor = attestor_primitives::AttestorId::from_public([7; 32]);
        let (author, other) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let bindings = vec![(attestor.clone(), author)];
        let mut pending = PendingVotes::new();

        // Not Rejected: the copy may be genuine, and Reject would penalize the relaying peer.
        assert!(matches!(
            admit_pending_vote(
                &mut pending,
                8,
                &bindings,
                Some(other),
                copy_test_vote(&attestor)
            ),
            Acceptance::Ignore
        ));
        assert!(pending.get(&100).is_none_or(|slots| slots.is_empty()));

        // The author's own copy is still buffered.
        assert!(matches!(
            admit_pending_vote(
                &mut pending,
                8,
                &bindings,
                Some(author),
                copy_test_vote(&attestor)
            ),
            Acceptance::Ignore
        ));
        assert!(pending[&100].contains_key(&attestor));
    }

    #[test]
    fn a_held_vote_is_relayed_again_only_from_its_attestors_peer() {
        use super::{duplicate_relay, DuplicateRelay};
        let attestor = attestor_primitives::AttestorId::from_public([7; 32]);
        let (author, other) = (libp2p::PeerId::random(), libp2p::PeerId::random());
        let local = attestor_primitives::AttestorId::from_public([9; 32]);
        let bindings = vec![(attestor.clone(), author)];

        // The author re-gossiping an unfinalized vote keeps propagating.
        assert_eq!(
            duplicate_relay(&bindings, &local, &attestor, Some(author)),
            DuplicateRelay::Relay
        );
        // A copy under any other identity, or unauthenticated, does not.
        assert_eq!(
            duplicate_relay(&bindings, &local, &attestor, Some(other)),
            DuplicateRelay::Drop
        );
        assert_eq!(
            duplicate_relay(&bindings, &local, &attestor, None),
            DuplicateRelay::Drop
        );
        // A vote first taken from the pending buffer has no binding yet: its next verified copy
        // binds and keeps propagating.
        assert_eq!(
            duplicate_relay(&[], &local, &attestor, Some(author)),
            DuplicateRelay::RelayAndBind
        );
        assert_eq!(
            duplicate_relay(&[], &local, &attestor, None),
            DuplicateRelay::Drop
        );
        // Copies of our own votes are never relayed, bound or not.
        assert_eq!(
            duplicate_relay(&[], &local, &local, Some(author)),
            DuplicateRelay::Drop
        );
    }

    // ---------------------------* vote screening *--------------------------- //

    use super::{charge_unknown_vote, screen_vote, Screened, UnknownVoteBudget};
    use super::{UNKNOWN_VOTE_BURST, UNKNOWN_VOTE_REFILL_PER_SEC};
    use parity_scale_codec::Encode as _;

    fn signer() -> bls_signatures::PrivateKey {
        bls_signatures::PrivateKey::new([1u8; 32])
    }

    #[test]
    fn a_known_attestors_vote_decodes_in_full() {
        let vote = vote_at(100);
        let bytes = vote.encode();
        let pubkey = signer().public_key();
        match screen_vote(&bytes, 1, |a| (*a == att(1)).then_some(pubkey)) {
            Screened::Known(decoded, key) => {
                assert_eq!(decoded.encode(), bytes);
                assert_eq!(key, pubkey);
            }
            _ => panic!("expected Known"),
        }
    }

    #[test]
    fn an_unknown_attestors_vote_never_reaches_the_signature() {
        // Bytes that are not a G2 point: decoding the signature would fail, so an `Ignore`
        // verdict proves the signature was never decoded.
        let mut bytes = vote_at(100).encode();
        let sig_start = bytes.len() - 96;
        bytes[sig_start..].fill(0xFF);
        match screen_vote(&bytes, 1, |_| None) {
            Screened::UnknownAttestor { attestor, height } => {
                assert_eq!(attestor, att(1));
                assert_eq!(height, 100);
            }
            _ => panic!("expected UnknownAttestor"),
        }
        // The same bytes from a known attestor are malformed gossip.
        let pubkey = signer().public_key();
        assert!(matches!(
            screen_vote(&bytes, 1, |_| Some(pubkey)),
            Screened::Malformed
        ));
    }

    #[test]
    fn wrong_chain_truncated_and_padded_votes_are_screened_out() {
        let bytes = vote_at(100).encode();
        let pubkey = signer().public_key();
        assert!(matches!(
            screen_vote(&bytes, 2, |_| Some(pubkey)),
            Screened::WrongChain(1)
        ));
        assert!(matches!(
            screen_vote(&bytes[..10], 1, |_| Some(pubkey)),
            Screened::Malformed
        ));
        let mut padded = bytes.clone();
        padded.push(0);
        assert!(matches!(
            screen_vote(&padded, 1, |_| Some(pubkey)),
            Screened::Malformed
        ));
    }

    #[test]
    fn the_unknown_vote_budget_allows_a_burst_then_refills() {
        let peer = libp2p::PeerId::random();
        let other = libp2p::PeerId::random();
        let t0 = std::time::Instant::now();
        let mut budget = UnknownVoteBudget::default();
        for _ in 0..UNKNOWN_VOTE_BURST as usize {
            assert!(budget.spend(peer, t0));
        }
        assert!(!budget.spend(peer, t0));
        // Budgets are per peer.
        assert!(budget.spend(other, t0));
        // One token back after 1/rate seconds.
        let later = t0 + std::time::Duration::from_secs_f64(1.0 / UNKNOWN_VOTE_REFILL_PER_SEC);
        assert!(budget.spend(peer, later));
        assert!(!budget.spend(peer, later));
    }

    #[test]
    fn honest_relay_traffic_stays_within_the_unknown_vote_budget() {
        // While our key store trails an election, a relay forwards one verified vote per new
        // attestor per height. A whole 100-member committee unknown to us at 5 s heights stays
        // inside the budget indefinitely, and so does a 25-member one at 1 s heights.
        let t0 = std::time::Instant::now();
        let mut budget = UnknownVoteBudget::default();
        for (interval, members) in [(5u64, 100), (1, 25)] {
            let peer = libp2p::PeerId::random();
            for height in 0..200u64 {
                let at = t0 + std::time::Duration::from_secs(interval * height);
                for _ in 0..members {
                    assert!(
                        budget.spend(peer, at),
                        "{members} @ {interval}s, height {height}"
                    );
                }
            }
        }
    }

    #[tokio::test]
    async fn a_flooding_unreserved_peer_is_evicted_but_a_reserved_peer_is_not() {
        let mut swarm = swarm();
        let flooder = libp2p::PeerId::random();
        let member = libp2p::PeerId::random();
        let addr: libp2p::Multiaddr = "/ip4/10.0.0.1/tcp/1".parse().unwrap();
        swarm
            .behaviour_mut()
            .kad
            .add_address(&flooder, addr.clone());
        swarm.behaviour_mut().kad.add_address(&member, addr);
        swarm.behaviour_mut().admission.reserve(member);

        let t0 = std::time::Instant::now();
        let mut budget = UnknownVoteBudget::default();
        let mut evicted = 0;
        for _ in 0..(UNKNOWN_VOTE_BURST as usize * 2) {
            assert!(!charge_unknown_vote(&mut swarm, &mut budget, member, t0));
            if charge_unknown_vote(&mut swarm, &mut budget, flooder, t0) {
                evicted += 1;
            }
        }
        assert_eq!(
            evicted, 1,
            "queued messages after an eviction are not a second eviction"
        );

        // A reconnect does not buy a new burst: once the grace for queued messages has passed,
        // the flooder's next vote over budget evicts it again (the refill since then is spent
        // first).
        let later = t0 + super::EVICTION_GRACE;
        let again = (0..UNKNOWN_VOTE_BURST as usize)
            .filter(|_| charge_unknown_vote(&mut swarm, &mut budget, flooder, later))
            .count();
        assert_eq!(again, 1);
        assert!(routing_addrs_of(&mut swarm, &flooder).is_empty());
        assert!(!routing_addrs_of(&mut swarm, &member).is_empty());
        assert!(swarm.behaviour().admission.is_reserved(&member));
    }
}
