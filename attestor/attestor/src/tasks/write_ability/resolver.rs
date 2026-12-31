//! Historical Discovery authorization for write-ability messages.
//!
//! A default Outbox is a convenience for publishers, not an attestation allowlist. Every Outbox
//! registered for the chain may publish until its removal becomes effective. Resolve that authority
//! at the message's finalized source block: querying today's default or active set loses legitimate
//! history after a default change, removal, re-registration, or Discovery registry replacement.

use alloy::primitives::{Address, B256, U256};
use alloy::providers::Provider;
use alloy::rpc::types::eth::BlockNumberOrTag;
use alloy::rpc::types::Filter;
use alloy::sol_types::SolEvent;
use anyhow::{Context, Result};

use attestor_primitives::ChainKey;
use write_ability::abi::{IChainInfo, IOutboxDiscovery};

use super::listener::with_timeout;

/// `chain-info` precompile address (`0x…0fD3`, 4051).
pub const CHAIN_INFO_PRECOMPILE: Address = Address::new([
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x0f, 0xd3,
]);

/// Routing inputs shared by every authorized Outbox for this destination.
///
/// Deliberately contains no current default/registry address: neither is a reason to discard an
/// already finalized message or reset the scan cursor. Historical authority is checked separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRoute {
    pub chain_key: ChainKey,
    pub destination_chain_key: B256,
    pub creditcoin_chain_id: u64,
}

/// Resolve the immutable signing domain. The listener can start before any Outbox is registered;
/// every message still requires a successful historical Discovery membership check.
/// `Option` allows the caller's governance gate to suspend this route.
pub async fn resolve<P: Provider>(
    provider: &P,
    chain_key: ChainKey,
    destination_chain_key: B256,
) -> Result<Option<ResolvedRoute>> {
    registry_chain_key(chain_key)?;
    let creditcoin_chain_id = provider
        .get_chain_id()
        .await
        .context("failed to read Creditcoin L1 EVM chain id")?;
    Ok(Some(ResolvedRoute {
        chain_key,
        destination_chain_key,
        creditcoin_chain_id,
    }))
}

fn registry_chain_key(chain_key: ChainKey) -> Result<u32> {
    u32::try_from(chain_key)
        .with_context(|| format!("chain_key {chain_key} exceeds the uint32 Outbox registry key"))
}

/// Find the governance-registered Discovery at a particular source block. An RPC error is never
/// equivalent to an empty registry: callers must retry without advancing their cursor.
///
/// A revert or empty return is different: it is the block's own deterministic answer. Before the
/// runtime added this getter to chain-info (#1292) the call reverts, and at such a block no
/// Discovery exists to authorize any Outbox. Erroring there would stall a replay from genesis or an
/// early `start_block` on every range.
pub async fn discovery_at<P: Provider>(
    provider: &P,
    route: &ResolvedRoute,
    block: u64,
) -> Result<Option<Address>> {
    let discovery = match IChainInfo::new(CHAIN_INFO_PRECOMPILE, provider)
        .get_outbox_discovery_address(route.chain_key)
        .block(BlockNumberOrTag::Number(block).into())
        .call()
        .await
    {
        Ok(discovery) => discovery,
        Err(err)
            if matches!(err, alloy::contract::Error::ZeroData(..))
                || err.as_revert_data().is_some() =>
        {
            return Ok(None)
        }
        Err(err) => return Err(err).context("historical chain-info Discovery lookup failed"),
    };
    Ok((discovery.exists && !discovery.discoveryAddr.is_zero()).then_some(discovery.discoveryAddr))
}

/// Membership at the message's source block handles scheduled removals (exclusive effective
/// block), cancellations, and later re-registration using the contract's own lifecycle semantics.
/// Historical state is required; an RPC unable to serve it must fail closed.
pub async fn authorized_at<P: Provider>(
    provider: &P,
    route: &ResolvedRoute,
    discovery: Address,
    outbox: Address,
    block: u64,
) -> Result<bool> {
    IOutboxDiscovery::new(discovery, provider)
        .isActiveOutbox(registry_chain_key(route.chain_key)?, outbox)
        .block(BlockNumberOrTag::Number(block).into())
        .call()
        .await
        .context("historical Discovery membership lookup failed")
}

/// Every Outbox that `discovery` can authorize anywhere in `[from_block, to_block]`: those active at
/// `from_block` plus any registered inside the range. Registration is governance-only, so the list
/// is small and trusted; the listener filters `eth_getLogs` by it so logs from other contracts are
/// never fetched. A superset is fine: each log is still checked with [`authorized_at`].
pub async fn candidate_outboxes<P: Provider>(
    provider: &P,
    route: &ResolvedRoute,
    discovery: Address,
    from_block: u64,
    to_block: u64,
) -> Result<Vec<Address>> {
    let chain_key = registry_chain_key(route.chain_key)?;
    let registry = IOutboxDiscovery::new(discovery, provider);
    let active = registry
        .activeOutboxes(chain_key)
        .block(BlockNumberOrTag::Number(from_block).into());
    let mut outboxes = with_timeout(
        async {
            active
                .call()
                .await
                .context("historical Discovery activeOutboxes lookup failed")
        },
        "historical Discovery activeOutboxes lookup timed out",
    )
    .await?;
    let registered = Filter::new()
        .address(discovery)
        .event_signature(IOutboxDiscovery::OutboxRegistered::SIGNATURE_HASH)
        .topic1(B256::from(U256::from(chain_key)))
        .from_block(from_block)
        .to_block(to_block);
    let registered = with_timeout(
        async {
            provider
                .get_logs(&registered)
                .await
                .context("Discovery OutboxRegistered lookup failed")
        },
        "Discovery OutboxRegistered lookup timed out",
    )
    .await?;
    for log in registered {
        let event = IOutboxDiscovery::OutboxRegistered::decode_log_validate(&log.inner)
            .context("malformed OutboxRegistered log")?;
        anyhow::ensure!(
            event.address == discovery && event.data.chainKey == chain_key,
            "OutboxRegistered log does not match the requested Discovery filter"
        );
        outboxes.push(event.data.outbox);
    }
    outboxes.sort_unstable();
    outboxes.dedup();
    Ok(outboxes)
}
