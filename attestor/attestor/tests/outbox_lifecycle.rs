//! Regression tests for historical Outbox authorization using the production RPC paths.
use std::sync::{Arc, Mutex};

use alloy::primitives::{address, Address, B256};
use alloy::providers::ProviderBuilder;
use alloy::rpc::types::Log;
use alloy::sol_types::{SolCall, SolEvent, SolValue};
use attestor::tasks::write_ability::{listener, reobservation, resolver};
use axum::{extract::State, routing::post, Json, Router};
use serde_json::{json, Value};
use write_ability::abi::{IChainInfo, IOutbox, IOutboxDiscovery};
use write_ability::envelope::ReobservationRequest;

const A: Address = address!("00000000000000000000000000000000000000aa");
const B: Address = address!("00000000000000000000000000000000000000bb");
const ROGUE: Address = address!("00000000000000000000000000000000000000cc");
const REGISTRY: Address = address!("0000000000000000000000000000000000000011");
const REPLACEMENT: Address = address!("0000000000000000000000000000000000000022");

fn route() -> resolver::ResolvedRoute {
    resolver::ResolvedRoute {
        chain_key: 7,
        destination_chain_key: B256::repeat_byte(7),
        creditcoin_chain_id: 42,
    }
}

fn message(outbox: Address, block: u64, id: u8) -> Log {
    let event = IOutbox::MessagePublished {
        messageId: B256::repeat_byte(id),
        emitterAddress: B256::repeat_byte(4),
        sequence: 1,
        canAck: false,
        payload: vec![id].into(),
    };
    Log {
        inner: alloy::primitives::Log {
            address: outbox,
            data: event.encode_log_data(),
        },
        block_number: Some(block),
        block_hash: Some(B256::repeat_byte(block as u8)),
        transaction_hash: Some(B256::repeat_byte(id)),
        transaction_index: Some(0),
        log_index: Some(0),
        ..Default::default()
    }
}

struct Scenario {
    head: u64,
    logs: Vec<Log>,
    fail_history: bool,
    fail_history_at: Option<u64>,
    log_cap: Option<usize>,
    /// Error text returned when `log_cap` is exceeded.
    cap_message: &'static str,
    /// Any log query whose answer would include a log from this contract is refused as too big.
    oversized_emitter: Option<Address>,
    /// Receipts the provider refuses as too big.
    oversized_receipts: Vec<B256>,
    ignore_log_filter: bool,
    /// Below this block the chain-info getter does not exist yet and reverts, as before #1292.
    discovery_getter_from: u64,
    calls: Vec<Value>,
}

const FRONTIER_CAP: &str = "query returned more than 10000 results";
const TOO_BIG: &str = "Response is too big";

fn too_big(request: &Value) -> Json<Value> {
    Json(json!({"jsonrpc":"2.0","id":request["id"],"error":{"code":-32008,"message":TOO_BIG}}))
}

/// A is registered at 100, removed at 120 and re-registered at 125 in `REGISTRY`. B was registered
/// before the scanned history and stays active in both registries. Governance replaces `REGISTRY`
/// with `REPLACEMENT` at block 130, which registers only B (at 130).
fn active(outbox: Address, block: u64) -> bool {
    outbox == B || (outbox == A && ((100..120).contains(&block) || (125..130).contains(&block)))
}

fn registrations() -> Vec<Log> {
    [
        (REGISTRY, B, 90),
        (REGISTRY, A, 100),
        (REGISTRY, A, 125),
        (REPLACEMENT, B, 130),
    ]
    .into_iter()
    .map(|(registry, outbox, block)| Log {
        inner: alloy::primitives::Log {
            address: registry,
            data: IOutboxDiscovery::OutboxRegistered {
                chainKey: 7,
                outbox,
                registrar: ROGUE,
            }
            .encode_log_data(),
        },
        block_number: Some(block),
        ..Default::default()
    })
    .collect()
}

