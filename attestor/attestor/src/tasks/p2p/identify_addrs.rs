//! Which listen addresses from a peer's identify message go into the Kademlia routing table.
//!
//! The routing table keeps every address it is given for a peer, so the attestor only passes on
//! addresses another attestor could dial, and only up to [`MAX_ADDRS_PER_PEER`] per peer.

use libp2p::{multiaddr::Protocol, Multiaddr, PeerId};

/// Most addresses the routing table holds for one peer through identify.
pub(crate) const MAX_ADDRS_PER_PEER: usize = 8;

/// Whether `addr` is one another attestor could dial: an IP or DNS host, then TCP (the only
/// transport attestors listen on), then at most a `/p2p/<peer id>` suffix. Loopback,
/// unspecified, link-local, broadcast and multicast IPs are refused, also as IPv4-mapped IPv6;
/// private ranges are kept, as attestors in one cluster use them.
pub(crate) fn is_dialable(addr: &Multiaddr) -> bool {
    let mut parts = addr.iter();
    let host_ok = match parts.next() {
        Some(Protocol::Ip4(ip)) => is_dialable_v4(ip),
        Some(Protocol::Ip6(ip)) => match ip.to_ipv4_mapped() {
            Some(v4) => is_dialable_v4(v4),
            None => {
                let link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
                !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || link_local)
            }
        },
        Some(Protocol::Dns(_) | Protocol::Dns4(_) | Protocol::Dns6(_)) => true,
        _ => false,
    };
    host_ok
        && matches!(parts.next(), Some(Protocol::Tcp(_)))
        && matches!(parts.next(), None | Some(Protocol::P2p(_)))
        && parts.next().is_none()
}

fn is_dialable_v4(ip: std::net::Ipv4Addr) -> bool {
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast())
}

/// `addr` without a trailing `/p2p/<peer id>`. Kademlia stores addresses with that suffix while
/// identify usually sends them without it, so addresses are compared in this form.
fn without_peer_id(addr: &Multiaddr) -> Multiaddr {
    let mut addr = addr.clone();
    if matches!(addr.iter().last(), Some(Protocol::P2p(_))) {
        addr.pop();
    }
    addr
}

/// Whether `addr` has no `/p2p` suffix or one naming `peer`.
fn names_peer_or_none(addr: &Multiaddr, peer: &PeerId) -> bool {
    match addr.iter().last() {
        Some(Protocol::P2p(id)) => id == *peer,
        _ => true,
    }
}

