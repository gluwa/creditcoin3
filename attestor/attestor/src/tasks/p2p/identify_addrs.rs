//! Which listen addresses from a peer's identify message go into the Kademlia routing table.
//!
//! The routing table keeps every address it is given for a peer, so the attestor only passes on
//! addresses another attestor could dial, and only up to [`MAX_ADDRS_PER_PEER`] per peer.

use libp2p::{multiaddr::Protocol, Multiaddr};

/// Most addresses the routing table holds for one peer through identify.
pub(crate) const MAX_ADDRS_PER_PEER: usize = 8;

/// Whether `addr` is one another attestor could dial: an IP or DNS host followed by TCP, the
/// only transport attestors listen on. Loopback, unspecified, link-local, broadcast and
/// multicast IPs are refused; private ranges are kept, as attestors in one cluster use them.
pub(crate) fn is_dialable(addr: &Multiaddr) -> bool {
    let mut parts = addr.iter();
    let host_ok = match parts.next() {
        Some(Protocol::Ip4(ip)) => {
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_multicast())
        }
        Some(Protocol::Ip6(ip)) => {
            let link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
            !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || link_local)
        }
        Some(Protocol::Dns(_) | Protocol::Dns4(_) | Protocol::Dns6(_)) => true,
        _ => false,
    };
    host_ok && matches!(parts.next(), Some(Protocol::Tcp(_)))
}

/// The dialable addresses from `listen_addrs`, without duplicates, at most `room` of them.
/// Also returns how many addresses were left out.
pub(crate) fn select(listen_addrs: Vec<Multiaddr>, room: usize) -> (Vec<Multiaddr>, usize) {
    let total = listen_addrs.len();
    let mut kept: Vec<Multiaddr> = Vec::with_capacity(room.min(total));
    for addr in listen_addrs {
        if kept.len() == room {
            break;
        }
        if is_dialable(&addr) && !kept.contains(&addr) {
            kept.push(addr);
        }
    }
    let dropped = total - kept.len();
    (kept, dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ma(s: &str) -> Multiaddr {
        s.parse().expect("valid multiaddr")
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
    fn select_filters_deduplicates_and_caps() {
        let addrs = vec![
            ma("/ip4/127.0.0.1/tcp/1"),
            ma("/ip4/10.0.0.1/tcp/1"),
            ma("/ip4/10.0.0.1/tcp/1"),
            ma("/ip4/10.0.0.2/tcp/1"),
            ma("/ip4/10.0.0.3/tcp/1"),
        ];
        let (kept, dropped) = select(addrs, 2);
        assert_eq!(
            kept,
            vec![ma("/ip4/10.0.0.1/tcp/1"), ma("/ip4/10.0.0.2/tcp/1")]
        );
        assert_eq!(dropped, 3);
    }

    #[test]
    fn select_with_no_room_keeps_nothing() {
        let addrs: Vec<Multiaddr> = (0..500)
            .map(|i| ma(&format!("/ip4/10.1.{}.{}/tcp/30333", i / 250, i % 250)))
            .collect();
        let (kept, dropped) = select(addrs.clone(), 0);
        assert!(kept.is_empty());
        assert_eq!(dropped, 500);

        let (kept, dropped) = select(addrs, MAX_ADDRS_PER_PEER);
        assert_eq!(kept.len(), MAX_ADDRS_PER_PEER);
        assert_eq!(dropped, 500 - MAX_ADDRS_PER_PEER);
    }
}
