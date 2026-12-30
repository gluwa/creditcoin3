//! `Client::get_block_number_by_tag` and `Maturity::mature_height` against a tiny in-process
//! JSON-RPC server: tags resolve to header numbers, a `null` tag is "not found", and a primary that
//! errors falls through to the fallback provider.
use eth::{BlockTag, Client, Error, Maturity, TaggedBlock};
use serde_json::{json, Value};
use std::{
    io::{BufRead, Read, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

const ZERO32: &str = "0x0000000000000000000000000000000000000000000000000000000000000000";

/// Header-only block JSON for `number`, enough for alloy's `Block` to deserialize. The hash
/// encodes `salt` and `number`, so two mocks with the same salt agree on every block (one canonical
/// chain) and mocks with different salts are on different forks. Block 100 is new, and each block
/// below it is a minute older, so a tag a few blocks down is as old as a real one.
fn header(number: u64, salt: u8) -> Value {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let timestamp = now - 100u64.saturating_sub(number) * 60;
    json!({
        "hash": block_hash(number, salt), "parentHash": ZERO32, "sha3Uncles": ZERO32,
        "miner": "0x0000000000000000000000000000000000000000",
        "stateRoot": ZERO32, "transactionsRoot": ZERO32, "receiptsRoot": ZERO32,
        "logsBloom": format!("0x{}", "00".repeat(256)),
        "difficulty": "0x0", "number": format!("{number:#x}"), "gasLimit": "0x1c9c380",
        "gasUsed": "0x0", "timestamp": format!("{timestamp:#x}"), "extraData": "0x", "mixHash": ZERO32,
        "nonce": "0x0000000000000000", "baseFeePerGas": "0x1",
        "transactions": [], "uncles": []
    })
}

fn block_hash(number: u64, salt: u8) -> String {
    format!("0x{salt:02x}{number:062x}")
}

struct Mock {
    url: String,
    tag_reads: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Mock {
    /// `safe` / `finalized` answer with the given numbers (`None` = JSON `null`); `latest` is 100.
    /// `fail_tags` makes tag lookups return a JSON-RPC error instead.
    fn start(safe: Option<u64>, finalized: Option<u64>, fail_tags: bool) -> Self {
        Self::start_on_fork(safe, finalized, fail_tags, 0)
    }

    /// Answers `eth_chainId` (so the client can be constructed) and then black-holes every other
    /// request: accepts it, reads it, never replies.
    fn start_black_hole() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let thread = thread::spawn(move || {
            let mut held = Vec::new();
            while !done.load(Ordering::SeqCst) {
                let (mut stream, _) = match listener.accept() {
                    Ok(v) => v,
                    Err(_) => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut length = 0;
                loop {
                    line.clear();
                    if reader.read_line(&mut line).is_err() || line == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            length = v.trim().parse::<usize>().unwrap_or(0);
                        }
                    }
                }
                let mut body = vec![0; length];
                if reader.read_exact(&mut body).is_err() {
                    continue;
                }
                let request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                if request["method"].as_str() == Some("eth_chainId") {
                    let out = serde_json::to_vec(
                        &json!({"jsonrpc":"2.0","id":request["id"],"result":"0x539"}),
                    )
                    .unwrap();
                    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len()).unwrap();
                    stream.write_all(&out).unwrap();
                } else {
                    held.push(stream); // never answered
                }
            }
        });
        Self {
            url,
            tag_reads: Arc::new(AtomicUsize::new(0)),
            stop,
            thread: Some(thread),
        }
    }

    /// Like [`Mock::start`], with every block hash salted by `fork` so mocks with different salts
    /// disagree on block identity.
    fn start_on_fork(safe: Option<u64>, finalized: Option<u64>, fail_tags: bool, fork: u8) -> Self {
        Self::start_with(safe, finalized, fail_tags, fork, 100)
    }

    /// Like [`Mock::start_on_fork`], serving no block above `head`: a node that stopped syncing
    /// there.
    fn start_with(
        safe: Option<u64>,
        finalized: Option<u64>,
        fail_tags: bool,
        fork: u8,
        head: u64,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let tag_reads = Arc::new(AtomicUsize::new(0));
        let reads = tag_reads.clone();
        let thread = thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                let (mut stream, _) = match listener.accept() {
                    Ok(v) => v,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(e) => panic!("{e}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut length = 0;
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            length = v.trim().parse::<usize>().unwrap();
                        }
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                let response = match request["method"].as_str().unwrap() {
                    "eth_chainId" => json!({"jsonrpc":"2.0","id":request["id"],"result":"0x539"}),
                    "eth_blockNumber" => {
                        json!({"jsonrpc":"2.0","id":request["id"],"result":format!("{head:#x}")})
                    }
                    "eth_getBlockByNumber" => {
                        let tag = request["params"][0].as_str().unwrap();
                        let numbered =
                            |n: Option<u64>| n.map(|n| header(n, fork)).unwrap_or(Value::Null);
                        let result = match tag {
                            "safe" | "finalized" => {
                                reads.fetch_add(1, Ordering::SeqCst);
                                if fail_tags {
                                    let out = serde_json::to_vec(&json!({"jsonrpc":"2.0","id":request["id"],"error":{"code":-32601,"message":"tag unsupported"}})).unwrap();
                                    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len()).unwrap();
                                    stream.write_all(&out).unwrap();
                                    continue;
                                }
                                if tag == "safe" {
                                    numbered(safe)
                                } else {
                                    numbered(finalized)
                                }
                            }
                            "latest" => header(head, fork),
                            n => {
                                let n =
                                    u64::from_str_radix(n.trim_start_matches("0x"), 16).unwrap();
                                if n > head {
                                    Value::Null
                                } else {
                                    header(n, fork)
                                }
                            }
                        };
                        json!({"jsonrpc":"2.0","id":request["id"],"result":result})
                    }
                    m => panic!("unexpected method {m}"),
                };
                let out = serde_json::to_vec(&response).unwrap();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len()).unwrap();
                stream.write_all(&out).unwrap();
            }
        });
        Self {
            url,
            tag_reads,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.take().unwrap().join().unwrap();
    }
}

