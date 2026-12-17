//! Inbound connection admission that keeps capacity for known committee peers.
//!
//! Inbound capacity is split: *reserved* peers (configured boot/trusted committee peers and peers
//! bound to a BLS-verified attestor vote) are admitted by this behaviour, while every other peer
//! shares a pool of [`MAX_UNRESERVED_INCOMING`] connections. This complements
//! [`connection_limits`], which applies one cap to every peer.
//!
//! [`connection_limits`]: libp2p::connection_limits

use std::{
    collections::{HashMap, HashSet},
    task::{Context, Poll},
};

use libp2p::{
    core::{transport::PortUse, Endpoint},
    multiaddr::Protocol,
    swarm::{
        behaviour::{ConnectionClosed, ConnectionEstablished, ListenFailure},
        dummy, ConnectionDenied, ConnectionId, FromSwarm, NetworkBehaviour, THandler,
        THandlerInEvent, THandlerOutEvent, ToSwarm,
    },
    Multiaddr, PeerId,
};

/// Inbound connections from non-reserved peers share this many slots.
pub(crate) const MAX_UNRESERVED_INCOMING: usize = 64;

/// Inbound connections from one IP that may be in setup (accepted, not yet established) at once.
/// Each holds a file descriptor until its handshake completes or times out. Counted per IP, not
/// globally, so one source cannot fill a shared limit and keep committee peers out.
pub(crate) const MAX_PENDING_INCOMING_PER_IP: usize = 8;

pub(crate) struct Behaviour {
    max_unreserved_incoming: usize,
    reserved: HashSet<PeerId>,
    /// Configured boot/trusted peers: reserved for the node's lifetime, never unreserved.
    pinned: HashSet<PeerId>,
    /// Manual rollout fallback, replaced when finalized registration becomes mandatory.
    configured: HashSet<PeerId>,
    /// Finalized on-chain committee identities; replaced atomically on membership/rotation.
    committee: HashSet<PeerId>,
    /// Established inbound connections. Whether one counts against the shared pool is decided
    /// at admission time, so reserving or unreserving a peer moves its live connections too.
    incoming: HashMap<ConnectionId, PeerId>,
    /// Inbound connections still in setup, by the IP they came from.
    pending: HashMap<ConnectionId, std::net::IpAddr>,
    /// Number of entries in `pending` per IP; an IP is removed when its count reaches 0.
    pending_per_ip: HashMap<std::net::IpAddr, usize>,
}

/// The source a pending inbound connection is counted against: the IP at the start of `addr`.
/// An IPv4-mapped IPv6 address counts as its IPv4 address, and any other IPv6 address as its /64,
/// since a single host commonly holds a whole /64.
fn remote_ip(addr: &Multiaddr) -> Option<std::net::IpAddr> {
    match addr.iter().next() {
        Some(Protocol::Ip4(ip)) => Some(ip.into()),
        Some(Protocol::Ip6(ip)) => Some(match ip.to_ipv4_mapped() {
            Some(v4) => v4.into(),
            None => std::net::Ipv6Addr::from(u128::from(ip) & !((1u128 << 64) - 1)).into(),
        }),
        _ => None,
    }
}

impl Behaviour {
    pub(crate) fn new(max_unreserved_incoming: usize) -> Self {
        Self {
            max_unreserved_incoming,
            reserved: HashSet::new(),
            pinned: HashSet::new(),
            configured: HashSet::new(),
            committee: HashSet::new(),
            incoming: HashMap::new(),
            pending: HashMap::new(),
            pending_per_ip: HashMap::new(),
        }
    }

