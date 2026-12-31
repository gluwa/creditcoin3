//! End-to-end test for the write-ability EVM path (confluence T2, single-node slice).
//!
//! Boots a real local Anvil node standing in for the **Creditcoin L1 EVM** — the chain the Outbox
//! and its factory live on — deploys a fixture Outbox there whose `MessagePublished` event matches
//! the attestor's `IOutbox` binding, then drives the **actual** attestor modules against the live
//! chain:
//!
//!   resolve Outbox (`resolver`) → emit `MessagePublished` → index it (`listener::poll_once`,
//!   real `eth_getLogs`) → sign the EIP-712 digest of the decoded `messageId` (`signing`) →
//!   validate + count to quorum (`ingest` + `aggregator`).
//!
//! The attestor only ever watches the Outbox on the Creditcoin L1 EVM; it never interacts with the
//! destination chain or the Inbox (those live on the relayer's delivery path). So the Anvil node
//! here represents the Creditcoin L1 EVM, not a destination chain.
//!
//! This covers the one gap the in-crate unit tests can't: real EVM log decoding against a live
//! node, including the `uint64 sequence` field asc-contracts #54 inserted into `MessagePublished`
//! (a live decode catches an ABI/fixture mismatch the way `abi_surface`'s compiled-artifact check
//! does for asc-contracts itself). The libp2p gossip transport is exercised separately; here we hand the
//! signed vote straight to `ingest::validate_and_count` (the same path the p2p task calls).
//!
//! `#[ignore]`d because it needs the `anvil` binary (foundry) on PATH. Run with:
//!   cargo test -p attestor --test e2e_anvil -- --ignored

use std::collections::HashSet;
use std::time::{Duration, Instant};

use alloy::network::EthereumWallet;
use alloy::primitives::{Bytes, B256};
use alloy::providers::{ext::AnvilApi, Provider, ProviderBuilder};
use alloy::signers::local::PrivateKeySigner;
use alloy::sol;
use alloy_node_bindings::Anvil;
use parking_lot::Mutex;

use attestor::tasks::write_ability::aggregator::VoteAggregator;
use attestor::tasks::write_ability::MessageVoteState;
use attestor::tasks::write_ability::{ingest, listener, reobservation, resolver, signing};
use write_ability::envelope::MessageVote;
use write_ability::protocol::chain_key_to_bytes32;