#[tokio::test]
async fn tags_resolve_to_header_numbers() {
    let mock = Mock::start(Some(90), Some(70), false);
    let client = Client::new(&mock.url, None).await.unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Safe)
            .await
            .unwrap(),
        90
    );
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Finalized)
            .await
            .unwrap(),
        70
    );
    assert_eq!(mock.tag_reads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn null_tag_is_not_found_and_fixed_lag_needs_no_tag_lookup() {
    let mock = Mock::start(None, None, false);
    let client = Client::new(&mock.url, None).await.unwrap();
    assert!(matches!(
        client.get_block_number_by_tag(BlockTag::Safe).await,
        Err(Error::FailedToGetBlockByTag(BlockTag::Safe))
    ));
    assert!(matches!(
        Maturity::Tag(BlockTag::Finalized)
            .mature_height(&client, 100)
            .await,
        Err(Error::FailedToGetBlockByTag(BlockTag::Finalized))
    ));
    let reads_before = mock.tag_reads.load(Ordering::SeqCst);
    assert_eq!(
        Maturity::FixedLag(20)
            .mature_height(&client, 100)
            .await
            .unwrap(),
        Some(80)
    );
    assert_eq!(
        Maturity::FixedLag(200)
            .mature_height(&client, 100)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        mock.tag_reads.load(Ordering::SeqCst),
        reads_before,
        "fixed lag must not look up a block tag"
    );
}

#[tokio::test]
async fn fixed_lag_ignores_a_head_the_node_does_not_serve() {
    // The node's real head is 100. An inflated head report must not move the bound to
    // `head - lag`, which would release blocks that are not `lag` deep yet.
    let mock = Mock::start(None, None, false);
    let client = Client::new(&mock.url, None).await.unwrap();
    assert!(matches!(
        Maturity::FixedLag(32).mature_height(&client, 1_000).await,
        Err(Error::FailedToGetBlock(1_000))
    ));
    assert!(matches!(
        Maturity::FixedLag(0).mature_height(&client, 101).await,
        Err(Error::FailedToGetBlock(101))
    ));
    // Heads the node serves still advance the bound, including a lower one after the bad report.
    for (head, mature) in [(99, 67), (100, 68)] {
        assert_eq!(
            Maturity::FixedLag(32)
                .mature_height(&client, head)
                .await
                .unwrap(),
            Some(mature)
        );
    }
    assert!(client.serves_block(100).await.unwrap());
    assert!(!client.serves_block(101).await.unwrap());
    assert!(client.block_hash(100).await.unwrap().is_some());
    assert_eq!(client.block_hash(101).await.unwrap(), None);
}

#[tokio::test]
async fn tag_maturity_is_clamped_to_the_observed_head() {
    let mock = Mock::start(Some(95), Some(70), false);
    let client = Client::new(&mock.url, None).await.unwrap();
    // A load-balanced endpoint can report a `safe` block ahead of the head the subscription
    // delivered; maturity never runs ahead of what has been seen.
    assert_eq!(
        Maturity::Tag(BlockTag::Safe)
            .mature_height(&client, 92)
            .await
            .unwrap(),
        Some(92)
    );
    assert_eq!(
        Maturity::Tag(BlockTag::Safe)
            .mature_height(&client, 98)
            .await
            .unwrap(),
        Some(95)
    );
    assert_eq!(
        Maturity::Tag(BlockTag::Finalized)
            .mature_height(&client, 98)
            .await
            .unwrap(),
        Some(70)
    );
}

#[tokio::test]
async fn erroring_primary_falls_through_to_the_fallback_provider() {
    let primary = Mock::start(Some(1), Some(1), true);
    let backup = Mock::start(Some(88), Some(66), false);
    let client = Client::new_with_fallbacks(&primary.url, std::slice::from_ref(&backup.url), None)
        .await
        .unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Safe)
            .await
            .unwrap(),
        88
    );
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Finalized)
            .await
            .unwrap(),
        66
    );
    assert!(backup.tag_reads.load(Ordering::SeqCst) >= 2);
}