    /// Count a new inbound connection in setup, refusing it when its IP is at the limit.
    fn admit_pending(
        &mut self,
        connection_id: ConnectionId,
        remote_addr: &Multiaddr,
    ) -> Result<(), ConnectionDenied> {
        let Some(ip) = remote_ip(remote_addr) else {
            return Ok(());
        };
        let count = self.pending_per_ip.entry(ip).or_insert(0);
        if *count >= MAX_PENDING_INCOMING_PER_IP {
            return Err(ConnectionDenied::new(PendingPerIpExceeded {
                limit: MAX_PENDING_INCOMING_PER_IP,
            }));
        }
        *count += 1;
        self.pending.insert(connection_id, ip);
        Ok(())
    }

    /// Stop counting `connection_id` as in setup: it was established or it failed.
    fn release_pending(&mut self, connection_id: &ConnectionId) {
        let Some(ip) = self.pending.remove(connection_id) else {
            return;
        };
        if let std::collections::hash_map::Entry::Occupied(mut count) =
            self.pending_per_ip.entry(ip)
        {
            *count.get_mut() -= 1;
            if *count.get() == 0 {
                count.remove();
            }
        }
    }

    /// Always admit `peer`; its existing connections stop counting against the shared pool.
    pub(crate) fn reserve(&mut self, peer: PeerId) {
        self.reserved.insert(peer);
    }

    /// Always admit `peer` for the node's lifetime; [`Self::unreserve`] leaves it reserved.
    pub(crate) fn pin(&mut self, peer: PeerId) {
        self.pinned.insert(peer);
        self.reserve(peer);
    }

    /// Release a learned vote binding, leaving independently configured/finalized trust intact.
    /// Membership eviction uses [`Self::revoke`] to clear those sources too.
    pub(crate) fn unreserve(&mut self, peer: &PeerId) {
        if !self.pinned.contains(peer) {
            self.reserved.remove(peer);
        }
    }

    /// Revoke a deactivated member's reservations from every dynamic source. Explicit boot
    /// trust remains independent of committee membership.
    pub(crate) fn revoke(&mut self, peer: &PeerId) {
        self.unreserve(peer);
        self.configured.remove(peer);
        self.committee.remove(peer);
    }

    pub(crate) fn set_configured_peers(&mut self, peers: impl IntoIterator<Item = PeerId>) {
        self.configured = peers.into_iter().collect();
    }

    pub(crate) fn set_committee_peers(
        &mut self,
        peers: impl IntoIterator<Item = PeerId>,
        registration_required: bool,
    ) {
        self.committee = peers.into_iter().collect();
        if registration_required {
            self.configured.clear();
            self.reserved.retain(|peer| self.pinned.contains(peer));
        }
    }

    pub(crate) fn set_learned_peers(&mut self, peers: impl IntoIterator<Item = PeerId>) {
        self.reserved = self.pinned.iter().copied().chain(peers).collect();
    }

    pub(crate) fn is_reserved(&self, peer: &PeerId) -> bool {
        self.reserved.contains(peer)
            || self.configured.contains(peer)
            || self.committee.contains(peer)
    }

    pub(crate) fn reserved_peers(&self) -> HashSet<PeerId> {
        self.reserved
            .iter()
            .chain(&self.configured)
            .chain(&self.committee)
            .copied()
            .collect()
    }

    fn unreserved_incoming(&self) -> usize {
        self.incoming
            .values()
            .filter(|p| !self.is_reserved(p))
            .count()
    }

    fn admit(&self, peer: &PeerId) -> Result<(), ConnectionDenied> {
        if self.is_reserved(peer) || self.unreserved_incoming() < self.max_unreserved_incoming {
            Ok(())
        } else {
            Err(ConnectionDenied::new(UnreservedCapacityExceeded {
                limit: self.max_unreserved_incoming,
            }))
        }
    }
}

#[derive(Debug)]
struct UnreservedCapacityExceeded {
    limit: usize,
}

impl std::fmt::Display for UnreservedCapacityExceeded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "inbound capacity for unreserved peers reached ({})",
            self.limit
        )
    }
}

impl std::error::Error for UnreservedCapacityExceeded {}

#[derive(Debug)]
struct PendingPerIpExceeded {
    limit: usize,
}