/// The dialable addresses for `peer` from `listen_addrs` that are not already in `known`, without
/// duplicates, so that `known` plus the result holds at most [`MAX_ADDRS_PER_PEER`] addresses.
/// Addresses whose `/p2p` suffix names another peer are dropped; the rest are compared
/// without the suffix. Also returns how many addresses were left
/// out, not counting those already known.
pub(crate) fn select(
    peer: &PeerId,
    listen_addrs: Vec<Multiaddr>,
    known: &[Multiaddr],
) -> (Vec<Multiaddr>, usize) {
    let room = MAX_ADDRS_PER_PEER.saturating_sub(known.len());
    let mut seen: Vec<Multiaddr> = known.iter().map(without_peer_id).collect();
    let mut kept: Vec<Multiaddr> = Vec::new();
    let mut dropped = 0;
    for addr in listen_addrs {
        // An address naming another peer cannot reach this one; it must not count as known.
        if !names_peer_or_none(&addr, peer) {
            dropped += 1;
            continue;
        }
        let bare = without_peer_id(&addr);
        if seen.contains(&bare) {
            continue;
        }
        if kept.len() < room && is_dialable(&addr) {
            seen.push(bare);
            kept.push(addr);
        } else {
            dropped += 1;
        }
    }
    (kept, dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ma(s: &str) -> Multiaddr {
        s.parse().expect("valid multiaddr")
    }

    const ID: &str = "12D3KooWEyoppNCUx8Yx66oV9fJnriXwCcXwDDUA2kj6vnc6iDEp";

    fn peer() -> PeerId {
        ID.parse().expect("valid peer id")
    }

    #[test]
    fn dialable_addresses_are_kept() {
        for a in [
            "/ip4/10.0.3.7/tcp/30333",
            "/ip4/203.0.113.9/tcp/30333/p2p/12D3KooWEyoppNCUx8Yx66oV9fJnriXwCcXwDDUA2kj6vnc6iDEp",
            "/ip6/2001:db8::1/tcp/30333",
            "/dns4/attestor-0.example.com/tcp/30333",
            "/dns/attestor-1.example.com/tcp/30333",
        ] {
            assert!(is_dialable(&ma(a)), "{a} should be dialable");
        }
    }

    #[test]
    fn undialable_addresses_are_refused() {
        for a in [
            "/ip4/127.0.0.1/tcp/30333",
            "/ip4/0.0.0.0/tcp/30333",
            "/ip4/169.254.1.1/tcp/30333",
            "/ip4/255.255.255.255/tcp/30333",
            "/ip4/224.0.0.1/tcp/30333",
            "/ip6/::1/tcp/30333",
            "/ip6/::/tcp/30333",
            "/ip6/fe80::1/tcp/30333",
            "/ip4/10.0.3.7/udp/30333/quic-v1",
            "/ip4/10.0.3.7",
            "/dnsaddr/bootstrap.example.com",
            "/memory/1234",
        ] {
            assert!(!is_dialable(&ma(a)), "{a} should be refused");
        }
    }

    #[test]
    fn suffixes_other_than_the_peer_id_are_refused() {
        assert!(is_dialable(&ma(
            "/ip4/10.0.3.7/tcp/30333/p2p/12D3KooWEyoppNCUx8Yx66oV9fJnriXwCcXwDDUA2kj6vnc6iDEp"
        )));
        for a in [
            "/ip4/10.0.3.7/tcp/30333/ws",
            "/ip4/10.0.3.7/tcp/30333/tls/ws",
            "/ip4/10.0.3.7/tcp/30333/p2p/12D3KooWEyoppNCUx8Yx66oV9fJnriXwCcXwDDUA2kj6vnc6iDEp/p2p-circuit",
        ] {
            assert!(!is_dialable(&ma(a)), "{a} should be refused");
        }
    }

    #[test]
    fn ipv4_mapped_ipv6_follows_the_ipv4_rules() {
        assert!(is_dialable(&ma("/ip6/::ffff:10.0.3.7/tcp/30333")));
        for a in [
            "/ip6/::ffff:127.0.0.1/tcp/30333",
            "/ip6/::ffff:0.0.0.0/tcp/30333",
            "/ip6/::ffff:169.254.1.1/tcp/30333",
            "/ip6/::ffff:255.255.255.255/tcp/30333",
            "/ip6/::ffff:224.0.0.1/tcp/30333",
        ] {
            assert!(!is_dialable(&ma(a)), "{a} should be refused");
        }
    }

    #[test]
    fn select_filters_deduplicates_and_caps() {
        let known: Vec<Multiaddr> = (1..=6)
            .map(|i| ma(&format!("/ip4/10.0.1.{i}/tcp/1")))
            .collect();
        let addrs = vec![
            ma("/ip4/127.0.0.1/tcp/1"),
            ma("/ip4/10.0.1.1/tcp/1"),
            ma("/ip4/10.0.0.1/tcp/1"),
            ma("/ip4/10.0.0.1/tcp/1"),
            ma("/ip4/10.0.0.2/tcp/1"),
            ma("/ip4/10.0.0.3/tcp/1"),
        ];
        let (kept, dropped) = select(&peer(), addrs, &known);
        assert_eq!(
            kept,
            vec![ma("/ip4/10.0.0.1/tcp/1"), ma("/ip4/10.0.0.2/tcp/1")]
        );
        assert_eq!(dropped, 2, "loopback and the address past the cap");
    }

    #[test]
    fn already_known_addresses_do_not_use_up_room() {
        let known = vec![ma("/ip4/10.0.1.1/tcp/1")];
        let mut addrs = known.clone();
        addrs.push(ma("/ip4/10.0.1.2/tcp/1"));
        let (kept, dropped) = select(&peer(), addrs, &known);
        assert_eq!(kept, vec![ma("/ip4/10.0.1.2/tcp/1")]);
        assert_eq!(dropped, 0);
    }

    #[test]
    fn known_addresses_match_with_or_without_the_peer_id() {
        let id = ID;
        let known = vec![ma(&format!("/ip4/10.0.1.1/tcp/1/p2p/{id}"))];
        let addrs = vec![
            ma("/ip4/10.0.1.1/tcp/1"),
            ma(&format!("/ip4/10.0.1.2/tcp/1/p2p/{id}")),
            ma("/ip4/10.0.1.2/tcp/1"),
        ];
        let (kept, dropped) = select(&peer(), addrs, &known);
        assert_eq!(kept, vec![ma(&format!("/ip4/10.0.1.2/tcp/1/p2p/{id}"))]);
        assert_eq!(dropped, 0);
    }

    #[test]
    fn addresses_naming_another_peer_are_dropped_and_do_not_shadow_the_real_one() {
        let other = PeerId::random();
        let addrs = vec![
            ma(&format!("/ip4/10.0.1.1/tcp/1/p2p/{other}")),
            ma("/ip4/10.0.1.1/tcp/1"),
        ];
        let (kept, dropped) = select(&peer(), addrs, &[]);
        assert_eq!(kept, vec![ma("/ip4/10.0.1.1/tcp/1")]);
        assert_eq!(dropped, 1);
    }

    #[test]
    fn select_with_a_full_peer_keeps_nothing() {
        let addrs: Vec<Multiaddr> = (0..500)
            .map(|i| ma(&format!("/ip4/10.1.{}.{}/tcp/30333", i / 250, i % 250)))
            .collect();
        let (kept, dropped) = select(&peer(), addrs.clone(), &addrs[..MAX_ADDRS_PER_PEER]);
        assert!(kept.is_empty());
        assert_eq!(dropped, 500 - MAX_ADDRS_PER_PEER);

        let (kept, dropped) = select(&peer(), addrs, &[]);
        assert_eq!(kept.len(), MAX_ADDRS_PER_PEER);
        assert_eq!(dropped, 500 - MAX_ADDRS_PER_PEER);
    }
}