/// The primary's answer leads when a fallback's own tag is at or above it: the fallback is asked
/// for the block at the candidate height and confirms it by hash. A primary ahead of every synced
/// fallback is not taken at its word; the highest fallback tag is used. Both providers are asked
/// the tag each time.
#[tokio::test]
async fn the_primary_leads_only_up_to_what_a_fallback_tag_backs() {
    // Fallback ahead of the primary: it confirms the primary's block by hash.
    let primary = Mock::start(Some(88), Some(66), false);
    let ahead = Mock::start(Some(90), Some(70), false);
    let client = Client::new_with_fallbacks(&primary.url, std::slice::from_ref(&ahead.url), None)
        .await
        .unwrap();
    assert_eq!(
        client.get_block_by_tag(BlockTag::Safe).await.unwrap(),
        TaggedBlock {
            number: 88,
            hash: block_hash(88, 0).parse().unwrap(),
        }
    );
    assert_eq!(primary.tag_reads.load(Ordering::SeqCst), 1);
    assert_eq!(ahead.tag_reads.load(Ordering::SeqCst), 1);

    // Fallback that holds the primary's block but reports the tag below it: the block exists, yet
    // nothing but the primary says it carries the tag, so the fallback's answer is used.
    let primary = Mock::start(Some(90), Some(70), false);
    let behind = Mock::start(Some(88), Some(66), false);
    let client = Client::new_with_fallbacks(&primary.url, std::slice::from_ref(&behind.url), None)
        .await
        .unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Finalized)
            .await
            .unwrap(),
        66
    );
}

/// A primary that maps `safe` to `latest` names a block every synced fallback holds, so the hash
/// check alone passes. The fallbacks' own tag answers must bound it; one that backs the primary is
/// enough, so a single fallback with a stuck tag does not hold an honest primary back.
#[tokio::test]
async fn an_over_reporting_primary_is_bounded_by_the_fallbacks_tags() {
    let over_reporting = Mock::start(Some(100), Some(100), false);
    let honest = Mock::start(Some(88), Some(66), false);
    let honest_behind = Mock::start(Some(86), Some(64), false);
    let client = Client::new_with_fallbacks(
        &over_reporting.url,
        &[honest_behind.url.clone(), honest.url.clone()],
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        client.get_block_by_tag(BlockTag::Safe).await.unwrap(),
        TaggedBlock {
            number: 88,
            hash: block_hash(88, 0).parse().unwrap(),
        }
    );

    let primary = Mock::start(Some(90), Some(70), false);
    let stuck_tag = Mock::start(Some(40), Some(20), false);
    let backing = Mock::start(Some(90), Some(70), false);
    let client = Client::new_with_fallbacks(
        &primary.url,
        &[stuck_tag.url.clone(), backing.url.clone()],
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Safe)
            .await
            .unwrap(),
        90
    );
}