/// The `address` filter of an `eth_getLogs` request: one address or a list.
fn addresses(filter: &Value) -> Option<Vec<Address>> {
    let address = filter.get("address").filter(|a| !a.is_null())?;
    Some(if address.is_array() {
        serde_json::from_value(address.clone()).unwrap()
    } else {
        vec![serde_json::from_value(address.clone()).unwrap()]
    })
}
struct Rpc {
    state: Arc<Mutex<Scenario>>,
    url: url::Url,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Rpc {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Rpc {
    async fn new(logs: Vec<Log>) -> Self {
        let state = Arc::new(Mutex::new(Scenario {
            head: 140,
            logs,
            fail_history: false,
            fail_history_at: None,
            log_cap: None,
            cap_message: FRONTIER_CAP,
            oversized_emitter: None,
            oversized_receipts: vec![],
            ignore_log_filter: false,
            discovery_getter_from: 0,
            calls: vec![],
        }));
        let app = Router::new()
            .route("/", post(handle))
            .with_state(state.clone());
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", socket.local_addr().unwrap())
            .parse()
            .unwrap();
        let task = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
        Self { state, url, task }
    }
}
fn height(value: &Value) -> u64 {
    u64::from_str_radix(
        value
            .as_str()
            .expect("historical block must be explicit")
            .strip_prefix("0x")
            .unwrap(),
        16,
    )
    .unwrap()
}
async fn handle(
    State(state): State<Arc<Mutex<Scenario>>>,
    Json(request): Json<Value>,
) -> Json<Value> {
    let mut state = state.lock().unwrap();
    state.calls.push(request.clone());
    let p = &request["params"];
    let result = match request["method"].as_str().unwrap() {
        "eth_chainId" => json!("0x2a"),
        "eth_blockNumber" => json!(format!("0x{:x}", state.head)),
        "eth_getBlockByNumber" => {
            let number = if p[0] == "finalized" {
                state.head
            } else {
                height(&p[0])
            };
            let mut block = alloy::rpc::types::Block::<B256>::default();
            block.header.inner.number = number;
            block.header.hash = B256::repeat_byte(number as u8);
            block.transactions = alloy::network::primitives::BlockTransactions::Hashes(
                state
                    .logs
                    .iter()
                    .filter(|l| l.block_number == Some(number))
                    .map(|l| l.transaction_hash.unwrap())
                    .collect(),
            );
            json!(block)
        }
        "eth_getTransactionReceipt" => {
            let hash: B256 = serde_json::from_value(p[0].clone()).unwrap();
            if state.oversized_receipts.contains(&hash) {
                return too_big(&request);
            }
            let logs: Vec<_> = state
                .logs
                .iter()
                .filter(|l| l.transaction_hash == Some(hash))
                .collect();
            assert!(!logs.is_empty());
            json!({"transactionHash":hash,"transactionIndex":"0x0", "blockHash":logs[0].block_hash,
                "blockNumber":format!("0x{:x}",logs[0].block_number.unwrap()),
                "from":A,"to":B,"contractAddress":null,"cumulativeGasUsed":"0x1","gasUsed":"0x1",
                "effectiveGasPrice":"0x1","logs":logs,"status":"0x1","type":"0x0",
                "logsBloom": format!("0x{}", "00".repeat(256))})
        }
        "eth_getLogs" => {
            let from = height(&p[0]["fromBlock"]);
            let to = height(&p[0]["toBlock"]);
            let topic = p[0]["topics"].get(1).filter(|t| !t.is_null());
            let emitters = addresses(&p[0]);
            if p[0]["topics"][0] == json!(IOutboxDiscovery::OutboxRegistered::SIGNATURE_HASH) {
                let emitters = emitters.expect("registrations are read from one Discovery");
                assert_eq!(topic, Some(&json!(B256::with_last_byte(7))));
                let logs: Vec<_> = registrations()
                    .into_iter()
                    .filter(|l| {
                        emitters.contains(&l.address())
                            && (from..=to).contains(&l.block_number.unwrap())
                    })
                    .collect();
                return Json(json!({"jsonrpc":"2.0", "id":request["id"], "result":logs}));
            }
            // The listener's range scan (no message id) must name its emitters.
            // Reobservation is narrowed by message id instead.
            assert!(
                topic.is_some() || emitters.is_some(),
                "a MessagePublished range scan must be filtered by emitter"
            );
            let logs = state
                .logs
                .iter()
                .filter(|l| {
                    state.ignore_log_filter
                        || ((from..=to).contains(&l.block_number.unwrap())
                            && topic.is_none_or(|t| *t == json!(l.topics()[1]))
                            && emitters.as_ref().is_none_or(|e| e.contains(&l.address())))
                })
                .collect::<Vec<_>>();
            if logs
                .iter()
                .any(|l| Some(l.address()) == state.oversized_emitter)
            {
                return too_big(&request);
            }
            if state.log_cap.is_some_and(|cap| logs.len() > cap) {
                let code = if state.cap_message == TOO_BIG {
                    -32008
                } else {
                    -32603
                };
                return Json(json!({"jsonrpc":"2.0","id":request["id"],
                    "error":{"code":code,"message":state.cap_message}}));
            }
            json!(logs)
        }
        "eth_call" => {
            if state.fail_history || state.fail_history_at == Some(height(&p[1])) {
                return Json(
                    json!({"jsonrpc":"2.0", "id":request["id"], "error":{"code":-32000,"message":"historical state unavailable"}}),
                );
            }
            let block = height(&p[1]);
            let to: Address = serde_json::from_value(p[0]["to"].clone()).unwrap();
            let raw = p[0]
                .get("input")
                .or_else(|| p[0].get("data"))
                .unwrap()
                .as_str()
                .unwrap();
            let data = hex::decode(raw.trim_start_matches("0x")).unwrap();
            let expected_registry = if block < 130 { REGISTRY } else { REPLACEMENT };
            if to == resolver::CHAIN_INFO_PRECOMPILE && block < state.discovery_getter_from {
                // Frontier's eth_call revert: precompile-utils' "Unknown selector".
                let reason = ("Unknown selector".to_string(),).abi_encode_params();
                let data = format!("0x08c379a0{}", hex::encode(reason));
                return Json(
                    json!({"jsonrpc":"2.0", "id":request["id"], "error":{"code":-32603,
                    "message":"VM Exception while processing transaction: revert Unknown selector",
                    "data":data}}),
                );
            }
            let encoded = if to == resolver::CHAIN_INFO_PRECOMPILE {
                let call = IChainInfo::get_outbox_discovery_addressCall::abi_decode(&data).unwrap();
                assert_eq!(call.chainKey, 7);
                (expected_registry, true).abi_encode()
            } else {
                assert_eq!(
                    to, expected_registry,
                    "must use the registry at the message block, not today's registry"
                );
                if let Ok(call) = IOutboxDiscovery::activeOutboxesCall::abi_decode(&data) {
                    assert_eq!(call.chainKey, 7);
                    [A, B]
                        .into_iter()
                        .filter(|o| active(*o, block))
                        .collect::<Vec<_>>()
                        .abi_encode()
                } else {
                    let call = IOutboxDiscovery::isActiveOutboxCall::abi_decode(&data).unwrap();
                    assert_eq!(call.chainKey, 7);
                    active(call.outbox, block).abi_encode()
                }
            };
            json!(format!("0x{}", hex::encode(encoded)))
        }
        other => panic!("unexpected RPC {other}"),
    };
    Json(json!({"jsonrpc":"2.0", "id":request["id"], "result":result}))
}

async fn poll(rpc: &Rpc, last_seen: &mut u64) -> anyhow::Result<Vec<listener::IndexedMessage>> {
    let provider = ProviderBuilder::new().connect_http(rpc.url.clone());
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    listener::poll_once(
        &provider,
        &route(),
        &listener::FinalityPolicy::Depth(0),
        &mut listener::FinalityTracker::new(std::time::Instant::now()),
        last_seen,
        &tx,
    )
    .await?;
    drop(tx);
    let mut messages = vec![];
    while let Some(message) = rx.recv().await {
        messages.push(message);
    }
    Ok(messages)
}

#[tokio::test]
async fn default_rotation_drains_all_outboxes_and_enforces_historical_removal() {
    let rpc = Rpc::new(vec![
        message(A, 101, 1),
        message(B, 110, 2),
        message(A, 119, 3),
        message(A, 120, 4),
        message(A, 124, 5),
        message(A, 125, 6),
        message(A, 132, 7),
        message(B, 135, 8),
        message(ROGUE, 136, 9),
    ])
    .await;
    let mut cursor = 100;
    let messages = poll(&rpc, &mut cursor).await.unwrap();
    assert_eq!(
        messages.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
        [1, 2, 3, 6, 8]
    );
    assert_eq!(cursor, 140);
    assert_eq!(
        messages[2].outbox, A,
        "old non-default Outbox still drains before removal"
    );
    assert!(messages
        .iter()
        .all(|m| m.destination_chain_key == route().destination_chain_key));
}

#[tokio::test]
async fn history_rpc_failure_never_advances_cursor_and_recovery_replays_range() {
    let rpc = Rpc::new(vec![message(A, 119, 3)]).await;
    let mut cursor = 100;
    rpc.state.lock().unwrap().fail_history = true;
    assert!(poll(&rpc, &mut cursor).await.is_err());
    assert_eq!(cursor, 100);
    rpc.state.lock().unwrap().fail_history = false;
    assert_eq!(
        poll(&rpc, &mut cursor).await.unwrap()[0].message_id,
        B256::repeat_byte(3)
    );
    assert_eq!(cursor, 140);
}

#[tokio::test]
async fn historical_reobservation_survives_removal_and_registry_replacement() {
    let rpc = Rpc::new(vec![
        message(A, 119, 3),
        message(A, 120, 4),
        message(ROGUE, 119, 5),
    ])
    .await;
    let provider = ProviderBuilder::new().connect_http(rpc.url.clone());
    for (id, block, expected) in [(3, 119, true), (4, 120, false), (5, 119, false)] {
        let request = ReobservationRequest {
            chain_key: 7,
            message_id: [id; 32],
            tx_hash: [id; 32],
            block_height: block,
        };
        let found = reobservation::reobserve(&provider, &route(), 3, &request)
            .await
            .unwrap()
            .verified();
        assert_eq!(found.is_some(), expected);
        if let Some(found) = found {
            assert_eq!(found.outbox, A);
        }
    }
}

fn request_for(id: u8, tx: u8, block: u64) -> ReobservationRequest {
    ReobservationRequest {
        chain_key: 7,
        message_id: [id; 32],
        tx_hash: [tx; 32],
        block_height: block,
    }
}

fn methods(calls: &[Value], method: &str) -> Vec<Value> {
    calls
        .iter()
        .filter(|c| c["method"] == method)
        .cloned()
        .collect()
}

/// Reobserve message 3 at block 119 when its transaction carries `rogue` extra logs from `ROGUE`
/// ahead of the genuine one from `A`.
async fn stuffed_reobservation(rogue: usize) -> (reobservation::ReobsOutcome, Vec<Value>) {
    let mut logs = vec![message(ROGUE, 119, 3); rogue];
    logs.push(message(A, 119, 3));
    let rpc = Rpc::new(logs).await;
    let provider = ProviderBuilder::new().connect_http(rpc.url.clone());
    let outcome = reobservation::reobserve(&provider, &route(), 3, &request_for(3, 3, 119))
        .await
        .unwrap();
    let calls = rpc.state.lock().unwrap().calls.clone();
    (outcome, calls)
}

#[tokio::test]
async fn reobservation_looks_up_each_emitter_once_and_reads_no_receipt() {
    let (outcome, calls) = stuffed_reobservation(10).await;
    assert_eq!(
        outcome
            .verified()
            .expect("genuine log must still verify")
            .outbox,
        A
    );
    assert!(
        methods(&calls, "eth_getTransactionReceipt").is_empty(),
        "the filtered log query answers on its own; no receipt is read"
    );
    // One registry lookup + one membership check per distinct emitter (ROGUE, A), not per log.
    let memberships = calls
        .iter()
        .filter(|c| c["method"] == "eth_call" && c["params"][0]["to"] == json!(REGISTRY))
        .count();
    assert_eq!(memberships, 2);
}

#[tokio::test]
async fn log_stuffed_reobservation_is_rejected_before_any_history_call() {
    let (outcome, calls) = stuffed_reobservation(reobservation::REOBS_MAX_CANDIDATE_LOGS).await;
    assert!(matches!(outcome, reobservation::ReobsOutcome::Unverifiable));
    assert!(
        methods(&calls, "eth_call").is_empty(),
        "a stuffed transaction must cost no historical eth_call"
    );
}

#[tokio::test]
async fn reobservation_of_an_unknown_message_id_costs_one_filtered_query() {
    let rpc = Rpc::new(vec![message(A, 119, 3)]).await;
    let provider = ProviderBuilder::new().connect_http(rpc.url.clone());
    // A random id for a real transaction: the block holds no such message.
    let outcome = reobservation::reobserve(&provider, &route(), 3, &request_for(77, 3, 119))
        .await
        .unwrap();
    assert!(matches!(outcome, reobservation::ReobsOutcome::Unverifiable));
    let calls = rpc.state.lock().unwrap().calls.clone();
    let queries = methods(&calls, "eth_getLogs");
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0]["params"][0]["topics"][1],
        json!(B256::repeat_byte(77))
    );
    assert!(methods(&calls, "eth_getTransactionReceipt").is_empty());
    assert!(methods(&calls, "eth_call").is_empty());
}