impl std::fmt::Display for PendingPerIpExceeded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "limit of inbound connections in setup from this IP reached ({})",
            self.limit
        )
    }
}

impl std::error::Error for PendingPerIpExceeded {}

impl NetworkBehaviour for Behaviour {
    type ConnectionHandler = dummy::ConnectionHandler;
    type ToSwarm = std::convert::Infallible;

    fn handle_pending_inbound_connection(
        &mut self,
        connection_id: ConnectionId,
        _local_addr: &Multiaddr,
        remote_addr: &Multiaddr,
    ) -> Result<(), ConnectionDenied> {
        self.admit_pending(connection_id, remote_addr)
    }

    fn handle_established_inbound_connection(
        &mut self,
        _connection_id: ConnectionId,
        peer: PeerId,
        _local_addr: &Multiaddr,
        _remote_addr: &Multiaddr,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.admit(&peer)?;
        Ok(dummy::ConnectionHandler)
    }

    fn handle_established_outbound_connection(
        &mut self,
        _connection_id: ConnectionId,
        _peer: PeerId,
        _addr: &Multiaddr,
        _role_override: Endpoint,
        _port_use: PortUse,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        Ok(dummy::ConnectionHandler)
    }

    fn on_swarm_event(&mut self, event: FromSwarm) {
        match event {
            FromSwarm::ConnectionEstablished(ConnectionEstablished {
                peer_id,
                connection_id,
                endpoint,
                ..
            }) => {
                self.release_pending(&connection_id);
                if endpoint.is_listener() {
                    self.incoming.insert(connection_id, peer_id);
                }
            }
            FromSwarm::ListenFailure(ListenFailure { connection_id, .. }) => {
                self.release_pending(&connection_id);
            }
            FromSwarm::ConnectionClosed(ConnectionClosed { connection_id, .. }) => {
                self.release_pending(&connection_id);
                self.incoming.remove(&connection_id);
            }
            _ => {}
        }
    }

    fn on_connection_handler_event(
        &mut self,
        _peer_id: PeerId,
        _connection_id: ConnectionId,
        event: THandlerOutEvent<Self>,
    ) {
        match event {}
    }