/// A block that is only seconds old is the chain head, not a settled block, so a fallback that does
/// not have it yet still bounds the primary.
#[tokio::test]
async fn an_over_reporting_primary_is_bounded_by_a_fallback_without_its_head() {
    let over_reporting = Mock::start(Some(100), Some(100), false);
    let one_block_behind = Mock::start_with(Some(88), Some(66), false, 0, 99);
    let stuck_tag = Mock::start(Some(40), Some(20), false);
    for fallbacks in [
        vec![one_block_behind.url.clone()],
        vec![one_block_behind.url.clone(), stuck_tag.url.clone()],
    ] {
        let client = Client::new_with_fallbacks(&over_reporting.url, &fallbacks, None)
            .await
            .unwrap();
        assert_eq!(
            client
                .get_block_number_by_tag(BlockTag::Safe)
                .await
                .unwrap(),
            88
        );
    }
}

/// When the chain itself is slow to finalize, an honest tag is old too. A synced fallback with such a
/// tag must still bound a primary that reports its head.
#[tokio::test]
async fn an_old_tag_of_a_synced_fallback_still_bounds_an_over_reporting_primary() {
    let over_reporting = Mock::start(Some(100), Some(100), false);
    let one_block_behind = Mock::start_with(Some(30), Some(30), false, 0, 99);
    let client = Client::new_with_fallbacks(
        &over_reporting.url,
        std::slice::from_ref(&one_block_behind.url),
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Finalized)
            .await
            .unwrap(),
        30
    );
}

/// On a chain that finalizes within seconds every tagged block is young, so a fallback that stopped
/// syncing long ago must not count as one that is merely a block behind.
#[tokio::test]
async fn a_long_stopped_fallback_cannot_pin_a_fast_finalizing_chain() {
    let primary = Mock::start(Some(100), Some(100), false);
    let stopped = Mock::start_with(Some(30), Some(30), false, 0, 35);
    let healthy = Mock::start_with(Some(99), Some(99), false, 0, 99);
    for (fallbacks, expected) in [
        (vec![stopped.url.clone()], 100),
        (vec![stopped.url.clone(), healthy.url.clone()], 99),
    ] {
        let client = Client::new_with_fallbacks(&primary.url, &fallbacks, None)
            .await
            .unwrap();
        assert_eq!(
            client
                .get_block_number_by_tag(BlockTag::Finalized)
                .await
                .unwrap(),
            expected
        );
    }
}

/// A fallback that stopped syncing keeps answering the same tag height forever, its block at that
/// height hashes identically to the canonical chain, and it has nothing at the candidate height.
/// It must neither pin the boundary nor veto it.
#[tokio::test]
async fn a_stale_fallback_cannot_pin_maturity() {
    let primary = Mock::start(Some(90), Some(70), false);
    let stale = Mock::start_with(Some(40), Some(20), false, 0, 45);
    let client = Client::new_with_fallbacks(&primary.url, std::slice::from_ref(&stale.url), None)
        .await
        .unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Safe)
            .await
            .unwrap(),
        90,
        "the stale fallback must be skipped, not followed"
    );
    // Without a primary answer the freshest fallback leads, for the same reason.
    let dead_primary = Mock::start(None, None, false);
    let fresh = Mock::start(Some(95), Some(75), false);
    let client = Client::new_with_fallbacks(
        &dead_primary.url,
        &[stale.url.clone(), fresh.url.clone()],
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Safe)
            .await
            .unwrap(),
        95
    );
}

/// A forked primary that sits a step ahead of honest fallbacks: their tags are lower, but they hold
/// the canonical block at the primary's height, and that hash must still be compared. Otherwise a
/// forked primary could set the boundary unchallenged just by being slightly ahead.
#[tokio::test]
async fn a_forked_primary_ahead_of_honest_fallbacks_is_still_challenged() {
    let forked_primary = Mock::start_on_fork(Some(90), Some(70), false, 7);
    let honest = Mock::start_on_fork(Some(88), Some(66), false, 0);
    let client =
        Client::new_with_fallbacks(&forked_primary.url, std::slice::from_ref(&honest.url), None)
            .await
            .unwrap();
    match client.get_block_by_tag(BlockTag::Safe).await {
        Err(Error::BlockTagDisagreement {
            tag,
            number,
            expected,
            actual,
            ..
        }) => {
            assert_eq!((tag, number), (BlockTag::Safe, 90));
            assert_eq!(format!("{expected:?}"), block_hash(90, 7));
            assert_eq!(format!("{actual:?}"), block_hash(90, 0));
        }
        other => panic!("expected the lagging fallback to challenge the primary, got {other:?}"),
    }
}