#[tokio::test]
async fn reobservation_log_limit_reads_only_the_named_receipt() {
    // Two logs carry message 3 in this block (the genuine one and a spoof in another transaction),
    // plus an unrelated transaction. The provider caps results at one, so the filtered query fails.
    let mut spoof = message(ROGUE, 119, 3);
    spoof.transaction_hash = Some(B256::repeat_byte(50));
    let rpc = Rpc::new(vec![message(A, 119, 3), spoof, message(B, 119, 9)]).await;
    rpc.state.lock().unwrap().log_cap = Some(1);
    let provider = ProviderBuilder::new().connect_http(rpc.url.clone());
    let outcome = reobservation::reobserve(&provider, &route(), 3, &request_for(3, 3, 119))
        .await
        .unwrap();
    assert_eq!(
        outcome
            .verified()
            .expect("genuine message must verify")
            .outbox,
        A
    );
    let calls = rpc.state.lock().unwrap().calls.clone();
    let receipts = methods(&calls, "eth_getTransactionReceipt");
    assert_eq!(
        receipts.len(),
        1,
        "never one receipt per transaction in the block"
    );
    assert_eq!(receipts[0]["params"][0], json!(B256::repeat_byte(3)));
}

#[tokio::test]
async fn out_of_range_or_removed_logs_do_not_advance_cursor() {
    for mut log in [message(A, 99, 1), message(A, 141, 1), message(A, 119, 1)] {
        if log.block_number == Some(119) {
            log.removed = true;
        }
        let rpc = Rpc::new(vec![log]).await;
        rpc.state.lock().unwrap().ignore_log_filter = true;
        let mut cursor = 100;
        assert!(poll(&rpc, &mut cursor).await.is_err());
        assert_eq!(cursor, 100);
    }
}