    fn poll(&mut self, _: &mut Context<'_>) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::registry;
    use super::*;

    fn addr(s: &str) -> Multiaddr {
        s.parse().unwrap()
    }

    #[test]
    fn connections_in_setup_are_capped_per_ip() {
        let mut behaviour = Behaviour::new(MAX_UNRESERVED_INCOMING);
        let from_a = addr("/ip4/203.0.113.1/tcp/40000");
        for i in 0..MAX_PENDING_INCOMING_PER_IP {
            assert!(behaviour
                .admit_pending(ConnectionId::new_unchecked(i), &from_a)
                .is_ok());
        }
        let over = ConnectionId::new_unchecked(MAX_PENDING_INCOMING_PER_IP);
        assert!(behaviour.admit_pending(over, &from_a).is_err());
        // Another IP is unaffected.
        assert!(behaviour
            .admit_pending(
                ConnectionId::new_unchecked(1000),
                &addr("/ip6/2001:db8::1/tcp/40000")
            )
            .is_ok());
    }

    #[test]
    fn ipv6_sources_are_counted_per_slash_64_and_mapped_ipv4_as_ipv4() {
        let ip = |s: &str| remote_ip(&addr(s)).unwrap();
        assert_eq!(
            ip("/ip6/2001:db8:1:2:aaaa::1/tcp/1"),
            ip("/ip6/2001:db8:1:2:bbbb::2/tcp/1")
        );
        assert_ne!(
            ip("/ip6/2001:db8:1:2::1/tcp/1"),
            ip("/ip6/2001:db8:1:3::1/tcp/1")
        );
        assert_eq!(
            ip("/ip6/::ffff:203.0.113.1/tcp/1"),
            ip("/ip4/203.0.113.1/tcp/1")
        );
    }

    #[test]
    fn swarm_events_release_pending_slots() {
        let mut behaviour = Behaviour::new(MAX_UNRESERVED_INCOMING);
        let local = addr("/ip4/10.0.0.1/tcp/9000");
        let from_a = addr("/ip4/203.0.113.1/tcp/40000");
        let id = ConnectionId::new_unchecked;
        for i in 0..MAX_PENDING_INCOMING_PER_IP {
            behaviour
                .handle_pending_inbound_connection(id(i), &local, &from_a)
                .unwrap();
        }
        assert!(behaviour
            .handle_pending_inbound_connection(id(100), &local, &from_a)
            .is_err());

        // A failed setup and an established connection each free a slot.
        behaviour.on_swarm_event(FromSwarm::ListenFailure(ListenFailure {
            local_addr: &local,
            send_back_addr: &from_a,
            error: &libp2p::swarm::ListenError::Aborted,
            connection_id: id(0),
            peer_id: None,
        }));
        let endpoint = libp2p::core::ConnectedPoint::Listener {
            local_addr: local.clone(),
            send_back_addr: from_a.clone(),
        };
        behaviour.on_swarm_event(FromSwarm::ConnectionEstablished(ConnectionEstablished {
            peer_id: PeerId::random(),
            connection_id: id(1),
            endpoint: &endpoint,
            failed_addresses: &[],
            other_established: 0,
        }));
        for i in 101..103 {
            assert!(behaviour
                .handle_pending_inbound_connection(id(i), &local, &from_a)
                .is_ok());
        }
        assert!(behaviour
            .handle_pending_inbound_connection(id(103), &local, &from_a)
            .is_err());
    }

    #[test]
    fn finished_setups_release_their_slot() {
        let mut behaviour = Behaviour::new(MAX_UNRESERVED_INCOMING);
        let from_a = addr("/ip4/203.0.113.1/tcp/40000");
        for i in 0..MAX_PENDING_INCOMING_PER_IP {
            behaviour
                .admit_pending(ConnectionId::new_unchecked(i), &from_a)
                .unwrap();
        }
        // One established, one failed: two slots free again.
        behaviour.release_pending(&ConnectionId::new_unchecked(0));
        behaviour.release_pending(&ConnectionId::new_unchecked(1));
        behaviour.release_pending(&ConnectionId::new_unchecked(1));
        for i in 100..102 {
            assert!(behaviour
                .admit_pending(ConnectionId::new_unchecked(i), &from_a)
                .is_ok());
        }
        assert!(behaviour
            .admit_pending(ConnectionId::new_unchecked(102), &from_a)
            .is_err());

        for i in (2..MAX_PENDING_INCOMING_PER_IP).chain(100..102) {
            behaviour.release_pending(&ConnectionId::new_unchecked(i));
        }
        assert!(behaviour.pending.is_empty());
        assert!(
            behaviour.pending_per_ip.is_empty(),
            "no IP entries left behind"
        );
    }

    #[test]
    fn finalized_committee_connects_before_any_vote_even_with_a_full_unknown_pool() {
        let mut behaviour = Behaviour::new(MAX_UNRESERVED_INCOMING);
        fill(&mut behaviour, MAX_UNRESERVED_INCOMING);
        let member = PeerId::random();
        behaviour.set_committee_peers([member], true);
        super::super::configure_bootstrap_admission(
            &mut behaviour,
            &HashSet::new(),
            &[],
            PeerId::random(),
            false,
            true,
            &registry(
                true,
                vec![(
                    attestor_primitives::AttestorId::from_public([1; 32]),
                    Some(member),
                )],
            ),
        )
        .unwrap();
        assert!(behaviour.admit(&member).is_ok());
        assert!(behaviour.admit(&PeerId::random()).is_err());
    }

    #[test]
    fn finalized_rotation_and_chill_revoke_old_reservations() {
        let mut behaviour = Behaviour::new(1);
        fill(&mut behaviour, 1);
        let old = PeerId::random();
        let new = PeerId::random();
        behaviour.set_committee_peers([old], true);
        assert!(behaviour.admit(&old).is_ok());
        behaviour.set_committee_peers([new], true);
        assert!(behaviour.admit(&old).is_err());
        assert!(behaviour.admit(&new).is_ok());
        behaviour.set_committee_peers([], true);
        assert!(behaviour.admit(&new).is_err());
    }

    #[test]
    fn enforcement_replaces_manual_and_learned_fallback_but_keeps_boot_peers() {
        let mut behaviour = Behaviour::new(0);
        let (boot, configured, learned) = (PeerId::random(), PeerId::random(), PeerId::random());
        behaviour.pin(boot);
        behaviour.set_configured_peers([configured]);
        behaviour.reserve(learned);
        behaviour.set_committee_peers([], true);
        assert!(behaviour.admit(&boot).is_ok());
        assert!(behaviour.admit(&configured).is_err());
        assert!(behaviour.admit(&learned).is_err());
    }

    #[test]
    fn seed_reserves_configured_member_before_its_first_vote() {
        let mut behaviour = Behaviour::new(MAX_UNRESERVED_INCOMING);
        fill(&mut behaviour, MAX_UNRESERVED_INCOMING);
        let member = PeerId::random();
        let address: Multiaddr = "/ip4/127.0.0.1/tcp/9000".parse().unwrap();

        // No boot peers or learned vote bindings: exercise the seed's actual startup setup.
        super::super::configure_bootstrap_admission(
            &mut behaviour,
            &HashSet::new(),
            &[member],
            PeerId::random(),
            false,
            true,
            &registry(false, vec![]),
        )
        .unwrap();

        assert!(behaviour
            .handle_established_inbound_connection(
                ConnectionId::new_unchecked(rand_id()),
                member,
                &address,
                &address,
            )
            .is_ok());
        assert!(behaviour.admit(&PeerId::random()).is_err());
        assert_eq!(behaviour.unreserved_incoming(), MAX_UNRESERVED_INCOMING);

        // Changing a learned binding does not erase configured trust.
        behaviour.unreserve(&member);
        assert!(behaviour.admit(&member).is_ok());
    }

    #[test]
    fn revocation_clears_all_dynamic_reservations_and_recounts_live_connections() {
        let mut behaviour = Behaviour::new(1);
        let member = PeerId::random();
        behaviour.reserve(member);
        behaviour.set_configured_peers([member]);
        behaviour.set_committee_peers([member], false);
        behaviour
            .incoming
            .insert(ConnectionId::new_unchecked(rand_id()), member);
        assert_eq!(behaviour.unreserved_incoming(), 0);
        behaviour.revoke(&member);
        assert!(!behaviour.is_reserved(&member));
        assert_eq!(behaviour.unreserved_incoming(), 1);
        assert!(behaviour.admit(&member).is_err());
    }

    #[test]
    fn revocation_preserves_explicit_boot_trust() {
        let mut behaviour = Behaviour::new(0);
        let boot = PeerId::random();
        behaviour.pin(boot);
        behaviour.set_configured_peers([boot]);
        behaviour.set_committee_peers([boot], false);
        behaviour.revoke(&boot);
        assert!(behaviour.admit(&boot).is_ok());
    }

    #[test]
    fn public_seed_without_trusted_remote_peers_is_rejected() {
        let local = PeerId::random();
        // Neither mDNS nor pinning our own identity provides trusted inbound access.
        for enable_mdns in [false, true] {
            for reserved in [vec![], vec![local]] {
                let error = super::super::configure_bootstrap_admission(
                    &mut Behaviour::new(2),
                    &HashSet::new(),
                    &reserved,
                    local,
                    enable_mdns,
                    true,
                    &registry(false, vec![]),
                )
                .unwrap_err();
                assert!(error.to_string().contains("reserved-peers"));
            }
        }
    }

    #[test]
    fn configured_boot_peer_provides_a_trusted_bootstrap_route() {
        let mut behaviour = Behaviour::new(2);
        fill(&mut behaviour, 2);
        let boot = PeerId::random();
        super::super::configure_bootstrap_admission(
            &mut behaviour,
            &HashSet::from([boot]),
            &[],
            PeerId::random(),
            false,
            true,
            &registry(false, vec![]),
        )
        .unwrap();
        assert!(behaviour.admit(&boot).is_ok());
        assert!(behaviour.admit(&PeerId::random()).is_err());
    }

    #[test]
    fn own_boot_peer_does_not_make_a_public_seed_safe() {
        let local = PeerId::random();
        assert!(super::super::configure_bootstrap_admission(
            &mut Behaviour::new(2),
            &HashSet::from([local]),
            &[],
            local,
            false,
            true,
            &registry(false, vec![]),
        )
        .is_err());
    }

    #[test]
    fn reserved_peer_ids_do_not_replace_discovery_for_a_non_seed() {
        assert!(super::super::configure_bootstrap_admission(
            &mut Behaviour::new(2),
            &HashSet::new(),
            &[PeerId::random()],
            PeerId::random(),
            false,
            false,
            &registry(false, vec![]),
        )
        .is_err());
    }

    #[test]
    fn local_mdns_network_still_bootstraps_without_configured_peers() {
        assert!(super::super::configure_bootstrap_admission(
            &mut Behaviour::new(2),
            &HashSet::new(),
            &[],
            PeerId::random(),
            true,
            false,
            &registry(false, vec![]),
        )
        .is_ok());
    }

    fn fill(behaviour: &mut Behaviour, n: usize) {
        for _ in 0..n {
            behaviour
                .incoming
                .insert(ConnectionId::new_unchecked(rand_id()), PeerId::random());
        }
    }

    fn rand_id() -> usize {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    #[test]
    fn unreserved_peers_share_a_bounded_pool() {
        let mut behaviour = Behaviour::new(2);
        assert!(behaviour.admit(&PeerId::random()).is_ok());
        fill(&mut behaviour, 2);
        assert!(behaviour.admit(&PeerId::random()).is_err());
    }

    #[test]
    fn reserved_peers_are_admitted_when_the_pool_is_full() {
        let mut behaviour = Behaviour::new(2);
        fill(&mut behaviour, 2);
        let member = PeerId::random();
        behaviour.reserve(member);
        assert!(behaviour.admit(&member).is_ok());

        behaviour.unreserve(&member);
        assert!(behaviour.admit(&member).is_err());
    }

    #[test]
    fn unreserving_a_peer_returns_its_connections_to_the_pool() {
        let mut behaviour = Behaviour::new(1);
        let member = PeerId::random();
        behaviour.reserve(member);
        behaviour
            .incoming
            .insert(ConnectionId::new_unchecked(rand_id()), member);
        assert!(behaviour.admit(&PeerId::random()).is_ok());

        behaviour.unreserve(&member);
        assert!(behaviour.admit(&PeerId::random()).is_err());
    }

    #[test]
    fn pinned_peers_stay_reserved_after_unreserve() {
        let mut behaviour = Behaviour::new(2);
        fill(&mut behaviour, 2);
        let boot = PeerId::random();
        behaviour.pin(boot);

        behaviour.unreserve(&boot);
        assert!(behaviour.admit(&boot).is_ok());
    }

    #[test]
    fn reserving_a_peer_frees_its_unreserved_slots() {
        let mut behaviour = Behaviour::new(1);
        let member = PeerId::random();
        behaviour
            .incoming
            .insert(ConnectionId::new_unchecked(rand_id()), member);
        assert!(behaviour.admit(&PeerId::random()).is_err());

        behaviour.reserve(member);
        assert!(behaviour.admit(&PeerId::random()).is_ok());
    }
}