/// The tip read walks the providers in order, so a black-holed *primary* must fail over to the
/// fallback within the per-call timeout instead of pinning the walk on the transport's deadline.
#[tokio::test]
async fn a_black_holed_primary_fails_the_tip_read_over_to_the_fallback_in_time() {
    let black_hole = Mock::start_black_hole();
    let healthy = Mock::start(Some(90), Some(70), false);
    let client =
        Client::new_with_fallbacks(&black_hole.url, std::slice::from_ref(&healthy.url), None)
            .await
            .unwrap()
            .with_call_timeout(std::time::Duration::from_millis(300));
    let started = std::time::Instant::now();
    assert_eq!(client.get_last_block().await.unwrap(), 100);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "the primary's hang must be cut off by the per-call timeout, took {:?}",
        started.elapsed()
    );
}

/// A provider that accepts the connection and never answers must not hang the lookup, and with it
/// the tip stream that awaits the lookup inline.
#[tokio::test]
async fn a_black_holed_provider_times_out_instead_of_hanging_the_lookup() {
    let primary = Mock::start(Some(90), Some(70), false);
    let black_hole = Mock::start_black_hole();
    let client =
        Client::new_with_fallbacks(&primary.url, std::slice::from_ref(&black_hole.url), None)
            .await
            .unwrap()
            .with_call_timeout(Duration::from_millis(500));
    let started = std::time::Instant::now();
    assert_eq!(
        client
            .get_block_number_by_tag(BlockTag::Safe)
            .await
            .unwrap(),
        90
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "lookup took {:?}; the black hole was awaited past its timeout",
        started.elapsed()
    );
}

/// A provider on another fork does not get a vote and does not lose one either: the lookup
/// refuses to pick a side. The caller retries on the next head.
#[tokio::test]
async fn a_forked_provider_is_a_disagreement_not_a_fallback() {
    // Different heights: the further provider is asked for the candidate height and has a
    // different block there.
    let canonical = Mock::start_on_fork(Some(88), Some(66), false, 0);
    let forked = Mock::start_on_fork(Some(90), Some(70), false, 7);
    let client =
        Client::new_with_fallbacks(&canonical.url, std::slice::from_ref(&forked.url), None)
            .await
            .unwrap();
    match client.get_block_by_tag(BlockTag::Safe).await {
        Err(Error::BlockTagDisagreement {
            tag,
            number,
            expected,
            actual,
            ..
        }) => {
            assert_eq!((tag, number), (BlockTag::Safe, 88));
            assert_eq!(format!("{expected:?}"), block_hash(88, 0));
            assert_eq!(format!("{actual:?}"), block_hash(88, 7));
        }
        other => panic!("expected a disagreement, got {other:?}"),
    }

    // Same height, different hash: no extra read needed, still a disagreement.
    let forked_same_height = Mock::start_on_fork(Some(88), Some(66), false, 7);
    let client = Client::new_with_fallbacks(
        &canonical.url,
        std::slice::from_ref(&forked_same_height.url),
        None,
    )
    .await
    .unwrap();
    assert!(matches!(
        client.get_block_by_tag(BlockTag::Finalized).await,
        Err(Error::BlockTagDisagreement { number: 66, .. })
    ));
}

/// The disagreement surfaces through `Maturity` unchanged, so the streams log and retry on the
/// next head rather than treating it as a dead connection.
#[tokio::test]
async fn maturity_surfaces_a_disagreement_as_an_error_for_this_head() {
    let canonical = Mock::start_on_fork(Some(88), Some(66), false, 0);
    let forked = Mock::start_on_fork(Some(88), Some(66), false, 3);
    let client =
        Client::new_with_fallbacks(&canonical.url, std::slice::from_ref(&forked.url), None)
            .await
            .unwrap();
    assert!(matches!(
        Maturity::Tag(BlockTag::Safe)
            .mature_height(&client, 100)
            .await,
        Err(Error::BlockTagDisagreement { .. })
    ));
}