#[tokio::test]
async fn capped_ranges_split_and_dense_single_block_falls_back_to_receipts() {
    // Frontier's count cap and the node RPC server's -32008 size cap must both split the range.
    for cap_message in [FRONTIER_CAP, TOO_BIG] {
        let rpc = Rpc::new(vec![
            message(A, 119, 1),
            message(ROGUE, 119, 9),
            message(B, 119, 2),
            message(B, 135, 3),
        ])
        .await;
        {
            let mut state = rpc.state.lock().unwrap();
            state.log_cap = Some(1);
            state.cap_message = cap_message;
        }
        let mut cursor = 100;
        let found = poll(&rpc, &mut cursor).await.unwrap();
        assert_eq!(
            found.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
            [1, 2, 3],
            "{cap_message}: ROGUE's log in the same block must not be indexed"
        );
        assert_eq!(cursor, 140);
        assert!(rpc
            .state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|c| c["method"] == "eth_getTransactionReceipt"));
    }
}

#[tokio::test]
async fn oversized_logs_from_an_unregistered_contract_never_stall_the_scan() {
    // ROGUE's logs are too big for the provider to return. Before the emitter filter, the
    // listener asked for them in every range scan and retried the same range forever.
    let rpc = Rpc::new(vec![
        message(A, 119, 1),
        message(ROGUE, 119, 9),
        message(ROGUE, 136, 9),
        message(B, 135, 2),
    ])
    .await;
    rpc.state.lock().unwrap().oversized_emitter = Some(ROGUE);
    let mut cursor = 100;
    let found = poll(&rpc, &mut cursor).await.unwrap();
    assert_eq!(
        found.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(cursor, 140);
    let calls = rpc.state.lock().unwrap().calls.clone();
    for scan in methods(&calls, "eth_getLogs") {
        let emitters = addresses(&scan["params"][0]).unwrap();
        assert!(!emitters.contains(&ROGUE), "never ask for ROGUE's logs");
    }
    assert!(methods(&calls, "eth_getTransactionReceipt").is_empty());
}

#[tokio::test]
async fn decoy_logs_cost_no_historical_calls() {
    // Decoys from an unregistered contract in every scanned block used to cost a
    // registry lookup and an `isActiveOutbox` call per block before the genuine message was signed.
    async fn history_calls(logs: Vec<Log>) -> usize {
        let rpc = Rpc::new(logs).await;
        let mut cursor = 100;
        let found = poll(&rpc, &mut cursor).await.unwrap();
        assert_eq!(
            found.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(cursor, 140);
        let calls = rpc.state.lock().unwrap().calls.clone();
        methods(&calls, "eth_call").len()
    }
    let genuine = message(A, 119, 1);
    let decoys = (101..140).flat_map(|block| [message(ROGUE, block, 9), message(ROGUE, block, 8)]);
    assert_eq!(
        history_calls(decoys.chain([genuine.clone()]).collect()).await,
        history_calls(vec![genuine]).await,
        "decoys must not add a single historical eth_call"
    );
}

#[tokio::test]
async fn a_receipt_too_big_to_serve_is_skipped_instead_of_stalling_its_block() {
    // A dense block forces the receipt fallback, and one receipt is refused as too big. The rest
    // of the block is still indexed and the cursor moves on.
    let rpc = Rpc::new(vec![message(A, 119, 1), message(B, 119, 2)]).await;
    {
        let mut state = rpc.state.lock().unwrap();
        state.log_cap = Some(1);
        state.oversized_receipts = vec![B256::repeat_byte(1)];
    }
    let mut cursor = 100;
    let found = poll(&rpc, &mut cursor).await.unwrap();
    assert_eq!(
        found.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
        [2]
    );
    assert_eq!(cursor, 140);
}

#[tokio::test]
async fn replay_from_before_the_discovery_getter_existed_advances() {
    // Blocks before the runtime added chain-info's Discovery getter answer with a revert. That is
    // "no Discovery here", not an RPC failure, so an early replay moves past them.
    let rpc = Rpc::new(vec![message(ROGUE, 103, 9), message(B, 115, 2)]).await;
    rpc.state.lock().unwrap().discovery_getter_from = 110;
    let mut cursor = 100;
    let found = poll(&rpc, &mut cursor).await.unwrap();
    assert_eq!(
        found.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
        [2]
    );
    assert_eq!(cursor, 140);
}

#[tokio::test]
async fn an_outbox_registered_inside_the_range_is_scanned() {
    // From cursor 120 the scan settles on 121..=125. A was removed at 120, so it is not in
    // `activeOutboxes` at 121; only its OutboxRegistered event at 125 puts it in the filter.
    let rpc = Rpc::new(vec![message(A, 125, 1)]).await;
    let mut cursor = 120;
    let found = poll(&rpc, &mut cursor).await.unwrap();
    assert_eq!(
        found.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
        [1]
    );
    assert_eq!(cursor, 140);
}

#[tokio::test]
async fn split_scan_commits_drained_prefix_before_a_later_history_failure() {
    let rpc = Rpc::new(vec![message(A, 119, 1), message(B, 135, 2)]).await;
    {
        let mut state = rpc.state.lock().unwrap();
        state.log_cap = Some(1);
        state.fail_history_at = Some(135);
    }
    let mut cursor = 100;
    assert!(poll(&rpc, &mut cursor).await.is_err());
    assert!(
        (120..135).contains(&cursor),
        "successfully drained splits must be committed independently, and never past the failure (cursor {cursor})"
    );
    rpc.state.lock().unwrap().fail_history_at = None;
    let messages = poll(&rpc, &mut cursor).await.unwrap();
    assert_eq!(
        messages.iter().map(|m| m.message_id[0]).collect::<Vec<_>>(),
        [2]
    );
    assert_eq!(cursor, 140);
}

#[tokio::test]
async fn scanner_journals_unconsumed_messages_before_advancing_past_restart_window() {
    use attestor::tasks::write_ability::{cursor::CursorStore, pending::Store};
    let rpc = Rpc::new(vec![message(B, 110, 1)]).await;
    rpc.state.lock().unwrap().head = 2000;
    let dir = std::env::temp_dir().join(format!("outbox-scanner-journal-{}", std::process::id()));
    let cursor = CursorStore::for_all_outboxes(&dir, 7, None);
    let pending = Store::new(&dir, 7);
    let (provider, _rx) =
        tokio::sync::watch::channel(ProviderBuilder::new().connect_http(rpc.url.clone()));
    let (tx, rx) = tokio::sync::mpsc::channel(100);
    let token = tokio_util::sync::CancellationToken::new();
    let child_token = token.clone();
    let child_cursor = cursor.clone();
    let child_pending = pending.clone();
    let worker = tokio::spawn(async move {
        listener::watch(
            provider,
            || async { Err(anyhow::anyhow!("unexpected reconnect")) },
            route(),
            3,
            Some(100),
            child_cursor,
            child_pending,
            tx,
            child_token,
        )
        .await
    });
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if cursor.load_async().await.unwrap() == Some(2000) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(rx.len(), 1, "no consumer has signed the message yet");
    token.cancel();
    worker.await.unwrap().unwrap();
    drop(rx); // The process's in-memory channel is lost.
    let recovered = Store::new(&dir, 7)
        .batch(route().destination_chain_key)
        .await
        .unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].message_id, B256::repeat_byte(1));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn scanner_refuses_corrupt_cursor_instead_of_starting_at_tip() {
    use attestor::tasks::write_ability::{cursor::CursorStore, pending::Store};
    let rpc = Rpc::new(vec![message(B, 110, 1)]).await;
    let dir = std::env::temp_dir().join(format!("outbox-scanner-corrupt-{}", std::process::id()));
    let cursor = CursorStore::for_all_outboxes(&dir, 7, None);
    cursor.save_async(99).await.unwrap();
    std::fs::write(cursor.path(), b"{broken").unwrap();
    let (provider, _rx) =
        tokio::sync::watch::channel(ProviderBuilder::new().connect_http(rpc.url.clone()));
    let (tx, _rx) = tokio::sync::mpsc::channel(100);
    let result = listener::watch(
        provider,
        || async { Err(anyhow::anyhow!("unexpected reconnect")) },
        route(),
        3,
        Some(2000),
        cursor,
        Store::new(&dir, 7),
        tx,
        tokio_util::sync::CancellationToken::new(),
    )
    .await;
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("invalid Outbox cursor"));
    assert!(rpc.state.lock().unwrap().calls.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn scanner_stops_before_cursor_advance_when_pending_storage_fails() {
    use attestor::tasks::write_ability::{cursor::CursorStore, pending::Store};
    let rpc = Rpc::new(vec![message(B, 110, 1)]).await;
    let dir =
        std::env::temp_dir().join(format!("outbox-scanner-disk-error-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("pending-messages-7"), b"not a directory").unwrap();
    let cursor = CursorStore::for_all_outboxes(&dir, 7, None);
    let (provider, _rx) =
        tokio::sync::watch::channel(ProviderBuilder::new().connect_http(rpc.url.clone()));
    let (tx, rx) = tokio::sync::mpsc::channel(100);
    let result = listener::watch(
        provider,
        || async { Err(anyhow::anyhow!("must not reconnect on local disk failure")) },
        route(),
        3,
        Some(100),
        cursor.clone(),
        Store::new(&dir, 7),
        tx,
        tokio_util::sync::CancellationToken::new(),
    )
    .await;
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("persist pending message"));
    assert_eq!(cursor.load_async().await.unwrap(), Some(99));
    assert!(rx.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}