sol! {
    // Generated from fixtures/test-outbox.sol with solc --bin --optimize.
    #[sol(rpc, bytecode = "0x6080604052348015600e575f5ffd5b5060405161023b38038061023b833981016040819052602b916031565b5f556047565b5f602082840312156040575f5ffd5b5051919050565b6101e7806100545f395ff3fe608060405234801561000f575f5ffd5b5060043610610034575f3560e01c8063cf76838b14610038578063d0363ff11461004d575b5f5ffd5b61004b6100463660046100b3565b610067565b005b6100555f5481565b60405190815260200160405180910390f35b6040513360601b9085907f5e555a630cb4f66d140bee35175986310ec7bbc6532eebb967964bd97dd1d2f3906100a590879060019088908890610144565b60405180910390a350505050565b5f5f5f5f606085870312156100c6575f5ffd5b84359350602085013567ffffffffffffffff811681146100e4575f5ffd5b9250604085013567ffffffffffffffff8111156100ff575f5ffd5b8501601f8101871361010f575f5ffd5b803567ffffffffffffffff811115610125575f5ffd5b876020828401011115610136575f5ffd5b949793965060200194505050565b67ffffffffffffffff85168152831515602082015260606040820152816060820152818360808301375f818301608090810191909152601f909201601f19160101939250505056fea2646970667358221220e2a864f1c5d8490c8f00e2bbc3d890062425e5e0b1e7245c7a4e42654188338864736f6c637827302e382e33362d646576656c6f702e323032362e372e392b636f6d6d69742e38613037393739310058")]
    contract TestOutbox {
        constructor(bytes32 _chainKey);
        function chainKey() external view returns (bytes32);
        function publish(bytes32 messageId, uint64 sequence, bytes calldata payload) external;
        event MessagePublished(
            bytes32 indexed messageId,
            bytes32 indexed emitterAddress,
            uint64 sequence,
            bool canAck,
            bytes payload
        );
    }
    // Generated from fixtures/test-discovery.sol with solc --bin --optimize.
    #[sol(rpc, bytecode = "0x6080604052348015600e575f5ffd5b506104c58061001c5f395ff3fe608060405234801561000f575f5ffd5b5060043610610055575f3560e01c80632ce962cf146100595780634ea713271461006e578063749d25ec146100a55780639262fb97146100da578063d5b4c052146100fa575b5f5ffd5b61006c61006736600461031b565b610127565b005b61009061007c366004610354565b5f6020819052908152604090205460ff1681565b60405190151581526020015b60405180910390f35b6100bb6100b3366004610374565b503090600190565b604080516001600160a01b03909316835290151560208301520161009c565b6100ed6100e83660046103ae565b6101f3565b60405161009c91906103c7565b610090610108366004610412565b6001600160a01b03165f9081526020819052604090205460ff16919050565b80801561014c57506001600160a01b0382165f9081526020819052604090205460ff16155b156101c9576001805480820182555f9182527fb10e2d527612073b26eecdfd717e6a320cf44b4afac2b0732d9fcbe2b7fa0cf60180546001600160a01b0319166001600160a01b03851690811790915560405133926007917fb8c8ae46414f030604fddade3063e6628d3e5e1135e57c10fab82ca32524eab29190a45b6001600160a01b03919091165f908152602081905260409020805460ff1916911515919091179055565b60015460609067ffffffffffffffff81111561021157610211610443565b60405190808252806020026020018201604052801561023a578160200160208202803683370190505b5090505f5f5b6001548110156102f8575f5f6001838154811061025f5761025f610457565b5f9182526020808320909101546001600160a01b0316835282019290925260400190205460ff16156102f0576001818154811061029e5761029e610457565b5f918252602090912001546001600160a01b031683836102bd8161046b565b9450815181106102cf576102cf610457565b60200260200101906001600160a01b031690816001600160a01b0316815250505b600101610240565b508152919050565b80356001600160a01b0381168114610316575f5ffd5b919050565b5f5f6040838503121561032c575f5ffd5b61033583610300565b915060208301358015158114610349575f5ffd5b809150509250929050565b5f60208284031215610364575f5ffd5b61036d82610300565b9392505050565b5f60208284031215610384575f5ffd5b813567ffffffffffffffff8116811461036d575f5ffd5b803563ffffffff81168114610316575f5ffd5b5f602082840312156103be575f5ffd5b61036d8261039b565b602080825282518282018190525f918401906040840190835b818110156104075783516001600160a01b03168352602093840193909201916001016103e0565b509095945050505050565b5f5f60408385031215610423575f5ffd5b61042c8361039b565b915061043a60208401610300565b90509250929050565b634e487b7160e01b5f52604160045260245ffd5b634e487b7160e01b5f52603260045260245ffd5b5f6001820161048857634e487b7160e01b5f52601160045260245ffd5b506001019056fea264697066735822122024bfe8fec4a255f29ee0dd7c07b991a5c2bf88da2899a920a8c8a4af41373ae564736f6c634300081e0033")]
    contract TestDiscovery {
        function setActive(address outbox, bool yes) external;
    }

}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires the anvil binary (foundry) on PATH"]
async fn outbox_publish_indexed_signed_and_reaches_quorum() {
    // 1. Boot Anvil (the Creditcoin L1 EVM in this test) and build a wallet-backed provider from
    //    its first dev key.
    let anvil = Anvil::new()
        .try_spawn()
        .expect("spawn anvil — is foundry installed?");
    let signer = PrivateKeySigner::from(anvil.keys()[0].clone());
    let provider = ProviderBuilder::new()
        .wallet(EthereumWallet::from(signer))
        .connect_http(anvil.endpoint_url());

    // 2. Deploy the fixture Outbox on the Creditcoin L1 EVM, bound to our chain key.
    let chain_key: u64 = 7;
    let ck_b32 = chain_key_to_bytes32(chain_key);
    let outbox = TestOutbox::deploy(&provider, ck_b32)
        .await
        .expect("deploy TestOutbox");

    // 3. Install a test Discovery/chain-info fixture at the precompile address. The fixture
    // returns itself as Discovery and authenticates the deployed Outbox using historical storage.
    let discovery = TestDiscovery::deploy(&provider).await.unwrap();
    let code = provider.get_code_at(*discovery.address()).await.unwrap();
    provider
        .anvil_set_code(resolver::CHAIN_INFO_PRECOMPILE, code)
        .await
        .unwrap();
    let registry = TestDiscovery::new(resolver::CHAIN_INFO_PRECOMPILE, &provider);
    registry
        .setActive(*outbox.address(), true)
        .send()
        .await
        .unwrap()
        .get_receipt()
        .await
        .unwrap();
    let resolved = resolver::resolve(&provider, chain_key, ck_b32)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resolved.destination_chain_key, ck_b32);

    let before = provider.get_block_number().await.unwrap();

    // 4. Emit a MessagePublished.
    let message_id = B256::from([0x11u8; 32]);
    let sequence: u64 = 1;
    let payload = Bytes::from_static(b"hello cross-chain");
    let published = outbox
        .publish(message_id, sequence, payload.clone())
        .send()
        .await
        .expect("send publish")
        .get_receipt()
        .await
        .expect("publish receipt");

    // Remove the Outbox before the listener catches up. Historical membership must still admit
    // its final valid message, even though today's Discovery state no longer authorizes it.
    registry
        .setActive(*outbox.address(), false)
        .send()
        .await
        .unwrap()
        .get_receipt()
        .await
        .unwrap();

    // 5. Index it via the real listener poll (real eth_getLogs + historical eth_call + hash).
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let mut last_seen = before;
    // Anvil has no GRANDPA finality, so drive the listener with the deterministic depth policy
    // (depth 0 = index up to tip) rather than the finalized-head policy used in production.
    let mut finality = listener::FinalityTracker::new(std::time::Instant::now());
    listener::poll_once(
        &provider,
        &resolved,
        &listener::FinalityPolicy::Depth(0),
        &mut finality,
        &mut last_seen,
        &tx,
    )
    .await
    .expect("poll_once");
    let indexed = rx
        .try_recv()
        .expect("listener indexed the MessagePublished");
    assert_eq!(indexed.message_id, message_id);
    assert_eq!(indexed.outbox, *outbox.address());

    // Anvil models its finalized tag with a block lag. Advance it past the publication so the
    // reobservation path exercises lifecycle authorization after its independent finality gate.
    provider.anvil_mine(Some(64), None).await.unwrap();
    let recovered = reobservation::reobserve(
        &provider,
        &resolved,
        3,
        &write_ability::envelope::ReobservationRequest {
            chain_key,
            message_id: message_id.0,
            tx_hash: published.transaction_hash.0,
            block_height: published.block_number.unwrap(),
        },
    )
    .await
    .unwrap()
    .verified()
    .expect("removed Outbox's historical message must remain recoverable");
    assert_eq!(recovered.message_id, message_id);

    // 6. Sign and run the full validate+count path; a single-attestor set (threshold 1) reaches quorum.
    let msigner = signing::MessageSigner::from_seed(&[9u8; 32]).unwrap();
    let active_set: HashSet<_> = std::iter::once(msigner.address()).collect();
    // The destination side (validator + Inbox) is out of scope here; any fixed domain exercises
    // the same sign → recover path the p2p task runs.
    let vote_domain = write_ability::hash::MessageVoteDomain {
        chain_id: 31_337,
        validator: alloy::primitives::address!("00000000000000000000000000000000000000e1"),
        inbox: alloy::primitives::address!("00000000000000000000000000000000000001b0"),
    };
    let state = MessageVoteState {
        aggregator: Mutex::new(VoteAggregator::new(1, 1000, Duration::from_secs(60))),
        active_set: parking_lot::RwLock::new(active_set),
        publish_tx: tokio::sync::mpsc::channel(8).0,
        pending: attestor::tasks::write_ability::pending::Store::new(
            &std::env::temp_dir(),
            chain_key,
        ),
        set_update_publish_tx: tokio::sync::mpsc::channel(8).0,
        reobs_queue: Default::default(),
        destination_chain_key: parking_lot::RwLock::new(Some(ck_b32)),
        vote_domain: parking_lot::RwLock::new(Some(vote_domain)),
    };
    // Chain-seen (the listener just indexed it).
    state
        .aggregator
        .lock()
        .note_indexed(indexed.message_id.0, Instant::now());

    let signature = msigner
        .sign(&vote_domain.digest(indexed.message_id))
        .unwrap();
    let vote = MessageVote {
        chain_key,
        message_id: indexed.message_id.0,
        signer: msigner.address().into_array(),
        signature,
    };
    let decision = ingest::validate_and_count(&state, chain_key, &vote.encode_bytes());
    assert!(
        matches!(
            decision,
            ingest::Acceptance::Accept {
                reached_threshold: true,
                ..
            }
        ),
        "valid chain-seen vote from an attestor should reach quorum, got {decision:?}"
    );
}
