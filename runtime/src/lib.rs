//! The Substrate Node Template runtime. This can be compiled with `#[no_std]`, ready for Wasm.

#![cfg_attr(not(feature = "std"), no_std)]
// `construct_runtime!` does a lot of recursion and requires us to increase the limit to 256.
#![recursion_limit = "256"]
#![allow(clippy::new_without_default, clippy::or_fun_call)]
extern crate alloc;

// Make the WASM binary available.
#[cfg(feature = "std")]
include!(concat!(env!("OUT_DIR"), "/wasm_binary.rs"));

mod check_sender;
mod ethereum_create;
mod evm_origin;
pub use check_sender::CheckSender;
mod output;

pub use frame_support::traits::EqualPrivilegeOnly;
use parity_scale_codec::{Decode, DecodeWithMemTracking, Encode};
use sp_api::impl_runtime_apis;
use sp_core::{crypto::KeyTypeId, OpaqueMetadata, H160, H256, U256};
use sp_runtime::{
    generic, impl_opaque_keys,
    traits::{
        BlakeTwo256, Block as BlockT, Convert, DispatchInfoOf, Get, IdentifyAccount, NumberFor,
        One, OpaqueKeys, PostDispatchInfoOf, StaticLookup, Verify,
    },
    transaction_validity::{
        InvalidTransaction, TransactionPriority, TransactionSource, TransactionValidity,
        TransactionValidityError,
    },
    ApplyExtrinsicResult, ConsensusEngineId, MultiAddress, MultiSignature, Perbill, Permill,
    SaturatedConversion,
};
use sp_staking::SessionIndex;
use sp_std::{marker::PhantomData, prelude::*};
use sp_version::RuntimeVersion;
// Substrate FRAME
use frame_support::weights::{constants::ParityDbWeight as RuntimeDbWeight, WeightToFeePolynomial};
use frame_support::{
    construct_runtime, parameter_types,
    traits::{
        fungible::HoldConsideration, ConstU128, ConstU32, ConstU8, Contains, FindAuthor,
        GetCallMetadata, InsideBoth, InstanceFilter, KeyOwnerProofSystem, LinearStoragePrice,
        OnFinalize, OnTimestampSet, PalletInfoAccess, SortedMembers,
    },
    weights::{
        constants::WEIGHT_REF_TIME_PER_MILLIS, constants::WEIGHT_REF_TIME_PER_NANOS,
        ConstantMultiplier, Weight, WeightToFeeCoefficient,
    },
    PalletId,
};
use pallet_grandpa::{
    fg_primitives, AuthorityId as GrandpaId, AuthorityList as GrandpaAuthorityList,
};
use pallet_transaction_payment::ConstFeeMultiplier;
// Frontier
use attestor_primitives::{
    AttestationCheckpoint, AttestorStatus, BlsPublicKey, ChainId, ChainKey, Digest,
    SignedAttestation,
};
use fp_evm::weight_per_gas;
use fp_rpc::TransactionStatus;
use pallet_ethereum::{Call::transact, PostLogContent, Transaction as EthereumTransaction};
use pallet_evm::{
    Account as EVMAccount, AddressMapping as _, FeeCalculator, FrameSystemAccountProvider,
    GasWeightMapping, HashedAddressMapping, Runner,
};
use pallet_session::historical as session_historical;

// A few exports that help ease life for downstream crates.
pub use frame_system::Call as SystemCall;
pub use pallet_babe::AuthorityId as BabeId;
pub use pallet_balances::Call as BalancesCall;
pub use pallet_evm;
pub use pallet_im_online::sr25519::AuthorityId as ImOnlineId;
pub use pallet_staking::StakerStatus;
pub use pallet_timestamp::Call as TimestampCall;
use pallet_transaction_payment::Multiplier;
use randomness_primitives::provider::RandomnessPalletProvider;
use supported_chains_primitives::{provider::SupportedChainsProvider, MATURITY_EVM_SAFE};

mod modexp;
mod precompiles;
pub use precompiles::{used_addresses, GluwaPrecompiles};

mod migrations;

/// Type of block number.
pub type BlockNumber = u32;

/// Alias to 512-bit hash when used in the context of a transaction signature on the chain.
pub type Signature = MultiSignature;

/// Some way of identifying an account on the chain. We intentionally make it equivalent
/// to the public key of our transaction signing scheme.
pub type AccountId = <Signer as IdentifyAccount>::AccountId;

pub type Signer = <Signature as Verify>::Signer;

/// The type for looking up accounts. We don't expect more than 4 billion of them, but you
/// never know...
pub type AccountIndex = u32;

/// Balance of an account.
pub type Balance = u128;

/// Index of a transaction in the chain.
pub type Nonce = u32;

/// A hash of some data used by the chain.
pub type Hash = H256;

/// Digest item type.
pub type DigestItem = generic::DigestItem;

pub type AddressMapping = HashedAddressMapping<BlakeTwo256>;

/// Hashing system to use.
pub type Hashing = BlakeTwo256;

/// Opaque types. These are used by the CLI to instantiate machinery that don't need to know
/// the specifics of the runtime. They can then be made to be agnostic over specific formats
/// of data like extrinsics, allowing for them to continue syncing the network through upgrades
/// to even the core data structures.
pub mod opaque {
    use super::*;

    pub use sp_runtime::OpaqueExtrinsic as UncheckedExtrinsic;

    /// Opaque block header type.
    pub type Header = generic::Header<BlockNumber, BlakeTwo256>;
    /// Opaque block type.
    pub type Block = generic::Block<Header, UncheckedExtrinsic>;
    /// Opaque block identifier type.
    pub type BlockId = generic::BlockId<Block>;

    impl_opaque_keys! {
        pub struct SessionKeys {
            pub grandpa: Grandpa,
            pub babe: Babe,
            pub im_online: ImOnline,
        }
    }
}

mod version;
mod weights;
pub use version::VERSION;

#[cfg(feature = "runtime-benchmarks")]
mod ethereum_finalize_benchmarking;
#[cfg(feature = "runtime-benchmarks")]
use ethereum_finalize_benchmarking::Pallet as EthereumFinalizeBench;
#[cfg(any(
    feature = "runtime-benchmarks",
    all(test, not(any(feature = "devnet", feature = "fast-runtime")))
))]
mod evm_block_benchmarking;
#[cfg(feature = "runtime-benchmarks")]
use evm_block_benchmarking::Pallet as EvmBlockBench;

macro_rules! prod_devnet_fast {
    ($prod: expr, $devnet: expr, $fast: expr) => {
        if cfg!(feature = "fast-runtime") {
            $fast
        } else if cfg!(feature = "devnet") {
            $devnet
        } else {
            $prod
        }
    };
}

pub const MILLISECS_PER_BLOCK: u64 = prod_devnet_fast!(15_000, 5_000, 5_000);

pub const SLOT_DURATION: u64 = MILLISECS_PER_BLOCK;

// WARNING: the next should be defined on a single line b/c of
// the assertions made in .github/check-for-changes-in-epoch-duration.sh
#[rustfmt::skip]
pub const EPOCH_DURATION_IN_BLOCKS: u32 = prod_devnet_fast!(12 * HOURS, 2 * HOURS, 15);

parameter_types! {
    pub const EpochDuration: u64 = EPOCH_DURATION_IN_BLOCKS as u64; // Q: how long to make an epoch
    pub const ExpectedBlockTime: u64 = MILLISECS_PER_BLOCK; // Q: block time
}

// Time is measured by number of blocks.
pub const MINUTES: BlockNumber = 60_000 / (MILLISECS_PER_BLOCK as BlockNumber);
pub const HOURS: BlockNumber = MINUTES * 60;
pub const DAYS: BlockNumber = HOURS * 24;

/// The version information used to identify this runtime when compiled natively.
#[cfg(feature = "std")]
pub fn native_version() -> sp_version::NativeVersion {
    sp_version::NativeVersion {
        runtime_version: VERSION,
        can_author_with: Default::default(),
    }
}

const NORMAL_DISPATCH_RATIO: Perbill = Perbill::from_percent(75);
/// Per-block compute budget: the wall-clock milliseconds of execution the
/// runtime allows per block. This is distinct from the slot time
/// `MILLISECS_PER_BLOCK` and must stay a fraction of it, leaving headroom for
/// block import (every node re-executes the block), gossip and propagation.
///
/// It is gated per profile so the duty cycle (compute budget / block time)
/// stays ~33%, matching Polkadot's 2s/6s relay-chain convention:
///   - prod   (15s block): 5000ms -> 33%
///   - devnet ( 5s block): 1666ms -> 33%
///   - fast   ( 5s block): 1666ms -> 33%
///
/// History: this was previously a flat 2000ms (the stock node-template default,
/// whose comment referenced a 6s block). On Creditcoin's 15s prod block that
/// was only ~13% — conservative. But it MUST remain macro-gated: a flat 5000ms
/// would be 100% of a 5s `fast-runtime`/`devnet` slot, starving block import
/// and stalling the chain. See also `BLOCK_GAS_LIMIT` below.
pub const WEIGHT_MILLISECS_PER_BLOCK: u64 = prod_devnet_fast!(5_000, 1_666, 1_666);
pub const MAXIMUM_BLOCK_WEIGHT: Weight = Weight::from_parts(
    WEIGHT_MILLISECS_PER_BLOCK * WEIGHT_REF_TIME_PER_MILLIS,
    u64::MAX,
);
pub const MAXIMUM_BLOCK_LENGTH: u32 = 5 * 1024 * 1024;

parameter_types! {
    pub const Version: RuntimeVersion = VERSION;
    pub const BlockHashCount: BlockNumber = 256;
    pub BlockWeights: frame_system::limits::BlockWeights = frame_system::limits::BlockWeights
        ::with_sensible_defaults(MAXIMUM_BLOCK_WEIGHT, NORMAL_DISPATCH_RATIO);
    pub BlockLength: frame_system::limits::BlockLength = frame_system::limits::BlockLength
        ::max_with_normal_ratio(MAXIMUM_BLOCK_LENGTH, NORMAL_DISPATCH_RATIO);
    pub const SS58Prefix: u8 = 42;
}

pub struct NativeOrEvmAddressLookup;
impl StaticLookup for NativeOrEvmAddressLookup {
    type Source = MultiAddress<AccountId, AccountIndex>;
    type Target = AccountId;
    fn lookup(x: Self::Source) -> Result<Self::Target, sp_runtime::traits::LookupError> {
        match x {
            MultiAddress::Id(i) => Ok(i),
            MultiAddress::Address32(i) => Ok(AccountId::from(i)),
            MultiAddress::Address20(i) => Ok(AddressMapping::into_account_id(H160::from(i))),
            _ => Err(sp_runtime::traits::LookupError),
        }
    }
    fn unlookup(x: Self::Target) -> Self::Source {
        MultiAddress::Id(x)
    }
}

// Configure FRAME pallets to include in runtime.
impl frame_system::Config for Runtime {
    /// The ubiquitous event type.
    type RuntimeEvent = RuntimeEvent;
    type MultiBlockMigrator = pallet_migrations::Pallet<Runtime>;
    type SingleBlockMigrations = (
        // Still pending on mainnet (Randomness storage version 0 as of 2026-07-07); already
        // executed on devnet/testnet (version 1). Remove once mainnet runs a runtime that
        // includes it.
        pallet_randomness::migrations::MigrateRandomnessByEpochIndexV0ToV1<Runtime>,
        // Initialises `SupportedChainsCount`. Not version-gated, so it also works where the
        // pallet's storage version differs. Remove once every network runs a runtime that
        // includes it.
        pallet_supported_chains::chains_count::InitSupportedChainsCount<Runtime>,
        // Records the bond of attestors registered before `AttestorCollateral` existed. Remove
        // once every network runs a runtime that includes it (attestation storage version 3).
        pallet_attestation::migrations::BackfillAttestorCollateralV2ToV3<Runtime>,
        // NOTE: all other historical migrations are intentionally NOT registered:
        // - pallet_attestation::MigrateAttestationContinuityProofV0ToV1 and
        //   MigrateAttestorsCountV1ToV2: executed everywhere (on-chain storage version 2
        //   verified on devnet/testnet/mainnet, 2026-07-07).
        // - the one-time genesis-init migrations (`v1_init_operators`, kept in
        //   `migrations.rs` for reference): their data-absence guards are permanently
        //   satisfied on every network (operators membership is non-empty on
        //   devnet/testnet/mainnet), so they can never run again.
    );
    type PreInherents = ();
    type PostInherents = ();
    type PostTransactions = ();
    type RuntimeTask = RuntimeTask;
    /// Calls are dispatchable unless safe mode is on (only exempt pallets pass) or the call is
    /// paused with `TxPause`. Root calls bypass the filter.
    type BaseCallFilter = InsideBoth<SafeMode, TxPause>;
    /// Block & extrinsics weights: base values and limits.
    type BlockWeights = BlockWeights;
    /// The maximum length of a block (in bytes).
    type BlockLength = BlockLength;
    /// The ubiquitous origin type.
    type RuntimeOrigin = RuntimeOrigin;
    /// The aggregated dispatch type that is available for extrinsics.
    type RuntimeCall = RuntimeCall;
    /// The index type for storing how many extrinsics an account has signed.
    type Nonce = Nonce;
    /// The type for hashing blocks and tries.
    type Hash = Hash;
    /// The hashing algorithm used.
    type Hashing = BlakeTwo256;
    /// The identifier used to distinguish between accounts.
    type AccountId = AccountId;
    /// The lookup mechanism to get account ID from whatever is passed in dispatchers.
    type Lookup = NativeOrEvmAddressLookup;
    /// The block type.
    type Block = Block;
    /// Maximum number of block number to block hash mappings to keep (oldest pruned first).
    type BlockHashCount = BlockHashCount;
    /// The weight of database operations that the runtime can invoke.
    type DbWeight = RuntimeDbWeight;
    /// Version of the runtime.
    type Version = Version;
    /// Converts a module to the index of the module in `construct_runtime!`.
    ///
    /// This type is being generated by `construct_runtime!`.
    type PalletInfo = PalletInfo;
    /// The data to be stored in an account.
    type AccountData = pallet_balances::AccountData<Balance>;
    /// What to do if a new account is created.
    type OnNewAccount = ();
    /// What to do if an account is fully reaped from the system.
    type OnKilledAccount = ();
    /// Weight information for the extrinsics of this pallet.
    type SystemWeightInfo = ();
    /// This is used as an identifier of the chain. 42 is the generic substrate prefix.
    type SS58Prefix = SS58Prefix;
    /// The set code logic, just the default since we're not a parachain.
    type OnSetCode = ();
    type MaxConsumers = ConstU32<16>;
    type ExtensionsWeightInfo = ();
}

parameter_types! {
    pub const MaxAuthorities: u32 = 1000;

    pub const ReportLongevity: u64 =
        BondingDuration::get() as u64 * SessionsPerEra::get() as u64 * EpochDuration::get();

    // Equivocation reports are checked against the session range of the reported set id and
    // the one before it, so both entries must still be in `SetIdSession`. Keep one entry per
    // session over the bonding period, which is as far back as an offence can still be slashed.
    pub const MaxSetIdSessionEntries: u64 =
        BondingDuration::get() as u64 * SessionsPerEra::get() as u64;
}

impl pallet_grandpa::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = ();
    type MaxAuthorities = MaxAuthorities;
    type MaxNominators = MaxNominatorRewardedPerValidator;
    type MaxSetIdSessionEntries = MaxSetIdSessionEntries;
    type KeyOwnerProof = sp_session::MembershipProof;
    type EquivocationReportSystem =
        pallet_grandpa::EquivocationReportSystem<Self, Offences, Historical, ReportLongevity>;
}

parameter_types! {
    pub const MinimumPeriod: u64 = SLOT_DURATION / 2;
    pub storage EnableManualSeal: bool = false;
}

pub struct ConsensusOnTimestampSet<T>(PhantomData<T>);
impl<T: pallet_babe::Config> OnTimestampSet<T::Moment> for ConsensusOnTimestampSet<T> {
    fn on_timestamp_set(moment: T::Moment) {
        if EnableManualSeal::get() {
            return;
        }
        <pallet_babe::Pallet<T> as OnTimestampSet<T::Moment>>::on_timestamp_set(moment)
    }
}

impl pallet_timestamp::Config for Runtime {
    /// A timestamp: milliseconds since the unix epoch.
    type Moment = u64;
    type OnTimestampSet = ConsensusOnTimestampSet<Self>;
    type MinimumPeriod = MinimumPeriod;
    type WeightInfo = ();
}

parameter_types! {
    pub const ExistentialDeposit: u128 = 0;
    // For weight estimation, we assume that the most locks on an individual account will be 50.
    // This number may need to be adjusted in the future if this assumption no longer holds true.
    pub const MaxLocks: u32 = 50;
}

impl pallet_balances::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = pallet_balances::weights::SubstrateWeight<Self>;
    type Balance = Balance;
    type DustRemoval = ();
    type ExistentialDeposit = ExistentialDeposit;
    type AccountStore = System;
    type ReserveIdentifier = [u8; 8];
    type RuntimeHoldReason = RuntimeHoldReason;
    type MaxLocks = MaxLocks;
    type MaxReserves = ();
    type RuntimeFreezeReason = RuntimeFreezeReason;
    type FreezeIdentifier = RuntimeFreezeReason;
    type MaxFreezes = frame_support::traits::VariantCountOf<RuntimeFreezeReason>;
    type DoneSlashHandler = ();
}

parameter_types! {
    /// Executing a NO-OP `System::remarks` Extrinsic.
    pub const ExtrinsicBaseWeight: Weight =
        Weight::from_parts(WEIGHT_REF_TIME_PER_NANOS.saturating_mul(125_000), 0);
}

pub struct WeightToCtcFee<T>(PhantomData<T>);

impl<T: frame_system::Config> WeightToFeePolynomial for WeightToCtcFee<T> {
    type Balance = Balance;

    fn polynomial() -> frame_support::weights::WeightToFeeCoefficients<Self::Balance> {
        let p = CENTS;
        let q = 10 * Balance::from(ExtrinsicBaseWeight::get().ref_time());
        smallvec::smallvec![WeightToFeeCoefficient {
            degree: 1,
            negative: false,
            coeff_frac: Perbill::from_rational(p % q, q),
            coeff_integer: p / q,
        }]
    }
}

pub const TRANSACTION_BYTE_FEE: Balance = 10 * CENTS / 1_000;

parameter_types! {
    pub FeeMultiplier: Multiplier = Multiplier::one();
    pub const TransactionByteFee: Balance = TRANSACTION_BYTE_FEE;
}

impl pallet_transaction_payment::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type OnChargeTransaction = pallet_transaction_payment::FungibleAdapter<Balances, ()>;
    type OperationalFeeMultiplier = ConstU8<1u8>;
    type WeightToFee = WeightToCtcFee<Runtime>;
    type LengthToFee = ConstantMultiplier<u128, TransactionByteFee>;
    type FeeMultiplierUpdate = ConstFeeMultiplier<FeeMultiplier>;
    type WeightInfo = ();
}

impl pallet_sudo::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type RuntimeCall = RuntimeCall;
    type WeightInfo = pallet_sudo::weights::SubstrateWeight<Self>;
}

/// Whether a pallet stays callable during maintenance: neither safe mode nor `TxPause` blocks it.
///
/// These keep blocks produced and finalized and the admin path open. Inherent and unsigned calls
/// go through the call filter like signed ones:
/// - the mandatory inherents (`Timestamp`, `DynamicFee`): a filtered inherent halts the chain, and
///   safe mode can then neither expire nor be exited;
/// - `ImOnline` heartbeats, else validators look offline and get slashed;
/// - `Babe` and `Grandpa` equivocation reports, and `Session` keys;
/// - `System` (authorized upgrades), `Sudo` and the maintenance pallets themselves;
/// - `Multisig`, `Proxy` and `Scheduler`, which the sudo key acts through (see [`SUDO_DELAY`]). A
///   proxied call is still filtered itself, and only the sudo key can use the scheduler.
///
/// Maintenance operators can pause calls, and a pause never expires, so whatever the sudo key
/// acts through must be listed here, or a rogue operator could lock root out.
pub fn is_maintenance_exempt(pallet_name: &[u8]) -> bool {
    [
        <System as PalletInfoAccess>::name(),
        <Timestamp as PalletInfoAccess>::name(),
        <DynamicFee as PalletInfoAccess>::name(),
        <Babe as PalletInfoAccess>::name(),
        <Grandpa as PalletInfoAccess>::name(),
        <ImOnline as PalletInfoAccess>::name(),
        <Session as PalletInfoAccess>::name(),
        <Sudo as PalletInfoAccess>::name(),
        <Multisig as PalletInfoAccess>::name(),
        <Proxy as PalletInfoAccess>::name(),
        <Scheduler as PalletInfoAccess>::name(),
        <SafeMode as PalletInfoAccess>::name(),
        <TxPause as PalletInfoAccess>::name(),
        <MaintenanceOperators as PalletInfoAccess>::name(),
    ]
    .iter()
    .any(|name| name.as_bytes() == pallet_name)
}

/// Calls safe mode lets through: the exempt pallets, plus attestation commits so attestation
/// keeps up with the source chains while user transactions are stopped. `TxPause` can still
/// pause the commits.
pub struct SafeModeWhitelist;
impl Contains<RuntimeCall> for SafeModeWhitelist {
    fn contains(call: &RuntimeCall) -> bool {
        matches!(
            call,
            RuntimeCall::Attestation(pallet_attestation::Call::commit_attestation { .. })
        ) || is_maintenance_exempt(call.get_call_metadata().pallet_name.as_bytes())
    }
}

/// Calls `TxPause` refuses to pause.
pub struct TxPauseWhitelist;
impl Contains<pallet_tx_pause::RuntimeCallNameOf<Runtime>> for TxPauseWhitelist {
    fn contains((pallet_name, _): &pallet_tx_pause::RuntimeCallNameOf<Runtime>) -> bool {
        is_maintenance_exempt(pallet_name)
    }
}

parameter_types! {
    /// How long safe mode stays on after `force_enter`, and how much root's `force_extend` adds.
    /// It lifts itself when the time runs out, so a halt an operator starts ends without root
    /// unless the operator enters it again.
    pub const SafeModeDuration: BlockNumber = DAYS;
    pub const MaxMaintenanceOperators: u32 = 3;
}

/// Accounts that may run maintenance mode besides root. Root manages the list.
///
/// Kept apart from `Operators`: halting the network is a separate privilege from attestation
/// admin, so holding an `Operators` key does not let anyone stop the chain.
type MaintenanceOperatorsInstance = pallet_membership::Instance2;
impl pallet_membership::Config<MaintenanceOperatorsInstance> for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AddOrigin = frame_system::EnsureRoot<AccountId>;
    type RemoveOrigin = frame_system::EnsureRoot<AccountId>;
    type SwapOrigin = frame_system::EnsureRoot<AccountId>;
    type ResetOrigin = frame_system::EnsureRoot<AccountId>;
    type PrimeOrigin = frame_system::EnsureNever<AccountId>;
    type MembershipInitialized = ();
    type MembershipChanged = ();
    type MaxMembers = MaxMaintenanceOperators;
    type WeightInfo = pallet_membership::weights::SubstrateWeight<Self>;
}

/// Root or a `MaintenanceOperators` member: may enter safe mode and pause calls. Only root extends
/// safe mode or lifts a halt (safe mode exit, tx-pause unpause), so an operator can stop the
/// network but never reopen it or keep it stopped past `SafeModeDuration` in one go.
type EnsureRootOrMaintenanceOperator = frame_support::traits::EitherOfDiverse<
    frame_system::EnsureRoot<AccountId>,
    frame_system::EnsureSignedBy<MaintenanceOperators, AccountId>,
>;

/// [`EnsureRootOrMaintenanceOperator`] for safe mode's `force_enter`, which takes the duration as
/// the origin's success value.
type EnsureRootOrMaintenanceOperatorForSafeMode = frame_support::traits::EitherOf<
    frame_system::EnsureRootWithSuccess<AccountId, SafeModeDuration>,
    frame_support::traits::MapSuccess<
        frame_system::EnsureSignedBy<MaintenanceOperators, AccountId>,
        sp_runtime::traits::Replace<SafeModeDuration>,
    >,
>;

impl pallet_safe_mode::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Currency = Balances;
    type RuntimeHoldReason = RuntimeHoldReason;
    type WhitelistedCalls = SafeModeWhitelist;
    type EnterDuration = SafeModeDuration;
    type ExtendDuration = SafeModeDuration;
    // No deposits: nobody outside root and the maintenance operators can enter or extend.
    type EnterDepositAmount = ();
    type ExtendDepositAmount = ();
    type ReleaseDelay = ();
    type ForceEnterOrigin = EnsureRootOrMaintenanceOperatorForSafeMode;
    type ForceExtendOrigin = frame_system::EnsureRootWithSuccess<AccountId, SafeModeDuration>;
    type ForceExitOrigin = frame_system::EnsureRoot<AccountId>;
    type ForceDepositOrigin = frame_system::EnsureRoot<AccountId>;
    type Notify = ();
    type WeightInfo = pallet_safe_mode::weights::SubstrateWeight<Runtime>;
}

impl pallet_tx_pause::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type RuntimeCall = RuntimeCall;
    type PauseOrigin = EnsureRootOrMaintenanceOperator;
    type UnpauseOrigin = frame_system::EnsureRoot<AccountId>;
    type WhitelistedCalls = TxPauseWhitelist;
    type MaxNameLen = ConstU32<256>;
    type WeightInfo = pallet_tx_pause::weights::SubstrateWeight<Runtime>;
}

impl pallet_evm_chain_id::Config for Runtime {}

/// Block author as seen by the EVM (COINBASE, block beneficiary, priority-fee recipient).
///
/// The BABE author index is resolved to the validator's stash, and the stash's first 20 bytes are
/// used as the address. That is the address `EnsureAddressTruncated` lets the stash withdraw from
/// with `pallet_evm::withdraw`, so priority fees and value sent to COINBASE stay with the
/// validator. It does not depend on session keys, so it is unchanged across key rotation.
pub struct FindAuthorTruncated<F>(PhantomData<F>);
impl<F: FindAuthor<u32>> FindAuthor<H160> for FindAuthorTruncated<F> {
    fn find_author<'a, I>(digests: I) -> Option<H160>
    where
        I: 'a + IntoIterator<Item = (ConsensusEngineId, &'a [u8])>,
    {
        let stash = pallet_session::FindAccountFromAuthorIndex::<Runtime, F>::find_author(digests)?;
        Some(H160::from_slice(&AsRef::<[u8; 32]>::as_ref(&stash)[0..20]))
    }
}

/// EVM gas available per block. Held UNIFORM at 75_000_000 across all profiles by
/// requirement — this is the value external tooling and integrators calibrate against,
/// so it must not vary per profile.
///
/// `WeightPerGas` is NOT held constant; it is derived from this cap together with the
/// (profile-gated) compute budget as
/// `NORMAL_DISPATCH_RATIO * WEIGHT_MILLISECS_PER_BLOCK * WEIGHT_REF_TIME_PER_MILLIS
/// / BLOCK_GAS_LIMIT` (see below). Because `WEIGHT_MILLISECS_PER_BLOCK` is gated
/// (5000/1666/1666 ms) while this cap is fixed, the derived gas->weight price varies
/// per profile — ~50_000 ref_time/gas in prod vs ~16_660 under fast/devnet — which is
/// exactly what keeps a full 75M-gas block consistent with each profile's normal
/// dispatch weight budget (3.75e12 in prod, 1.2495e12 under fast/devnet). Deviating
/// from the derived value would desync the gas and weight limits and cause
/// "block weight exceeded" drops.
const BLOCK_GAS_LIMIT: u64 = 75_000_000;
const MAX_POV_SIZE: u64 = 5 * 1024 * 1024;
/// The maximum storage growth per block in bytes.
const MAX_STORAGE_GROWTH: u64 = 400 * 1024;

/// Run the EVM at the Osaka hard fork, matching Ethereum mainnet's opcode and gas semantics.
///
/// `pallet_evm::Config::config()` would default to whatever hard fork our Frontier fork ships,
/// which is Osaka today; naming it here makes the choice explicit rather than incidental, so a
/// future Frontier bump cannot move consensus gas pricing under us without a deliberate edit.
///
/// Relative to the Cancun pin this replaces, Osaka turns on three EIPs:
///
/// - EIP-7702 (`has_eip_7702`): type-4 SetCode transactions. Under Cancun these were accepted
///   and mined but their authorization lists were silently dropped, because the stack executor
///   only applies them behind this flag.
/// - EIP-7623 (`has_eip_7623`): the calldata floor, `21000 + 10*zero + 40*non_zero`, charged as
///   `max(actual, floor)` and hard-rejected when a transaction's gas *limit* falls below it.
///   Ordinary traffic is unaffected (the floor only binds when execution is cheaper than
///   `6*zero + 24*non_zero`), but it roughly doubles the cost of the calldata-heavy,
///   compute-light precompile paths and caps a single all-non-zero verifier message at ~1.79MB
///   within BLOCK_GAS_LIMIT, down from ~3.76MB.
/// - EIP-7939 (`has_eip_7939`): the CLZ opcode. Purely additive.
///
/// This is consensus-affecting: it must ship as a runtime upgrade under a new `spec_version`,
/// never inside a rebuild that reuses the current one.
static EVM_CONFIG: fp_evm::Config = fp_evm::Config::osaka();

parameter_types! {
    pub BlockGasLimit: U256 = U256::from(BLOCK_GAS_LIMIT);
    pub const GasLimitPovSizeRatio: u64 = BLOCK_GAS_LIMIT.saturating_div(MAX_POV_SIZE);
    pub const GasLimitStorageGrowthRatio: u64 = BLOCK_GAS_LIMIT.saturating_div(MAX_STORAGE_GROWTH);
    pub PrecompilesValue: GluwaPrecompiles<Runtime> = GluwaPrecompiles::<Runtime>::new();
    pub WeightPerGas: Weight = Weight::from_parts(weight_per_gas(BLOCK_GAS_LIMIT, NORMAL_DISPATCH_RATIO, WEIGHT_MILLISECS_PER_BLOCK), 0);
}

impl pallet_evm::Config for Runtime {
    type FeeCalculator = BaseFee;
    type GasWeightMapping = pallet_evm::FixedGasWeightMapping<Self>;
    type WeightPerGas = WeightPerGas;
    type BlockHashMapping = pallet_ethereum::EthereumBlockHashMapping<Self>;
    /// `EVM.call`, `EVM.create` and `EVM.create2` are Root only: the EVM is reached by signed
    /// accounts only through Ethereum transactions, so only an Ethereum signature acts as an
    /// EVM address.
    type CallOrigin = pallet_evm::EnsureAddressRoot<AccountId>;
    type WithdrawOrigin = evm_origin::EnsureAddressTruncatedRestricted;
    type AddressMapping = AddressMapping;
    type Currency = Balances;
    type PrecompilesType = GluwaPrecompiles<Self>;
    type PrecompilesValue = PrecompilesValue;
    type ChainId = EVMChainId;
    type BlockGasLimit = BlockGasLimit;
    type Runner = pallet_evm::runner::stack::Runner<Self>;
    type OnChargeTransaction = ();
    type OnCreate = ();
    type FindAuthor = FindAuthorTruncated<Babe>;
    type GasLimitPovSizeRatio = GasLimitPovSizeRatio;
    type Timestamp = Timestamp;
    type WeightInfo = pallet_evm::weights::SubstrateWeight<Self>;
    type GasLimitStorageGrowthRatio = GasLimitStorageGrowthRatio;
    type AccountProvider = FrameSystemAccountProvider<Runtime>;
    type CreateOriginFilter = ();
    type CreateInnerOriginFilter = ();

    fn config() -> &'static fp_evm::Config {
        &EVM_CONFIG
    }
}

parameter_types! {
    pub const PostBlockAndTxnHashes: PostLogContent = PostLogContent::BlockAndTxnHashes;
}

impl pallet_ethereum::Config for Runtime {
    type StateRoot = pallet_ethereum::IntermediateStateRoot<Self::Version>;
    type PostLogContent = PostBlockAndTxnHashes;
    type ExtraDataLength = ConstU32<30>;
    type EthereumWeightInfo = weights::EthereumWeightInfo;
}

parameter_types! {
    pub BoundDivision: U256 = U256::from(1024);
}

impl pallet_dynamic_fee::Config for Runtime {
    type MinGasPriceBoundDivisor = BoundDivision;
}

parameter_types! {
    pub DefaultBaseFeePerGas: U256 = U256::from(1_000_000_000);
    pub DefaultElasticity: Permill = Permill::from_parts(125_000);
    pub const MaxExposurePageSize: u32 = 512;
    pub const MaxControllersInDeprecationBatch: u32 = 751;
}

pub struct BaseFeeThreshold;
impl pallet_base_fee::BaseFeeThreshold for BaseFeeThreshold {
    fn lower() -> Permill {
        Permill::zero()
    }
    fn ideal() -> Permill {
        Permill::from_parts(500_000)
    }
    fn upper() -> Permill {
        Permill::from_parts(1_000_000)
    }
}

impl pallet_base_fee::Config for Runtime {
    type Threshold = BaseFeeThreshold;
    type DefaultBaseFeePerGas = DefaultBaseFeePerGas;
    type DefaultElasticity = DefaultElasticity;
}

impl pallet_hotfix_sufficients::Config for Runtime {
    type AddressMapping = AddressMapping;
    type WeightInfo = pallet_hotfix_sufficients::weights::SubstrateWeight<Self>;
}

// 1 in 4 blocks (on average, not counting collisions) will be primary babe blocks.
// The choice of is done in accordance to the slot duration and expected target
// block time, for safely resisting network delays of maximum two seconds.
// <https://research.web3.foundation/en/latest/polkadot/block-production/Babe.html#-6.-practical-results>
pub const PRIMARY_PROBABILITY: (u64, u64) = (1, 4);

pub const BABE_GENESIS_EPOCH_CONFIG: sp_consensus_babe::BabeEpochConfiguration =
    sp_consensus_babe::BabeEpochConfiguration {
        c: PRIMARY_PROBABILITY,
        allowed_slots: sp_consensus_babe::AllowedSlots::PrimaryAndSecondaryVRFSlots,
    };

impl pallet_babe::Config for Runtime {
    type EpochDuration = EpochDuration;
    type ExpectedBlockTime = ExpectedBlockTime;
    type EpochChangeTrigger = pallet_babe::ExternalTrigger;
    type KeyOwnerProof = sp_session::MembershipProof;
    type EquivocationReportSystem =
        pallet_babe::EquivocationReportSystem<Self, Offences, Historical, ReportLongevity>;
    type WeightInfo = ();
    type MaxAuthorities = MaxAuthorities;
    type DisabledValidators = Session;
    type MaxNominators = MaxNominatorRewardedPerValidator;
}

impl pallet_session::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type ValidatorId = AccountId;
    type ValidatorIdOf = sp_runtime::traits::ConvertInto;
    type ShouldEndSession = Babe;
    type NextSessionRotation = Babe;
    type SessionManager = pallet_session::historical::NoteHistoricalRoot<Self, Staking>;
    type SessionHandler = <opaque::SessionKeys as OpaqueKeys>::KeyTypeIdProviders;
    type Keys = opaque::SessionKeys;
    type WeightInfo = ();
    type DisablingStrategy = pallet_session::disabling::UpToLimitDisablingStrategy;
    type Currency = Balances;
    type KeyDeposit = ConstU128<0>;
}

parameter_types! {
    // Two sessions in an era (24 hours).
    pub const SessionsPerEra: SessionIndex = 2; 	// Q: how many sessions per era?

    // 7 eras for unbonding (7 days).
    //
    // The fast-runtime arm is the only one that differs, and nothing deployable is built
    // with that feature: release.yml builds mainnet and testnet with `--features
    // metadata-hash` and devnet with `--features devnet,metadata-hash`, chainspec.yml and
    // runtime-upgrade.yml build plain `--release`, so all three deployed environments take
    // the 7 here. `fast-runtime` is opt-in (it is not in either crate's `default`) and the
    // only builds that opt in are ci.yml's node-for-testing, proof-gen-api-server and
    // cache-warm -- none of which ships anywhere.
    //
    // It is worth shortening because under fast-runtime an era is two epochs of fifteen
    // blocks, so at 5s per block a 7-era unbonding period is a real 17.5 minutes that
    // integration tests have to sit through before they can assert anything about
    // withdrawing. Measured on usc-dev, that single wait is 1158s of the
    // `integration-test-cli` job, which is 39-43% of its remaining wall clock.
    //
    // Note for whoever edits this comment next: .github/check-for-changes-in-epoch-duration.sh
    // greps the raw diff for the epoch and block-time constant names, so spelling any of them
    // out here fails the `danger-will-brick-the-blockchain` job even in a comment. Describe
    // them in prose instead.
    pub const BondingDuration: sp_staking::EraIndex = prod_devnet_fast!(7, 7, 2);

    // 6 eras in which slashes can be cancelled (6 days).
    //
    // Tracks the arm above: pallet_staking's integrity_test asserts
    // `SlashDeferDuration < BondingDuration`, so this cannot be left at 6 while the
    // fast-runtime bonding duration is 2. The assertion means a mismatched pair fails
    // loudly at startup rather than misbehaving.
    pub const SlashDeferDuration: sp_staking::EraIndex = prod_devnet_fast!(6, 6, 1);

    /// Setup election pallet to support maximum winners upto 2000. This will mean Staking Pallet
    /// cannot have active validators higher than this count.
    pub const MaxActiveValidators: u32 = 2000; // Q: max validators

    pub const MaxNominatorRewardedPerValidator: u32 = 512; // Q: max nominators rewarded per validator
    pub const OffendingValidatorsThreshold: Perbill = Perbill::from_percent(17); // Q: offending validators threshold
}

pub struct StakingBenchmarkingConfig;
impl pallet_staking::BenchmarkingConfig for StakingBenchmarkingConfig {
    type MaxValidators = ConstU32<1000>;
    type MaxNominators = ConstU32<1000>;
}

pub const CTC: Balance = 1_000_000_000_000_000_000;

const CTC_REWARD_PER_BLOCK: Balance = 2 * CTC;

pub struct EraPayout;
impl pallet_staking::EraPayout<Balance> for EraPayout {
    fn era_payout(
        _total_staked: Balance,
        _total_issuance: Balance,
        _era_duration_millis: u64,
    ) -> (Balance, Balance) {
        (
            CTC_REWARD_PER_BLOCK
                * (EPOCH_DURATION_IN_BLOCKS as Balance)
                * (SessionsPerEra::get() as Balance),
            0,
        )
    }
}

impl pallet_staking::Config for Runtime {
    type Currency = Balances;
    type CurrencyBalance = Balance;
    type UnixTime = Timestamp;
    type CurrencyToVote = sp_staking::currency_to_vote::U128CurrencyToVote;
    type ElectionProvider =
        frame_election_provider_support::onchain::OnChainExecution<OnChainSeqPhragmen>;
    type GenesisElectionProvider = Self::ElectionProvider;
    type RewardRemainder = ();
    type RuntimeEvent = RuntimeEvent;
    type Slash = (); // burn slashed funds
    type Reward = ();
    type SessionsPerEra = SessionsPerEra;
    type BondingDuration = BondingDuration;
    type SlashDeferDuration = SlashDeferDuration;
    type AdminOrigin = frame_system::EnsureRoot<Self::AccountId>;
    type SessionInterface = Self;
    type EraPayout = EraPayout;
    type NextNewSession = Session;
    type VoterList = VoterList;
    type TargetList = pallet_staking::UseValidatorsMap<Self>;
    type MaxUnlockingChunks = frame_support::traits::ConstU32<32>;
    type HistoryDepth = frame_support::traits::ConstU32<84>;
    type BenchmarkingConfig = StakingBenchmarkingConfig;
    type WeightInfo = pallet_staking::weights::SubstrateWeight<Runtime>;
    type NominationsQuota = pallet_staking::FixedNominationsQuota<16>;
    // Nomination pools track staking events (`on_slash`, `on_withdraw`) to keep their
    // sub-pool balances and `TotalValueLocked` in sync with staking.
    type EventListeners = NominationPools;
    type MaxExposurePageSize = MaxExposurePageSize;
    type MaxControllersInDeprecationBatch = MaxControllersInDeprecationBatch;
    type OldCurrency = Balances;
    type RuntimeHoldReason = RuntimeHoldReason;
    type MaxValidatorSet = MaxActiveValidators;
    type Filter = frame_support::traits::Nothing;
}

pub type OnChainAccuracy = sp_runtime::Perbill;

parameter_types! {
    /// We take the top 12500 nominators as electing voters..
    pub const MaxElectingVoters: u32 = 12_500; // Q: how many nominators can vote?
    /// ... and all of the validators as electable targets. Whilst this is the case, we cannot and
    /// shall not increase the size of the validator intentions.
    pub const MaxElectableTargets: u16 = u16::MAX;

    pub ElectionBounds: frame_election_provider_support::bounds::ElectionBounds = frame_election_provider_support::bounds::ElectionBoundsBuilder::default().voters_count(MaxElectingVoters::get().into()).targets_count((MaxElectableTargets::get() as u32).into()).build();
}

pub struct OnChainSeqPhragmen;
impl frame_election_provider_support::onchain::Config for OnChainSeqPhragmen {
    type System = Runtime;
    type Solver = frame_election_provider_support::SequentialPhragmen<AccountId, OnChainAccuracy>;
    type DataProvider = Staking;
    type WeightInfo = ();
    type Bounds = ElectionBounds;
    type Sort = frame_support::traits::ConstBool<true>;
    type MaxBackersPerWinner = ConstU32<{ u32::MAX }>;
    type MaxWinnersPerPage = MaxActiveValidators;
}

parameter_types! {
    pub const BagThresholds: &'static [u64] = &output::THRESHOLDS;
}

type VoterBagsListInstance = pallet_bags_list::Instance1;
impl pallet_bags_list::Config<VoterBagsListInstance> for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type ScoreProvider = Staking;
    type WeightInfo = ();
    type BagThresholds = BagThresholds;
    type Score = u64;
    type MaxAutoRebagPerBlock = ConstU32<0>;
}

impl session_historical::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type FullIdentification = pallet_staking::Exposure<AccountId, Balance>;
    type FullIdentificationOf = pallet_staking::DefaultExposureOf<Runtime>;
}

impl pallet_offences::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type OnOffenceHandler = Staking;
    type IdentificationTuple = pallet_session::historical::IdentificationTuple<Self>;
}

impl pallet_authorship::Config for Runtime {
    type FindAuthor = pallet_session::FindAccountFromAuthorIndex<Self, Babe>;
    type EventHandler = (Staking, ImOnline);
}

parameter_types! {
    pub const ImOnlineUnsignedPriority: TransactionPriority = TransactionPriority::MAX;
    pub const MaxKeys: u32 = 10_000;
    pub const MaxPeerInHeartbeats: u32 = 10_000;
    pub const MaxPeerDataEncodingSize: u32 = 1_000;
}

impl pallet_im_online::Config for Runtime {
    type AuthorityId = ImOnlineId;
    type RuntimeEvent = RuntimeEvent;
    type ValidatorSet = Historical;
    type NextSessionRotation = Babe;
    type ReportUnresponsiveness = Offences;
    type UnsignedPriority = ImOnlineUnsignedPriority;
    type WeightInfo = ();
    type MaxKeys = MaxKeys;
    type MaxPeerInHeartbeats = MaxPeerInHeartbeats;
}

impl frame_system::offchain::SigningTypes for Runtime {
    type Public = Signer;
    type Signature = Signature;
}

impl<C> frame_system::offchain::CreateTransactionBase<C> for Runtime
where
    RuntimeCall: From<C>,
{
    type Extrinsic = UncheckedExtrinsic;
    type RuntimeCall = RuntimeCall;
}

impl<LocalCall> frame_system::offchain::CreateBare<LocalCall> for Runtime
where
    RuntimeCall: From<LocalCall>,
{
    fn create_bare(call: RuntimeCall) -> UncheckedExtrinsic {
        UncheckedExtrinsic::new_bare(call)
    }
}

impl pallet_utility::Config for Runtime {
    type PalletsOrigin = OriginCaller;
    type RuntimeCall = RuntimeCall;
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = ();
}

parameter_types! {
    // Reserved from the account that opens a multisig operation, refunded on execution/cancel.
    pub const MultisigDepositBase: Balance = 10 * CENTS;
    pub const MultisigDepositFactor: Balance = CENTS;
    pub const MaxSignatories: u32 = 20;
}

impl pallet_multisig::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type RuntimeCall = RuntimeCall;
    type Currency = Balances;
    type DepositBase = MultisigDepositBase;
    type DepositFactor = MultisigDepositFactor;
    type MaxSignatories = MaxSignatories;
    type WeightInfo = pallet_multisig::weights::SubstrateWeight<Runtime>;
    type BlockNumberProvider = frame_system::Pallet<Runtime>;
}

parameter_types! {
    pub const ProxyDepositBase: Balance = CENTS;
    pub const ProxyDepositFactor: Balance = CENTS;
    pub const MaxProxies: u32 = 64;
    pub const MaxPending: u32 = 64;
    pub const AnnouncementDepositBase: Balance = CENTS;
    pub const AnnouncementDepositFactor: Balance = CENTS;

}

impl pallet_proxy::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type Currency = Balances;
    type WeightInfo = ();
    type RuntimeCall = RuntimeCall;
    type ProxyDepositBase = ProxyDepositBase; // TODO: proxy deposit base?
    type MaxProxies = MaxProxies; // TODO: max proxies?
    type MaxPending = MaxPending; // TODO: max pending?
    type ProxyDepositFactor = ProxyDepositFactor; // TODO: proxy deposit factor?
    type CallHasher = BlakeTwo256;
    type AnnouncementDepositBase = AnnouncementDepositBase;
    type AnnouncementDepositFactor = AnnouncementDepositFactor;
    type ProxyType = ProxyFilter;
    type BlockNumberProvider = frame_system::Pallet<Runtime>;
}

/// How long a root call waits, publicly visible on-chain, before it runs.
///
/// The sudo key is meant to be a pure proxy account with two delegates and no others: a multisig
/// with [`ProxyFilter::Timelock`], which can only schedule calls this far ahead, and a
/// higher-threshold one with [`ProxyFilter::Emergency`], which uses the sudo pallet without the
/// wait. The scheduler runs a call as the account that scheduled it, so `Sudo::sudo` works there.
pub const SUDO_DELAY: BlockNumber = 3 * DAYS;

/// The current sudo key, as a member set for `EnsureSignedBy`.
pub struct SudoKey;
impl SortedMembers<AccountId> for SudoKey {
    fn sorted_members() -> Vec<AccountId> {
        pallet_sudo::Key::<Runtime>::get().into_iter().collect()
    }
}

parameter_types! {
    pub MaxSchedulerWeight: Weight = Perbill::from_percent(80) * MAXIMUM_BLOCK_WEIGHT;
}

impl pallet_scheduler::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type RuntimeOrigin = RuntimeOrigin;
    type PalletsOrigin = OriginCaller;
    type RuntimeCall = RuntimeCall;
    type MaximumWeight = MaxSchedulerWeight;
    type ScheduleOrigin = frame_system::EnsureSignedBy<SudoKey, AccountId>;
    type OriginPrivilegeCmp = EqualPrivilegeOnly;
    type MaxScheduledPerBlock = ConstU32<50>;
    type WeightInfo = pallet_scheduler::weights::SubstrateWeight<Runtime>;
    type Preimages = Preimage;
    type BlockNumberProvider = System;
}

parameter_types! {
    pub const PreimageBaseDeposit: Balance = deposit(1, 0);
    pub const PreimageByteDeposit: Balance = deposit(0, 1);
    pub const PreimageHoldReason: RuntimeHoldReason =
        RuntimeHoldReason::Preimage(pallet_preimage::HoldReason::Preimage);
}

/// Stores scheduled calls longer than the 128 bytes the scheduler keeps inline.
impl pallet_preimage::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = pallet_preimage::weights::SubstrateWeight<Runtime>;
    type Currency = Balances;
    type ManagerOrigin = frame_system::EnsureRoot<AccountId>;
    // Anyone can note a preimage, so storing one takes a deposit.
    type Consideration = HoldConsideration<
        AccountId,
        Balances,
        PreimageHoldReason,
        LinearStoragePrice<PreimageBaseDeposit, PreimageByteDeposit, Balance>,
    >;
}

#[derive(
    Default,
    Encode,
    Decode,
    DecodeWithMemTracking,
    parity_scale_codec::MaxEncodedLen,
    PartialEq,
    Eq,
    Clone,
    Copy,
    Debug,
    scale_info::TypeInfo,
    PartialOrd,
    Ord,
)]
pub enum ProxyFilter {
    #[default]
    All,
    NonTransfer,
    Staking,
    // Stored on-chain by index: append new variants.
    /// Schedule any call at least [`SUDO_DELAY`] ahead, or cancel one.
    Timelock,
    /// Use the sudo pallet, except `remove_key`, or cancel a scheduled call, without the delay.
    Emergency,
}

impl InstanceFilter<RuntimeCall> for ProxyFilter {
    fn filter(&self, call: &RuntimeCall) -> bool {
        match self {
            ProxyFilter::All => true,
            ProxyFilter::Staking => matches!(
                call,
                RuntimeCall::Staking(_)
                    | RuntimeCall::Session(_)
                    | RuntimeCall::Utility(_)
                    | RuntimeCall::VoterList(_)
            ),
            ProxyFilter::NonTransfer => matches!(
                call,
                RuntimeCall::Grandpa(_)
                    | RuntimeCall::ImOnline(_)
                    | RuntimeCall::Proxy(_)
                    | RuntimeCall::Session(_)
                    | RuntimeCall::Staking(_)
                    | RuntimeCall::System(_)
                    | RuntimeCall::Timestamp(_)
                    | RuntimeCall::Utility(_)
                    | RuntimeCall::VoterList(_)
            ),
            ProxyFilter::Timelock => match call {
                RuntimeCall::Scheduler(pallet_scheduler::Call::schedule_after {
                    after,
                    maybe_periodic: None,
                    ..
                }) => *after >= SUDO_DELAY,
                RuntimeCall::Scheduler(pallet_scheduler::Call::cancel { .. }) => true,
                _ => false,
            },
            ProxyFilter::Emergency => match call {
                RuntimeCall::Scheduler(pallet_scheduler::Call::cancel { .. }) => true,
                // Guards against a slip, not an attacker: root can still clear the key.
                RuntimeCall::Sudo(pallet_sudo::Call::remove_key {}) => false,
                RuntimeCall::Sudo(_) => true,
                _ => false,
            },
        }
    }

    fn is_superset(&self, o: &Self) -> bool {
        match (self, o) {
            (ProxyFilter::All, _) => true,
            (ProxyFilter::NonTransfer, ProxyFilter::Staking) => true,
            (a, b) if a == b => true,
            _ => false,
        }
    }
}

pub const CENTS: Balance = CTC / 100;
pub const MICROCTC: Balance = CTC / 1_000_000;

pub const fn deposit(items: u32, bytes: u32) -> Balance {
    items as Balance * 2_000 * CENTS + (bytes as Balance) * 100 * MICROCTC
}

parameter_types! {
    pub const BasicDeposit: Balance = CENTS;
    pub const SubAccountDeposit: Balance = CENTS;
    pub const MaxSubAccounts: u32 = 10;
    pub const MaxRegistrars: u32 = 15;
    pub const ByteDeposit: Balance = deposit(0, 1); //todo ???
    pub const MaxAdditionalFields: u32 = 100;
}

impl pallet_identity::Config for Runtime {
    type Currency = Balances;
    type BasicDeposit = BasicDeposit;
    type SubAccountDeposit = SubAccountDeposit;
    type MaxSubAccounts = MaxSubAccounts;
    type MaxRegistrars = MaxRegistrars;
    type RuntimeEvent = RuntimeEvent;
    type ForceOrigin = frame_system::EnsureRoot<AccountId>;
    type RegistrarOrigin = frame_system::EnsureRoot<AccountId>;
    type Slashed = ();
    type WeightInfo = ();
    type ByteDeposit = ByteDeposit;
    type IdentityInformation = pallet_identity::legacy::IdentityInfo<MaxAdditionalFields>;
    type OffchainSignature = sp_runtime::MultiSignature;
    type SigningPublicKey = <sp_runtime::MultiSignature as Verify>::Signer;
    type UsernameAuthorityOrigin = frame_system::EnsureRoot<Self::AccountId>;
    type PendingUsernameExpiration = ConstU32<{ 7 * DAYS }>;
    type MaxSuffixLength = ConstU32<7>;
    type MaxUsernameLength = ConstU32<32>;
    type UsernameDeposit = ConstU128<0>;
    type UsernameGracePeriod = ConstU32<{ 30 * DAYS }>;
    #[cfg(feature = "runtime-benchmarks")]
    type BenchmarkHelper = ();
}

parameter_types! {
    pub const FastUnstakeDeposit: Balance = CENTS;
    pub const FastUnstakeBatchSize: u32 = 100;
    pub const MaxErasToCheckPerBlock: u32 = 100;
}

impl pallet_fast_unstake::Config for Runtime {
    type BatchSize = FastUnstakeBatchSize;
    type Currency = Balances;
    type ControlOrigin = frame_system::EnsureRoot<AccountId>;
    type Deposit = FastUnstakeDeposit;
    type RuntimeEvent = RuntimeEvent;
    type MaxErasToCheckPerBlock = MaxErasToCheckPerBlock;
    type WeightInfo = ();
    type Staking = Staking;
}

parameter_types! {
    pub const NomPoolsPalletId: PalletId = PalletId(*b"ctcnopls");
    pub const MaxPointsToBalance: u8 = 100;
    pub const PostUnbondingPoolsWindow: u32 = 4;
}

pub struct BalanceToU256;

impl Convert<Balance, U256> for BalanceToU256 {
    fn convert(x: Balance) -> U256 {
        U256::from(x)
    }
}

pub struct U256ToBalance;

impl Convert<U256, Balance> for U256ToBalance {
    fn convert(x: U256) -> Balance {
        x.saturated_into()
    }
}

impl pallet_nomination_pools::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = ();
    type Currency = Balances;
    type RewardCounter = sp_runtime::FixedU128;
    type PalletId = NomPoolsPalletId;
    type MaxPointsToBalance = MaxPointsToBalance;
    type BalanceToU256 = BalanceToU256;
    type U256ToBalance = U256ToBalance;
    type PostUnbondingPoolsWindow = PostUnbondingPoolsWindow;
    type MaxMetadataLen = ConstU32<256>;
    type MaxUnbonding = <Self as pallet_staking::Config>::MaxUnlockingChunks;
    type AdminOrigin = frame_system::EnsureRoot<Self::AccountId>;
    #[allow(deprecated)]
    type StakeAdapter = pallet_nomination_pools::adapter::TransferStake<Self, Staking>;
    type RuntimeFreezeReason = RuntimeFreezeReason;
    type BlockNumberProvider = frame_system::Pallet<Runtime>;
    type Filter = frame_support::traits::Nothing;
}

parameter_types! {
    pub const DefaultAttestationsPerCheckpoint: u32 = 10;
    /// Ceiling for the per-chain checkpoint interval settable via
    /// `set_attestations_per_checkpoint` / chain registration.
    pub const MaxAttestationCheckpointInterval: u32 = 1_000;
    pub const DefaultAttestationInterval: u64 = 10;
    /// Ceiling for the per-chain attestation interval; keeps `max_roots` in continuity-proof
    /// validation from being inflated past what `OversizedContinuityProof` is meant to catch.
    pub const MaxChainAttestationInterval: u64 = 10_000;
    /// Does not affect quorum — see `TargetSampleSize`'s storage docs. Set at RFC-0174's ~120
    /// floor so the default records where committee sortition would start to matter.
    pub const DefaultTargetSampleSize: u32 = 120;
    /// The default maximum catchup bound, expressed in **blocks**.
    /// During catchup (e.g. bootstrap or recovery from a stall),
    /// each attestation's continuity proof spans at most this many
    /// blocks, bounding proof size to protect runtime validation.
    pub const DefaultMaxCatchup: u32 = 500;
    /// Ceiling for the per-chain `MaxCatchup`. A catch-up commit's declared weight grows with it,
    /// and must fit the smallest `Normal` extrinsic limit; `integrity_test` checks that.
    pub const MaxCatchupCeiling: u32 = 2_000;
    /// Per-chain ceiling on the attestor set (`MaxAttestationNodes`).
    ///
    /// Sits below RFC-0174's ~120 committee-sortition floor, so a committee large enough to need
    /// sampling cannot form. Raising it past ~120 is the trigger to revisit RFC-0174.
    pub const MaxAttestors: u32 = 100;
    pub const CommittmentInterval: u64 = 1000;
    pub const DefaultMinBondRequirement: u128 = 100_000_000_000_000_000_000; // 100 units
    pub const MaxAttestationsPerBlock: u32 = 10;
    pub const MaxCheckpointingQueueLen: u32 = 2048;
    // Attestation retention duration should result in attestations being retained
    // for a period >= proof submission latency.
    // Proof submission latency means the time it takes for the Oracle user to request
    // proofs from the proof gen server + the time it takes to formulate theier query
    // with said proofs and submit it. 10 attestation lengths worth of retention
    // should be more than enough buffer.
    // With 6s source chain block time, 10 attestations = 10 minutes
    pub const DefaultAttestationRetentionDuration: u32 = 10;
    pub const MaxCheckpointsImportedPerCall: u32 = 100;
    pub const DefaultAttestationChainGenesisBlockNumber: u64 = 0;
}

// Ensure origin for members of the Operators membership.
type EnsureOperators = frame_system::EnsureSignedBy<Operators, AccountId>;
// Ensure origin for either root or members of the Operators membership.
type EnsureRootOrOperators =
    frame_support::traits::EitherOfDiverse<frame_system::EnsureRoot<AccountId>, EnsureOperators>;

impl pallet_attestation::Config for Runtime {
    type DefaultAttestationsPerCheckpoint = DefaultAttestationsPerCheckpoint;
    type MaxAttestationCheckpointInterval = MaxAttestationCheckpointInterval;
    type DefaultAttestationInterval = DefaultAttestationInterval;
    type MaxChainAttestationInterval = MaxChainAttestationInterval;
    type DefaultTargetSampleSize = DefaultTargetSampleSize;
    type DefaultMaxCatchup = DefaultMaxCatchup;
    type MaxCatchupCeiling = MaxCatchupCeiling;
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = pallet_attestation::weights::WeightInfo<Runtime>;
    // TODO make this setting useful
    type MaxAttestationNodes = MaxAttestors;
    type CommittmentInterval = CommittmentInterval;
    type BlsSignature = [u8; 42];
    type SupportedChains = SupportedChains;
    // Forced elections are labelled with the same epoch index the epoch hook receives.
    type CurrentEpochIndex = pallet_randomness::EpochIndex<Runtime>;
    type Currency = Balances;
    type CurrencyBalance = Balance;
    type DefaultMinBondRequirement = DefaultMinBondRequirement;
    type MaxUnlockingChunks = ConstU32<5>;
    type BondingDuration = ConstU32<2>;
    type Staking = Staking;
    type Reward = ();
    type MaxAttestationsPerBlock = MaxAttestationsPerBlock;
    type MaxCheckpointingQueueLen = MaxCheckpointingQueueLen;
    type DefaultAttestationRetentionDuration = DefaultAttestationRetentionDuration;
    type MaxCheckpointsImportedPerCall = MaxCheckpointsImportedPerCall;
    type DefaultAttestationChainGenesisBlockNumber = DefaultAttestationChainGenesisBlockNumber;
    type OperatorsOrigin = EnsureRootOrOperators;
}

parameter_types! {
    pub const DefaultMaturityStrategy: &'static str = MATURITY_EVM_SAFE;
    /// Ceiling on registered chains. The epoch hook elects attestors for every chain in one
    /// mandatory block, so `MaxSupportedChains` x `MaxAttestors` bounds that work; see the
    /// `epoch_hook_worst_case_fits_block` test before raising either.
    pub const MaxSupportedChains: u32 = 32;
}

impl pallet_supported_chains::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = pallet_supported_chains::weights::WeightInfo<Runtime>;
    type EventListeners = Attestation;
    type ElectionPolicy = pallet_attestation::AttestorElectionPolicy;
    type ChainRegistrationHandler = pallet_attestation::Pallet<Runtime>;
    type DefaultMaturityStrategy = DefaultMaturityStrategy;
    type OperatorsOrigin = EnsureRootOrOperators;
    type MaxSupportedChains = MaxSupportedChains;
}

parameter_types! {
    /// Maximum number of epoch-indexed randomness entries retained on chain. Once full,
    /// inserting a new epoch evicts the oldest entry. Adjust to taste.
    pub const MaxRandomnessEntries: u32 = 5;
}

impl pallet_randomness::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type WeightInfo = pallet_randomness::weights::WeightInfo<Runtime>;
    type EventListeners = Attestation;
    type MaxRandomnessEntries = MaxRandomnessEntries;
}

parameter_types! {
    pub const MaxOperators: u32 = 5;
}

// Operators membership instance. Only the sudo account can add/remove members, and there can be at most 5 members.
// This membership is used to control certain operations in the Attestation and SupportedChains pallets.
type OperatorsInstance = pallet_membership::Instance1;
impl pallet_membership::Config<OperatorsInstance> for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type AddOrigin = frame_system::EnsureRoot<AccountId>;
    type RemoveOrigin = frame_system::EnsureRoot<AccountId>;
    type SwapOrigin = frame_system::EnsureRoot<AccountId>;
    type ResetOrigin = frame_system::EnsureRoot<AccountId>;
    type PrimeOrigin = frame_system::EnsureNever<AccountId>;
    type MembershipInitialized = ();
    type MembershipChanged = ();
    type MaxMembers = MaxOperators;
    type WeightInfo = pallet_membership::weights::SubstrateWeight<Self>;
}

parameter_types! {
    pub MbmServiceWeight: Weight = Perbill::from_percent(80) * BlockWeights::get().max_block;
}

impl pallet_migrations::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    #[cfg(not(feature = "runtime-benchmarks"))]
    type Migrations = (pallet_identity::migration::v2::LazyMigrationV1ToV2<Runtime>,);
    #[cfg(feature = "runtime-benchmarks")]
    type Migrations = pallet_migrations::mock_helpers::MockedMigrations;
    type CursorMaxLen = ConstU32<65_536>;
    type IdentifierMaxLen = ConstU32<256>;
    type MigrationStatusHandler = ();
    type FailedMigrationHandler = frame_support::migrations::FreezeChainOnFailedMigration;
    type MaxServiceWeight = MbmServiceWeight;
    type WeightInfo = pallet_migrations::weights::SubstrateWeight<Runtime>;
}

// Create the runtime by composing the FRAME pallets that were previously configured.
construct_runtime!(
    pub enum Runtime {
        // System always goes first
        System: frame_system,
        // Babe has to be before Session
        Babe: pallet_babe,
        Timestamp: pallet_timestamp,
        Balances: pallet_balances,
        // Authorship has to be before Session
        Authorship: pallet_authorship,
        Staking: pallet_staking,
        Offences: pallet_offences,
        Session: pallet_session,
        Grandpa: pallet_grandpa,
        ImOnline: pallet_im_online,

        VoterList: pallet_bags_list::<Instance1>,
        Historical: session_historical,
        TransactionPayment: pallet_transaction_payment,
        Sudo: pallet_sudo,
        Utility: pallet_utility,
        Proxy: pallet_proxy,
        Identity: pallet_identity,
        FastUnstake: pallet_fast_unstake,
        NominationPools: pallet_nomination_pools,

        Ethereum: pallet_ethereum,
        EVM: pallet_evm,
        EVMChainId: pallet_evm_chain_id,
        DynamicFee: pallet_dynamic_fee,
        BaseFee: pallet_base_fee,
        HotfixSufficients: pallet_hotfix_sufficients,

        Attestation: pallet_attestation,
        SupportedChains: pallet_supported_chains,

        Randomness: pallet_randomness,
        Operators: pallet_membership::<Instance1>,

        MultiBlockMigrations: pallet_migrations,

        // Keep new pallets at the end: indices are implicit, inserting earlier shifts them.
        Multisig: pallet_multisig,
        SafeMode: pallet_safe_mode,
        TxPause: pallet_tx_pause,
        MaintenanceOperators: pallet_membership::<Instance2>,
        Preimage: pallet_preimage,
        Scheduler: pallet_scheduler,
    }
);

#[derive(Clone)]
pub struct TransactionConverter;

impl fp_rpc::ConvertTransaction<UncheckedExtrinsic> for TransactionConverter {
    fn convert_transaction(&self, transaction: pallet_ethereum::Transaction) -> UncheckedExtrinsic {
        UncheckedExtrinsic::new_bare(
            pallet_ethereum::Call::<Runtime>::transact { transaction }.into(),
        )
    }
}

impl fp_rpc::ConvertTransaction<opaque::UncheckedExtrinsic> for TransactionConverter {
    fn convert_transaction(
        &self,
        transaction: pallet_ethereum::Transaction,
    ) -> opaque::UncheckedExtrinsic {
        let extrinsic = UncheckedExtrinsic::new_bare(
            pallet_ethereum::Call::<Runtime>::transact { transaction }.into(),
        );
        let encoded = extrinsic.encode();
        opaque::UncheckedExtrinsic::decode(&mut &encoded[..])
            .expect("Encoded extrinsic is always valid")
    }
}

/// The address format for describing accounts.
pub type Address = MultiAddress<AccountId, AccountIndex>;
/// Block header type as expected by this runtime.
pub type Header = generic::Header<BlockNumber, BlakeTwo256>;
/// Block type as expected by this runtime.
pub type Block = generic::Block<Header, UncheckedExtrinsic>;
/// A Block signed with a Justification
pub type SignedBlock = generic::SignedBlock<Block>;
/// BlockId type as expected by this runtime.
pub type BlockId = generic::BlockId<Block>;
/// The SignedExtension to the basic transaction logic.
pub type SignedExtra = (
    CheckSender<Runtime>,
    frame_system::CheckSpecVersion<Runtime>,
    frame_system::CheckTxVersion<Runtime>,
    frame_system::CheckGenesis<Runtime>,
    frame_system::CheckEra<Runtime>,
    frame_system::CheckNonce<Runtime>,
    frame_system::CheckWeight<Runtime>,
    pallet_transaction_payment::ChargeTransactionPayment<Runtime>,
    frame_metadata_hash_extension::CheckMetadataHash<Runtime>,
    pallet_attestation::PrevalidateAttestationCommit<Runtime>,
    frame_system::WeightReclaim<Runtime>,
);
/// Unchecked extrinsic type as expected by this runtime.
pub type UncheckedExtrinsic =
    fp_self_contained::UncheckedExtrinsic<Address, RuntimeCall, Signature, SignedExtra>;
/// Extrinsic type that has already been checked.
pub type CheckedExtrinsic =
    fp_self_contained::CheckedExtrinsic<AccountId, RuntimeCall, SignedExtra, H160>;
/// The payload being signed in transactions.
pub type SignedPayload = generic::SignedPayload<RuntimeCall, SignedExtra>;
/// Executive: handles dispatch to the various modules.
type Migrations = (
    pallet_session::migrations::v1::MigrateV0ToV1<
        Runtime,
        pallet_session::migrations::v1::InitOffenceSeverity<Runtime>,
    >,
    pallet_staking::migrations::v16::MigrateV15ToV16<Runtime>,
    // Re-derives `TotalValueLocked` from the staking ledgers of all bonded pools.
    // Unversioned and idempotent, so it can stay in the tuple.
    pallet_nomination_pools::migration::unversioned::TotalValueLockedSync<Runtime>,
);

pub type Executive = frame_executive::Executive<
    Runtime,
    Block,
    frame_system::ChainContext<Runtime>,
    Runtime,
    AllPalletsWithSystem,
    Migrations,
>;

impl fp_self_contained::SelfContainedCall for RuntimeCall {
    type SignedInfo = H160;

    fn is_self_contained(&self) -> bool {
        match self {
            RuntimeCall::Ethereum(call) => call.is_self_contained(),
            _ => false,
        }
    }

    fn check_self_contained(&self) -> Option<Result<Self::SignedInfo, TransactionValidityError>> {
        match self {
            RuntimeCall::Ethereum(call) => call.check_self_contained(),
            _ => None,
        }
    }

    fn validate_self_contained(
        &self,
        info: &Self::SignedInfo,
        dispatch_info: &DispatchInfoOf<RuntimeCall>,
        len: usize,
    ) -> Option<TransactionValidity> {
        match self {
            RuntimeCall::Ethereum(_)
                if !<Runtime as frame_system::Config>::BaseCallFilter::contains(self) =>
            {
                Some(Err(InvalidTransaction::Call.into()))
            }
            RuntimeCall::Ethereum(_) if ethereum_create::exceeds_init_code_limit(self) => {
                Some(Err(InvalidTransaction::Call.into()))
            }
            RuntimeCall::Ethereum(call) => call.validate_self_contained(info, dispatch_info, len),
            _ => None,
        }
    }

    fn pre_dispatch_self_contained(
        &self,
        info: &Self::SignedInfo,
        dispatch_info: &DispatchInfoOf<RuntimeCall>,
        len: usize,
    ) -> Option<Result<(), TransactionValidityError>> {
        match self {
            RuntimeCall::Ethereum(_)
                if !<Runtime as frame_system::Config>::BaseCallFilter::contains(self) =>
            {
                Some(Err(InvalidTransaction::Call.into()))
            }
            RuntimeCall::Ethereum(_) if ethereum_create::exceeds_init_code_limit(self) => {
                Some(Err(InvalidTransaction::Call.into()))
            }
            RuntimeCall::Ethereum(call) => {
                call.pre_dispatch_self_contained(info, dispatch_info, len)
            }
            _ => None,
        }
    }

    fn apply_self_contained(
        self,
        info: Self::SignedInfo,
    ) -> Option<sp_runtime::DispatchResultWithInfo<PostDispatchInfoOf<Self>>> {
        match self {
            call @ RuntimeCall::Ethereum(pallet_ethereum::Call::transact { .. }) => {
                Some(ethereum_create::apply(call, info))
            }
            _ => None,
        }
    }
}

#[cfg(feature = "runtime-benchmarks")]
#[macro_use]
extern crate frame_benchmarking;

#[cfg(feature = "runtime-benchmarks")]
mod benches {
    define_benchmarks!(
        [frame_benchmarking, BaselineBench::<Runtime>]
        [frame_system, SystemBench::<Runtime>]
        [pallet_attestation, Attestation]
        [pallet_supported_chains, SupportedChains]
        [pallet_balances, Balances]
        [pallet_timestamp, Timestamp]
        [pallet_sudo, Sudo]
        [pallet_evm, EVM]
        [pallet_attestation, Attestation]
        [pallet_randomness, Randomness]
        [pallet_membership, Operators]
        [pallet_ethereum, EthereumFinalizeBench::<Runtime>]
        [evm_block, EvmBlockBench::<Runtime>]
    );
}

impl_runtime_apis! {
    impl sp_api::Core<Block> for Runtime {
        fn version() -> RuntimeVersion {
            VERSION
        }

        fn execute_block(block: <Block as BlockT>::LazyBlock) {
            Executive::execute_block(block)
        }

        fn initialize_block(header: &<Block as BlockT>::Header) -> sp_runtime::ExtrinsicInclusionMode {
            Executive::initialize_block(header)
        }
    }

    impl sp_api::Metadata<Block> for Runtime {
        fn metadata() -> OpaqueMetadata {
            OpaqueMetadata::new(Runtime::metadata().into())
        }

        fn metadata_at_version(version: u32) -> Option<OpaqueMetadata> {
            Runtime::metadata_at_version(version)
        }

        fn metadata_versions() -> Vec<u32> {
            Runtime::metadata_versions()
        }
    }

    impl sp_block_builder::BlockBuilder<Block> for Runtime {
        fn apply_extrinsic(extrinsic: <Block as BlockT>::Extrinsic) -> ApplyExtrinsicResult {
            Executive::apply_extrinsic(extrinsic)
        }

        fn finalize_block() -> <Block as BlockT>::Header {
            Executive::finalize_block()
        }

        fn inherent_extrinsics(data: sp_inherents::InherentData) -> Vec<<Block as BlockT>::Extrinsic> {
            data.create_extrinsics()
        }

        fn check_inherents(
            block: <Block as BlockT>::LazyBlock,
            data: sp_inherents::InherentData,
        ) -> sp_inherents::CheckInherentsResult {
            data.check_extrinsics(&block)
        }
    }

    impl sp_transaction_pool::runtime_api::TaggedTransactionQueue<Block> for Runtime {
        fn validate_transaction(
            source: TransactionSource,
            tx: <Block as BlockT>::Extrinsic,
            block_hash: <Block as BlockT>::Hash,
        ) -> TransactionValidity {
            Executive::validate_transaction(source, tx, block_hash)
        }
    }

    impl sp_offchain::OffchainWorkerApi<Block> for Runtime {
        fn offchain_worker(header: &<Block as BlockT>::Header) {
            Executive::offchain_worker(header)
        }
    }

    impl sp_consensus_babe::BabeApi<Block> for Runtime {
        fn configuration() -> sp_consensus_babe::BabeConfiguration {
            let epoch_config = Babe::epoch_config().unwrap_or(BABE_GENESIS_EPOCH_CONFIG);
            sp_consensus_babe::BabeConfiguration {
                slot_duration: Babe::slot_duration(),
                epoch_length: EpochDuration::get(),
                c: epoch_config.c,
                authorities: Babe::authorities().to_vec(),
                randomness: Babe::randomness(),
                allowed_slots: epoch_config.allowed_slots,
            }
        }
        fn current_epoch_start() -> sp_consensus_babe::Slot {
            Babe::current_epoch_start()
        }
        fn current_epoch() -> sp_consensus_babe::Epoch {
            Babe::current_epoch()
        }

        fn next_epoch() -> sp_consensus_babe::Epoch {
            Babe::next_epoch()
        }

        fn generate_key_ownership_proof(
            _slot: sp_consensus_babe::Slot,
            authority_id: sp_consensus_babe::AuthorityId,
        ) -> Option<sp_consensus_babe::OpaqueKeyOwnershipProof> {
            Historical::prove((sp_consensus_babe::KEY_TYPE, authority_id))
                .map(|p| p.encode())
                .map(sp_consensus_babe::OpaqueKeyOwnershipProof::new)
        }

        fn submit_report_equivocation_unsigned_extrinsic(
            equivocation_proof: sp_consensus_babe::EquivocationProof<<Block as BlockT>::Header>,
            key_owner_proof: sp_consensus_babe::OpaqueKeyOwnershipProof,
        ) -> Option<()> {
            let key_owner_proof = key_owner_proof.decode()?;

            Babe::submit_unsigned_equivocation_report(
                equivocation_proof,
                key_owner_proof,
            )
        }
    }

    impl frame_system_rpc_runtime_api::AccountNonceApi<Block, AccountId, Nonce> for Runtime {
        fn account_nonce(account: AccountId) -> Nonce {
            System::account_nonce(account)
        }
    }

    impl fp_rpc::EthereumRuntimeRPCApi<Block> for Runtime {
        fn chain_id() -> u64 {
            <Runtime as pallet_evm::Config>::ChainId::get()
        }

        fn account_basic(address: H160) -> EVMAccount {
            let (account, _) = pallet_evm::Pallet::<Runtime>::account_basic(&address);
            account
        }

        fn gas_price() -> U256 {
            let (gas_price, _) = <Runtime as pallet_evm::Config>::FeeCalculator::min_gas_price();
            gas_price
        }

        fn account_code_at(address: H160) -> Vec<u8> {
            pallet_evm::AccountCodes::<Runtime>::get(address)
        }

        fn author() -> H160 {
            <pallet_evm::Pallet<Runtime>>::find_author()
        }

        fn storage_at(address: H160, index: U256) -> H256 {
            let tmp: [u8; 32] = index.to_big_endian();
            pallet_evm::AccountStorages::<Runtime>::get(address, H256::from_slice(&tmp[..]))
        }

        fn call(
            from: H160,
            to: H160,
            data: Vec<u8>,
            value: U256,
            gas_limit: U256,
            max_fee_per_gas: Option<U256>,
            max_priority_fee_per_gas: Option<U256>,
            nonce: Option<U256>,
            estimate: bool,
            access_list: Option<Vec<(H160, Vec<H256>)>>,
            authorization_list: Option<Vec<ethereum::AuthorizationListItem>>,
        ) -> Result<pallet_evm::CallInfo, sp_runtime::DispatchError> {
            let config = if estimate {
                let mut config = <Runtime as pallet_evm::Config>::config().clone();
                config.estimate = true;
                Some(config)
            } else {
                None
            };
            let is_transactional = false;
            let validate = true;

            let transaction_data = pallet_ethereum::TransactionData::new(
                pallet_ethereum::TransactionAction::Call(to),
                data.clone(),
                nonce.unwrap_or_default(),
                gas_limit,
                None,
                max_fee_per_gas.or(Some(U256::default())),
                max_priority_fee_per_gas.or(Some(U256::default())),
                value,
                Some(<Runtime as pallet_evm::Config>::ChainId::get()),
                access_list.clone().unwrap_or_default(),
                authorization_list.clone().unwrap_or_default(),
            );

            let gas_limit = gas_limit.min(u64::MAX.into()).low_u64();

            let (weight_limit, proof_size_base_cost) = pallet_ethereum::Pallet::<Runtime>::transaction_weight(&transaction_data);

            <Runtime as pallet_evm::Config>::Runner::call(
                from,
                to,
                data,
                value,
                gas_limit,
                max_fee_per_gas,
                max_priority_fee_per_gas,
                nonce,
                access_list.unwrap_or_default(),
                authorization_list.unwrap_or_default(),
                is_transactional,
                validate,
                weight_limit,
                proof_size_base_cost,
                config.as_ref().unwrap_or(<Runtime as pallet_evm::Config>::config()),
            ).map_err(|err| err.error.into())
        }

        fn create(
            from: H160,
            data: Vec<u8>,
            value: U256,
            gas_limit: U256,
            max_fee_per_gas: Option<U256>,
            max_priority_fee_per_gas: Option<U256>,
            nonce: Option<U256>,
            estimate: bool,
            access_list: Option<Vec<(H160, Vec<H256>)>>,
            authorization_list: Option<Vec<ethereum::AuthorizationListItem>>,
        ) -> Result<pallet_evm::CreateInfo, sp_runtime::DispatchError> {
            let config = if estimate {
                let mut config = <Runtime as pallet_evm::Config>::config().clone();
                config.estimate = true;
                Some(config)
            } else {
                None
            };
            let is_transactional = false;
            let validate = true;

            let transaction_data = pallet_ethereum::TransactionData::new(
                pallet_ethereum::TransactionAction::Create,
                data.clone(),
                nonce.unwrap_or_default(),
                gas_limit,
                None,
                max_fee_per_gas.or(Some(U256::default())),
                max_priority_fee_per_gas.or(Some(U256::default())),
                value,
                Some(<Runtime as pallet_evm::Config>::ChainId::get()),
                access_list.clone().unwrap_or_default(),
                authorization_list.clone().unwrap_or_default(),
            );

            let gas_limit = gas_limit.min(u64::MAX.into()).low_u64();

            let (weight_limit, proof_size_base_cost) = pallet_ethereum::Pallet::<Runtime>::transaction_weight(&transaction_data);

            #[allow(clippy::or_fun_call)] // suggestion not helpful here
            <Runtime as pallet_evm::Config>::Runner::create(
                from,
                data,
                value,
                gas_limit,
                max_fee_per_gas,
                max_priority_fee_per_gas,
                nonce,
                access_list.unwrap_or_default(),
                authorization_list.clone().unwrap_or_default(),
                is_transactional,
                validate,
                weight_limit,
                proof_size_base_cost,
                config.as_ref().unwrap_or(<Runtime as pallet_evm::Config>::config()),
            ).map_err(|err| err.error.into())
        }

        fn current_transaction_statuses() -> Option<Vec<TransactionStatus>> {
            pallet_ethereum::CurrentTransactionStatuses::<Runtime>::get()
        }

        fn current_block() -> Option<pallet_ethereum::Block> {
            pallet_ethereum::CurrentBlock::<Runtime>::get()
        }

        fn current_receipts() -> Option<Vec<pallet_ethereum::Receipt>> {
            pallet_ethereum::CurrentReceipts::<Runtime>::get()
        }

        fn current_all() -> (
            Option<pallet_ethereum::Block>,
            Option<Vec<pallet_ethereum::Receipt>>,
            Option<Vec<TransactionStatus>>
        ) {
            (
                pallet_ethereum::CurrentBlock::<Runtime>::get(),
                pallet_ethereum::CurrentReceipts::<Runtime>::get(),
                pallet_ethereum::CurrentTransactionStatuses::<Runtime>::get()
            )
        }

        fn extrinsic_filter(
            xts: Vec<<Block as BlockT>::Extrinsic>,
        ) -> Vec<EthereumTransaction> {
            xts.into_iter().filter_map(|xt| match xt.0.function {
                RuntimeCall::Ethereum(transact { transaction }) => Some(transaction),
                _ => None
            }).collect::<Vec<EthereumTransaction>>()
        }

        fn elasticity() -> Option<Permill> {
            Some(pallet_base_fee::Elasticity::<Runtime>::get())
        }

        fn gas_limit_multiplier_support() {}

        fn pending_block(
            xts: Vec<<Block as BlockT>::Extrinsic>,
        ) -> (Option<pallet_ethereum::Block>, Option<Vec<TransactionStatus>>) {
            for ext in xts.into_iter() {
                let _ = Executive::apply_extrinsic(ext);
            }

            Ethereum::on_finalize(System::block_number() + 1);

            (
                pallet_ethereum::CurrentBlock::<Runtime>::get(),
                pallet_ethereum::CurrentTransactionStatuses::<Runtime>::get()
            )
        }

        fn initialize_pending_block(header: &<Block as BlockT>::Header) {
            Executive::initialize_block(header);
        }
    }

    impl fp_rpc::ConvertTransactionRuntimeApi<Block> for Runtime {
        fn convert_transaction(transaction: EthereumTransaction) -> <Block as BlockT>::Extrinsic {
            UncheckedExtrinsic::new_bare(
                pallet_ethereum::Call::<Runtime>::transact { transaction }.into(),
            )
        }
    }

    impl attestor_primitives::api::AttestorApi<Block, Hash, AccountId> for Runtime {
        fn is_attestor(chain_key: ChainKey, attestor: &AccountId) -> bool {
            Attestation::is_attestor(chain_key, attestor)
        }

        fn target_sample_size(chain_key: ChainKey) -> u32 {
            Attestation::target_sample_size(chain_key)
        }

        fn working_set_size(chain_key: ChainKey) -> u32 {
            Attestation::working_set_size(chain_key)
        }

        fn last_digest(chain_key: ChainKey) -> Option<Digest> {
            Attestation::last_digest(chain_key)
        }

        fn get(chain_key: ChainKey, digest: Digest) -> Option<SignedAttestation<Hash, AccountId>> {
            Attestation::get(chain_key, digest)
        }

        fn contains_digest(chain_key: ChainKey, digest: Digest, block_number: u64) -> bool {
            Attestation::contains_digest(chain_key, digest, block_number)
        }

        fn attestor_bls_pubkey(chain_key: ChainKey, attestor: &AccountId) -> Option<BlsPublicKey> {
            Attestation::attestor_bls_pubkey(chain_key, attestor)
        }

        fn chain_attestation_interval(chain_key: ChainKey) -> u64 {
            Attestation::chain_attestation_interval(chain_key)
        }

        fn attestor_status(chain_key: ChainKey, attestor: &AccountId) -> Option<AttestorStatus> {
            Attestation::attestor_status(chain_key, attestor)
        }

        fn active_attestor_set(chain_key: ChainKey) -> Vec<AccountId> {
            Attestation::active_attestor_set(chain_key)
        }

        fn attestor_peer_registry(chain_key: ChainKey) -> attestor_primitives::PeerRegistry<AccountId> {
            Attestation::attestor_peer_registry(chain_key)
        }

        fn attestation_checkpoint_interval(chain_key: ChainKey) -> u32 {
            Attestation::attestation_checkpoint_interval(chain_key)
        }

        fn last_checkpoint(chain_key: ChainKey) -> Option<AttestationCheckpoint> {
            Attestation::last_checkpoint(chain_key)
        }

        fn attestation_chain_genesis_block_number(chain_key: ChainKey) -> u64 {
            Attestation::attestation_chain_genesis_block_number(chain_key)
        }
    }

    impl supported_chains_primitives::api::SupportedChainsApi<Block> for Runtime {
        fn is_chain_supported(chain_key: ChainKey) -> bool {
            SupportedChains::is_chain_supported(chain_key)
        }

        fn supported_chains() -> Vec<ChainKey> {
            SupportedChains::supported_chains()
        }

        fn chain_key_by_chain_id_and_name(chain_id: ChainId, chain_name: Vec<u8>) -> Option<ChainKey>{
            SupportedChains::chain_key_by_chain_id_and_name(chain_id, chain_name)
        }
    }

    impl randomness_primitives::api::RandomnessPalletApi<Block> for Runtime {
        fn randomness_by_epoch_id(epoch_id: u64) -> randomness_primitives::Randomness{
            Randomness::randomness_by_epoch_id(epoch_id)
        }
    }

    impl pallet_transaction_payment_rpc_runtime_api::TransactionPaymentApi<
        Block,
        Balance,
    > for Runtime {
        fn query_info(
            uxt: <Block as BlockT>::Extrinsic,
            len: u32
        ) -> pallet_transaction_payment_rpc_runtime_api::RuntimeDispatchInfo<Balance> {
            TransactionPayment::query_info(uxt, len)
        }

        fn query_fee_details(
            uxt: <Block as BlockT>::Extrinsic,
            len: u32,
        ) -> pallet_transaction_payment::FeeDetails<Balance> {
            TransactionPayment::query_fee_details(uxt, len)
        }

        fn query_weight_to_fee(weight: Weight) -> Balance {
            TransactionPayment::weight_to_fee(weight)
        }

        fn query_length_to_fee(length: u32) -> Balance {
            TransactionPayment::length_to_fee(length)
        }
    }

    impl sp_session::SessionKeys<Block> for Runtime {
        fn generate_session_keys(seed: Option<Vec<u8>>) -> Vec<u8> {
            opaque::SessionKeys::generate(seed)
        }

        fn decode_session_keys(
            encoded: Vec<u8>,
        ) -> Option<Vec<(Vec<u8>, KeyTypeId)>> {
            opaque::SessionKeys::decode_into_raw_public_keys(&encoded)
        }
    }

    impl fg_primitives::GrandpaApi<Block> for Runtime {
        fn grandpa_authorities() -> GrandpaAuthorityList {
            Grandpa::grandpa_authorities()
        }

        fn current_set_id() -> fg_primitives::SetId {
            Grandpa::current_set_id()
        }

        fn submit_report_equivocation_unsigned_extrinsic(
            equivocation_proof: fg_primitives::EquivocationProof<
                <Block as BlockT>::Hash,
                NumberFor<Block>,
            >,
            key_owner_proof: fg_primitives::OpaqueKeyOwnershipProof,
        ) -> Option<()> {
            let key_owner_proof = key_owner_proof.decode()?;

            Grandpa::submit_unsigned_equivocation_report(
                equivocation_proof,
                key_owner_proof,
            )
        }

        fn generate_key_ownership_proof(
            _set_id: fg_primitives::SetId,
            authority_id: GrandpaId,
        ) -> Option<fg_primitives::OpaqueKeyOwnershipProof> {
            Historical::prove((fg_primitives::KEY_TYPE, authority_id))
                .map(|p| p.encode())
                .map(fg_primitives::OpaqueKeyOwnershipProof::new)
        }
    }

    #[cfg(feature = "runtime-benchmarks")]
    impl frame_benchmarking::Benchmark<Block> for Runtime {
        fn benchmark_metadata(extra: bool) -> (
            Vec<frame_benchmarking::BenchmarkList>,
            Vec<frame_support::traits::StorageInfo>,
        ) {
            use frame_benchmarking::{baseline, BenchmarkList};
            use frame_support::traits::StorageInfoTrait;

            use baseline::Pallet as BaselineBench;
            use frame_system_benchmarking::Pallet as SystemBench;

            let mut list = Vec::<BenchmarkList>::new();
            list_benchmarks!(list, extra);

            let storage_info = AllPalletsWithSystem::storage_info();
            (list, storage_info)
        }

        #[allow(non_local_definitions)]
        fn dispatch_benchmark(
            config: frame_benchmarking::BenchmarkConfig
        ) -> Result<Vec<frame_benchmarking::BenchmarkBatch>, alloc::string::String> {
            use frame_benchmarking::{baseline, BenchmarkBatch, add_benchmark};
            use frame_support::traits::TrackedStorageKey;

            use pallet_evm::Pallet as PalletEvmBench;
            use pallet_hotfix_sufficients::Pallet as PalletHotfixSufficientsBench;
            use frame_system_benchmarking::Pallet as SystemBench;
            use baseline::Pallet as BaselineBench;

            impl baseline::Config for Runtime {}
            impl frame_system_benchmarking::Config for Runtime {}
            impl ethereum_finalize_benchmarking::Config for Runtime {}

            let whitelist: Vec<TrackedStorageKey> = vec![];

            let mut batches = Vec::<BenchmarkBatch>::new();
            let params = (&config, &whitelist);

            add_benchmark!(params, batches, pallet_evm, PalletEvmBench::<Runtime>);
            add_benchmark!(params, batches, pallet_hotfix_sufficients, PalletHotfixSufficientsBench::<Runtime>);
            add_benchmarks!(params, batches);

            if batches.is_empty() { return Err("Benchmark not found for this pallet.".into()) }
            Ok(batches)
        }
    }

    impl pallet_nomination_pools_runtime_api::NominationPoolsApi<Block, AccountId, Balance> for Runtime {
        fn pending_rewards(who: AccountId) -> Balance {
            NominationPools::api_pending_rewards(who).unwrap_or_default()
        }

        fn points_to_balance(pool_id: pallet_nomination_pools::PoolId, points: Balance) -> Balance {
            NominationPools::api_points_to_balance(pool_id, points)
        }

        fn balance_to_points(pool_id: pallet_nomination_pools::PoolId, new_funds: Balance) -> Balance {
            NominationPools::api_balance_to_points(pool_id, new_funds)
        }

        fn pool_pending_slash(pool_id: pallet_nomination_pools::PoolId) -> Balance {
            NominationPools::api_pool_pending_slash(pool_id)
        }

        fn member_pending_slash(member: AccountId) -> Balance {
            NominationPools::api_member_pending_slash(member)
        }

        fn pool_needs_delegate_migration(pool_id: pallet_nomination_pools::PoolId) -> bool {
            NominationPools::api_pool_needs_delegate_migration(pool_id)
        }

        fn member_needs_delegate_migration(member: AccountId) -> bool {
            NominationPools::api_member_needs_delegate_migration(member)
        }

        fn member_total_balance(member: AccountId) -> Balance {
            NominationPools::api_member_total_balance(member)
        }

        fn pool_balance(pool_id: pallet_nomination_pools::PoolId) -> Balance {
            NominationPools::api_pool_balance(pool_id)
        }

        fn pool_accounts(pool_id: pallet_nomination_pools::PoolId) -> (AccountId, AccountId) {
            NominationPools::api_pool_accounts(pool_id)
        }
    }

    impl moonbeam_rpc_primitives_debug::DebugRuntimeApi<Block> for Runtime {
        fn trace_transaction(
            extrinsics: Vec<<Block as BlockT>::Extrinsic>,
            traced_transaction: &EthereumTransaction,
            header: &<Block as BlockT>::Header,
        ) -> Result<
            (),
            sp_runtime::DispatchError,
        > {
            {
                use moonbeam_evm_tracer::tracer::EvmTracer;
                // Initialize block: calls the "on_initialize" hook on every pallet
                // in AllPalletsWithSystem.
                Executive::initialize_block(header);

                log::info!("Tracing transaction {traced_transaction:?}");
                // Apply the a subset of extrinsics: all the substrate-specific or ethereum
                // transactions that preceded the requested transaction.
                for ext in extrinsics.into_iter() {
                    let _ = match &ext.0.function {
                        RuntimeCall::Ethereum(transact { transaction }) => {
                            if transaction == traced_transaction {
                                log::info!("Tracing transaction found {transaction:?}");
                                EvmTracer::new().trace(|| Executive::apply_extrinsic(ext));
                                return Ok(());
                            } else {
                                log::info!("Skipping transaction {transaction:?}");
                                Executive::apply_extrinsic(ext)
                            }
                        }
                        _ => Executive::apply_extrinsic(ext),
                    };
                }
                Err(sp_runtime::DispatchError::Other(
                    "Failed to find Ethereum transaction among the extrinsics.",
                ))
            }
        }

        fn trace_block(
            extrinsics: Vec<<Block as BlockT>::Extrinsic>,
            known_transactions: Vec<H256>,
            header: &<Block as BlockT>::Header,
        ) -> Result<
            (),
            sp_runtime::DispatchError,
        > {
            {
                use moonbeam_evm_tracer::tracer::EvmTracer;

                let mut config = <Runtime as pallet_evm::Config>::config().clone();
                config.estimate = true;

                // Initialize block: calls the "on_initialize" hook on every pallet
                // in AllPalletsWithSystem.
                Executive::initialize_block(header);

                // Apply all extrinsics. Ethereum extrinsics are traced.
                for ext in extrinsics.into_iter() {
                    match &ext.0.function {
                        RuntimeCall::Ethereum(transact { transaction }) => {
                            if known_transactions.contains(&transaction.hash()) {
                                // Each known extrinsic is a new call stack.
                                EvmTracer::emit_new();
                                EvmTracer::new().trace(|| Executive::apply_extrinsic(ext));
                            } else {
                                let _ = Executive::apply_extrinsic(ext);
                            }
                        }
                        _ => {
                            let _ = Executive::apply_extrinsic(ext);
                        }
                    };
                }

                Ok(())
            }
        }

        fn trace_call(
            header: &<Block as BlockT>::Header,
            from: H160,
            to: H160,
            data: Vec<u8>,
            value: U256,
            gas_limit: U256,
            max_fee_per_gas: Option<U256>,
            max_priority_fee_per_gas: Option<U256>,
            nonce: Option<U256>,
            access_list: Option<Vec<(H160, Vec<H256>)>>,
            authorization_list: Option<Vec<ethereum::AuthorizationListItem>>,
        ) -> Result<(), sp_runtime::DispatchError> {

            use moonbeam_evm_tracer::tracer::EvmTracer;

            // Initialize block: calls the "on_initialize" hook on every pallet
            // in AllPalletsWithSystem.
            Executive::initialize_block(header);

            EvmTracer::new().trace(|| {
                let is_transactional = false;
                let validate = true;
                let without_base_extrinsic_weight = true;


                // Estimated encoded transaction size must be based on the heaviest transaction
                // type (EIP7702Transaction) to be compatible with all transaction types.
                let mut estimated_transaction_len = data.len() +
                // pallet ethereum index: 1
                // transact call index: 1
                // Transaction enum variant: 1
                // chain_id 8 bytes
                // nonce: 32
                // max_priority_fee_per_gas: 32
                // max_fee_per_gas: 32
                // gas_limit: 32
                // action: 21 (enum varianrt + call address)
                // value: 32
                // access_list: 1 (empty vec size)
                // authorization_list: 1 (empty vec size)
                // 66 bytes signature
                259;

                if access_list.is_some() {
                    estimated_transaction_len += access_list.encoded_size();
                }

                if authorization_list.is_some() {
                    estimated_transaction_len += authorization_list.encoded_size();
                }

                let gas_limit = gas_limit.min(u64::MAX.into()).low_u64();

                let (weight_limit, proof_size_base_cost) =
                    match <Runtime as pallet_evm::Config>::GasWeightMapping::gas_to_weight(
                        gas_limit,
                        without_base_extrinsic_weight
                    ) {
                        weight_limit if weight_limit.proof_size() > 0 => {
                            (Some(weight_limit), Some(estimated_transaction_len as u64))
                        }
                        _ => (None, None),
                    };

                let _ = <Runtime as pallet_evm::Config>::Runner::call(
                    from,
                    to,
                    data,
                    value,
                    gas_limit,
                    max_fee_per_gas,
                    max_priority_fee_per_gas,
                    nonce,
                    access_list.unwrap_or_default(),
                    authorization_list.unwrap_or_default(),
                    is_transactional,
                    validate,
                    weight_limit,
                    proof_size_base_cost,
                    <Runtime as pallet_evm::Config>::config(),
                );
            });
            Ok(())
        }
    }

    #[cfg(feature = "try-runtime")]
    impl frame_try_runtime::TryRuntime<Block> for Runtime {
        fn on_runtime_upgrade(checks: frame_try_runtime::UpgradeCheckSelect) -> (Weight, Weight) {
            let weight = Executive::try_runtime_upgrade(checks).unwrap();
            (weight, BlockWeights::get().max_block)
        }

        fn execute_block(
            block: <Block as BlockT>::LazyBlock,
            state_root_check: bool,
            signature_check: bool,
            select: frame_try_runtime::TryStateSelect,
        ) -> Weight {
            Executive::try_execute_block(block, state_root_check, signature_check, select).unwrap()
        }
    }

    impl sp_genesis_builder::GenesisBuilder<Block> for Runtime {
        fn build_state(config: Vec<u8>) -> sp_genesis_builder::Result {
            frame_support::genesis_builder_helper::build_state::<RuntimeGenesisConfig>(config)
        }

        fn get_preset(id: &Option<sp_genesis_builder::PresetId>) -> Option<Vec<u8>> {
            frame_support::genesis_builder_helper::get_preset::<RuntimeGenesisConfig>(id, |_| None)
        }

        fn preset_names() -> Vec<sp_genesis_builder::PresetId> {
            vec![]
        }
    }

}

#[cfg(test)]
mod tests {
    use super::{BondingDuration, NominationPools, Runtime, SlashDeferDuration, WeightPerGas};

    /// Every deployed environment must keep the 7-era unbonding period.
    ///
    /// `fast-runtime` shortens it so integration tests do not sit through a real 17.5
    /// minute unbonding period, and nothing deployable is built with that feature. This
    /// pins that down rather than leaving it to code review: `cargo test --workspace`
    /// runs with default features, so a change that leaked the short value into the
    /// build mainnet, testnet and devnet ship would fail here.
    #[test]
    fn bonding_duration_is_seven_eras_unless_built_for_tests() {
        if cfg!(feature = "fast-runtime") {
            assert_eq!(BondingDuration::get(), 2);
            assert_eq!(SlashDeferDuration::get(), 1);
        } else {
            assert_eq!(BondingDuration::get(), 7);
            assert_eq!(SlashDeferDuration::get(), 6);
        }

        // pallet_staking's integrity_test asserts this at startup. Asserting it here too
        // means a mismatched pair fails in unit tests, where the cause is obvious, rather
        // than when a node boots.
        assert!(
            SlashDeferDuration::get() < BondingDuration::get(),
            "slash defer duration must be less than bonding duration",
        );
    }

    /// The epoch hook elects attestors for every supported chain and applies every pending update
    /// in a mandatory block, which no weight limit can refuse. With the chain count and per-chain
    /// attestor count capped, its worst case is a fixed number; this keeps that number from
    /// outgrowing the block. Half the block leaves room for the rest of `on_initialize` and the
    /// block's extrinsics under every build profile (the devnet/testnet profile has the smallest
    /// block).
    #[test]
    fn epoch_hook_worst_case_fits_block() {
        use super::{BlockWeights, MaxAttestors, MaxSupportedChains};
        use pallet_attestation::{WeightInfo as _, MAX_BENCHMARKED_SUPPORTED_CHAINS};

        type Weights = <Runtime as pallet_attestation::Config>::WeightInfo;

        let chains = MaxSupportedChains::get();
        assert!(
            chains <= MAX_BENCHMARKED_SUPPORTED_CHAINS,
            "the chain cap is past the range the epoch-hook weights are benchmarked over",
        );

        let worst = Weights::force_election(MaxAttestors::get())
            .saturating_mul(u64::from(chains))
            .saturating_add(Weights::force_apply_updates(chains));
        let limit = BlockWeights::get().max_block / 2;

        assert!(
            worst.all_lt(limit),
            "epoch hook worst case {worst:?} must stay under half the block ({limit:?})",
        );
    }

    mod evm_priority_fee {
        use super::super::{
            AddressMapping, Balances, Runtime, RuntimeEvent, RuntimeOrigin, System,
            BABE_GENESIS_EPOCH_CONFIG, EVM,
        };
        use frame_support::{traits::fungible::Inspect, WeakBoundedVec};
        use pallet_evm::{AddressMapping as _, Runner as _};
        use parity_scale_codec::Encode;
        use sp_consensus_babe::{
            digests::{PreDigest, SecondaryPlainPreDigest},
            AuthorityId, BABE_ENGINE_ID,
        };
        use sp_core::{sr25519, H160, U256};
        use sp_runtime::{AccountId32, BuildStorage, DigestItem};

        const GWEI: u128 = 1_000_000_000;
        const INITIAL: u128 = 10 * 1_000_000_000_000_000_000;
        const TRANSFER_GAS: u64 = 21_000;

        pub(super) fn sender() -> H160 {
            H160::repeat_byte(0xAA)
        }

        fn sender_account() -> AccountId32 {
            AddressMapping::into_account_id(sender())
        }

        /// The validator's stash, deliberately unrelated to its BABE session key.
        fn stash() -> AccountId32 {
            AccountId32::new([0x5A; 32])
        }

        fn babe_key(seed: u8) -> AuthorityId {
            AuthorityId::from(sr25519::Public::from_raw([seed; 32]))
        }

        /// The stash's truncated EVM address, which `EnsureAddressTruncated` lets it withdraw from.
        fn stash_evm_address() -> H160 {
            H160::from_slice(&AsRef::<[u8; 32]>::as_ref(&stash())[0..20])
        }

        pub(super) fn base_fee() -> u128 {
            pallet_base_fee::BaseFeePerGas::<Runtime>::get().as_u128()
        }

        /// One validator (`stash`) with BABE key `babe_key(7)`, authoring block 1 as index 0.
        pub(super) fn new_test_ext() -> sp_io::TestExternalities {
            let mut storage = frame_system::GenesisConfig::<Runtime>::default()
                .build_storage()
                .unwrap();
            pallet_balances::GenesisConfig::<Runtime> {
                balances: vec![(sender_account(), INITIAL)],
                ..Default::default()
            }
            .assimilate_storage(&mut storage)
            .unwrap();
            pallet_babe::GenesisConfig::<Runtime> {
                authorities: vec![(babe_key(7), 1)],
                epoch_config: BABE_GENESIS_EPOCH_CONFIG,
                ..Default::default()
            }
            .assimilate_storage(&mut storage)
            .unwrap();
            let mut ext = sp_io::TestExternalities::new(storage);
            ext.execute_with(|| {
                pallet_session::Validators::<Runtime>::put(vec![stash()]);
                System::set_block_number(1);
                let pre_digest = PreDigest::SecondaryPlain(SecondaryPlainPreDigest {
                    authority_index: 0,
                    slot: 1.into(),
                });
                System::deposit_log(DigestItem::PreRuntime(BABE_ENGINE_ID, pre_digest.encode()));
            });
            ext
        }

        /// Runs a plain 21k-gas transfer through the configured runner and returns the fee paid.
        fn transfer(max_fee_per_gas: u128, max_priority_fee_per_gas: u128) -> u128 {
            let before = Balances::balance(&sender_account());
            let info = <Runtime as pallet_evm::Config>::Runner::call(
                sender(),
                H160::repeat_byte(0xBB),
                vec![],
                U256::zero(),
                TRANSFER_GAS,
                Some(U256::from(max_fee_per_gas)),
                Some(U256::from(max_priority_fee_per_gas)),
                None,
                vec![],
                vec![],
                true,
                true,
                None,
                None,
                <Runtime as pallet_evm::Config>::config(),
            )
            .expect("transfer runs");
            assert!(info.exit_reason.is_succeed());
            assert_eq!(info.used_gas.effective, U256::from(TRANSFER_GAS));
            before - Balances::balance(&sender_account())
        }

        /// Total of `BurnedDebt` and `MintedCredit` events so far.
        fn burned_and_minted() -> (u128, u128) {
            System::events()
                .into_iter()
                .fold((0, 0), |(burned, minted), r| match r.event {
                    RuntimeEvent::Balances(pallet_balances::Event::BurnedDebt { amount }) => {
                        (burned + amount, minted)
                    }
                    RuntimeEvent::Balances(pallet_balances::Event::MintedCredit { amount }) => {
                        (burned, minted + amount)
                    }
                    _ => (burned, minted),
                })
        }

        fn coinbase_balance() -> u128 {
            Balances::balance(&AddressMapping::into_account_id(stash_evm_address()))
        }

        #[test]
        fn coinbase_is_the_author_stash_evm_address() {
            new_test_ext().execute_with(|| {
                assert_eq!(EVM::find_author(), stash_evm_address());
            });
        }

        #[test]
        fn coinbase_follows_the_stash_across_babe_key_rotation() {
            new_test_ext().execute_with(|| {
                pallet_babe::Authorities::<Runtime>::put(WeakBoundedVec::force_from(
                    vec![(babe_key(8), 1)],
                    None,
                ));
                assert_eq!(EVM::find_author(), stash_evm_address());
            });
        }

        #[test]
        fn nonzero_tip_is_credited_to_the_validator_and_base_fee_burned() {
            new_test_ext().execute_with(|| {
                let tip = GWEI;
                let issuance = Balances::total_issuance();

                let paid = transfer(base_fee() + 2 * tip, tip);

                let base_part = u128::from(TRANSFER_GAS) * base_fee();
                let tip_part = u128::from(TRANSFER_GAS) * tip;
                assert_eq!(paid, base_part + tip_part);
                assert_eq!(coinbase_balance(), tip_part);
                assert_eq!(Balances::total_issuance(), issuance - base_part);
                // Frontier drops the tip credit and deposits the same amount to COINBASE, so the
                // tip shows up as a matching BurnedDebt / MintedCredit pair.
                assert_eq!(burned_and_minted(), (base_part + tip_part, tip_part));
            });
        }

        #[test]
        fn zero_tip_credits_nothing_and_burns_the_base_fee() {
            new_test_ext().execute_with(|| {
                let issuance = Balances::total_issuance();

                let paid = transfer(base_fee(), 0);

                let base_part = u128::from(TRANSFER_GAS) * base_fee();
                assert_eq!(paid, base_part);
                assert_eq!(coinbase_balance(), 0);
                assert_eq!(Balances::total_issuance(), issuance - base_part);
                assert_eq!(burned_and_minted(), (base_part, 0));
            });
        }

        #[test]
        fn stash_can_withdraw_its_tips() {
            new_test_ext().execute_with(|| {
                transfer(base_fee() + GWEI, GWEI);
                let tips = coinbase_balance();
                assert!(tips > 0);

                assert!(
                    EVM::withdraw(RuntimeOrigin::signed(stash()), stash_evm_address(), tips)
                        .is_ok()
                );
                assert_eq!(Balances::balance(&stash()), tips);
                assert_eq!(coinbase_balance(), 0);
            });
        }

        #[test]
        fn only_the_stash_can_withdraw_its_tips() {
            new_test_ext().execute_with(|| {
                transfer(base_fee() + GWEI, GWEI);
                let tips = coinbase_balance();

                let other = AccountId32::new([0x6B; 32]);
                assert!(
                    EVM::withdraw(RuntimeOrigin::signed(other), stash_evm_address(), tips).is_err()
                );
                assert_eq!(coinbase_balance(), tips);
            });
        }
    }

    mod substrate_transfer_storage_growth {
        use super::super::{Runtime, System};
        use super::evm_priority_fee::{base_fee, new_test_ext, sender};
        use frame_support::storage::unhashed;
        use pallet_evm::{CallInfo, GasWeightMapping, Runner as _};
        use pallet_evm_precompile_substrate_transfer::{
            SubstrateTransferPrecompile, SubstrateTransferPrecompileCall,
        };
        use sp_core::{H160, H256, U256};
        use sp_runtime::AccountId32;

        const PRECOMPILE: u64 = 4049;
        const GAS_LIMIT: u64 = 1_000_000;
        const AMOUNT: u128 = 1_000;

        fn destination() -> AccountId32 {
            AccountId32::new([0x42; 32])
        }

        /// Sends `amount` to `destination` through the production runner and storage meter.
        fn transfer(destination: &AccountId32, amount: u128) -> CallInfo {
            let call = SubstrateTransferPrecompileCall::<Runtime, ()>::transfer_substrate {
                destination: H256::from(*AsRef::<[u8; 32]>::as_ref(destination)),
                amount: amount.into(),
            };
            <Runtime as pallet_evm::Config>::Runner::call(
                sender(),
                H160::from_low_u64_be(PRECOMPILE),
                call.into(),
                U256::zero(),
                GAS_LIMIT,
                Some(U256::from(base_fee())),
                Some(U256::zero()),
                None,
                vec![],
                vec![],
                true,
                false,
                Some(
                    <Runtime as pallet_evm::Config>::GasWeightMapping::gas_to_weight(
                        GAS_LIMIT, true,
                    ),
                ),
                Some(0),
                <Runtime as pallet_evm::Config>::config(),
            )
            .expect("the runner accepts the call")
        }

        #[test]
        fn new_account_allowance_covers_the_stored_account_entry() {
            new_test_ext().execute_with(|| {
                assert!(transfer(&destination(), AMOUNT).exit_reason.is_succeed());

                let key = frame_system::Account::<Runtime>::hashed_key_for(destination());
                let value = unhashed::get_raw(&key).expect("account is stored");
                let allowance =
                    SubstrateTransferPrecompile::<Runtime, ()>::new_account_storage_growth();
                assert!(allowance >= (key.len() + value.len()) as u64);
            });
        }

        #[test]
        fn transfer_creates_the_destination_and_then_tops_it_up() {
            new_test_ext().execute_with(|| {
                assert!(!System::account_exists(&destination()));

                assert!(transfer(&destination(), AMOUNT).exit_reason.is_succeed());
                assert_eq!(
                    pallet_balances::Pallet::<Runtime>::free_balance(destination()),
                    AMOUNT
                );

                assert!(transfer(&destination(), AMOUNT).exit_reason.is_succeed());
                assert_eq!(
                    pallet_balances::Pallet::<Runtime>::free_balance(destination()),
                    2 * AMOUNT
                );
            });
        }

        #[test]
        fn failed_transfer_to_fresh_destination_leaves_no_account_behind() {
            new_test_ext().execute_with(|| {
                assert!(transfer(&destination(), u128::MAX).exit_reason.is_revert());
                assert!(!System::account_exists(&destination()));
            });
        }
    }

    /// Nomination pools receive staking events through `pallet_staking::Config::EventListeners`.
    /// Behavioural coverage lives in `pallet_nomination_pools`' own tests; this checks the
    /// runtime wires the listener up.
    #[test]
    fn nomination_pools_are_registered_as_staking_event_listeners() {
        use core::any::TypeId;

        assert_eq!(
            TypeId::of::<<Runtime as pallet_staking::Config>::EventListeners>(),
            TypeId::of::<NominationPools>(),
            "pallet_staking::Config::EventListeners must be NominationPools",
        );
    }

    #[test]
    fn configured_base_extrinsic_weight_is_evm_compatible() {
        let min_ethereum_transaction_weight = WeightPerGas::get() * 21_000;
        let base_extrinsic = <Runtime as frame_system::Config>::BlockWeights::get()
            .get(frame_support::dispatch::DispatchClass::Normal)
            .base_extrinsic;
        assert!(base_extrinsic.ref_time() <= min_ethereum_transaction_weight.ref_time());
    }

    #[test]
    fn babe_follows_session_disabled_validators() {
        use frame_support::traits::DisabledValidators as _;
        use sp_runtime::BuildStorage as _;

        let storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        sp_io::TestExternalities::new(storage).execute_with(|| {
            let validators: Vec<super::AccountId> =
                (1u8..=4).map(|i| super::AccountId::from([i; 32])).collect();
            pallet_session::Validators::<Runtime>::put(validators);

            type Babe = <Runtime as pallet_babe::Config>::DisabledValidators;
            assert!(!Babe::is_disabled(1));
            assert!(pallet_session::Pallet::<Runtime>::disable_index(1));
            assert!(Babe::is_disabled(1));
            assert!(!Babe::is_disabled(0));
        });
    }
}

#[cfg(test)]
mod grandpa_equivocation_tests {
    use super::*;
    use fg_primitives::runtime_decl_for_grandpa_api::GrandpaApiV3;
    use frame_support::{assert_err, assert_ok, traits::Hooks};
    use sp_consensus_babe::digests::{PreDigest, SecondaryPlainPreDigest};
    use sp_core::{
        ed25519,
        offchain::{testing::TestTransactionPoolExt, TransactionPoolExt},
        sr25519, Pair,
    };
    use sp_runtime::{
        traits::Dispatchable,
        transaction_validity::{InvalidTransaction, TransactionSource},
        BuildStorage, Digest, DigestItem,
    };

    const VALIDATORS: [&str; 4] = ["//Alice", "//Bob", "//Charlie", "//Dave"];

    fn stash(seed: &str) -> AccountId {
        sr25519::Pair::from_string(seed, None)
            .unwrap()
            .public()
            .into()
    }

    fn grandpa_pair(seed: &str) -> ed25519::Pair {
        ed25519::Pair::from_string(seed, None).unwrap()
    }

    fn new_test_ext() -> sp_io::TestExternalities {
        let stashes: Vec<_> = VALIDATORS.iter().map(|s| stash(s)).collect();
        let t = RuntimeGenesisConfig {
            balances: BalancesConfig {
                balances: stashes
                    .iter()
                    .map(|a| (a.clone(), 1_000_000 * CTC))
                    .collect(),
                ..Default::default()
            },
            babe: BabeConfig {
                epoch_config: BABE_GENESIS_EPOCH_CONFIG,
                ..Default::default()
            },
            session: SessionConfig {
                keys: VALIDATORS
                    .iter()
                    .map(|seed| {
                        let keys = opaque::SessionKeys {
                            grandpa: grandpa_pair(seed).public().into(),
                            babe: sr25519::Pair::from_string(seed, None)
                                .unwrap()
                                .public()
                                .into(),
                            im_online: sr25519::Pair::from_string(seed, None)
                                .unwrap()
                                .public()
                                .into(),
                        };
                        (stash(seed), stash(seed), keys)
                    })
                    .collect(),
                ..Default::default()
            },
            // No invulnerables, so the offence has an economic consequence to assert on.
            staking: StakingConfig {
                validator_count: VALIDATORS.len() as u32,
                minimum_validator_count: 1,
                stakers: stashes
                    .iter()
                    .map(|a| (a.clone(), a.clone(), 100_000 * CTC, StakerStatus::Validator))
                    .collect(),
                slash_reward_fraction: Perbill::from_percent(10),
                ..Default::default()
            },
            ..Default::default()
        }
        .build_storage()
        .unwrap();
        t.into()
    }

    /// Author a block through BABE so the session handlers see an initialized epoch, rotate
    /// the session, and enact the GRANDPA change it schedules.
    fn start_session() {
        let number = System::block_number() + 1;
        let pre_digest = PreDigest::SecondaryPlain(SecondaryPlainPreDigest {
            authority_index: 0,
            slot: (number as u64).into(),
        });
        let digest = Digest {
            logs: vec![DigestItem::PreRuntime(
                sp_consensus_babe::BABE_ENGINE_ID,
                pre_digest.encode(),
            )],
        };
        System::reset_events();
        System::initialize(&number, &System::parent_hash(), &digest);
        <Babe as Hooks<BlockNumber>>::on_initialize(number);
        // Count every validator as online so ImOnline does not report them, which would
        // otherwise slash and disable validators behind the assertions below.
        for validator in Session::validators() {
            pallet_im_online::AuthoredBlocks::<Runtime>::insert(
                Session::current_index(),
                validator,
                1,
            );
        }
        Session::rotate_session();
        <Babe as Hooks<BlockNumber>>::on_finalize(number);
        <Grandpa as Hooks<BlockNumber>>::on_finalize(number);
        let header = System::finalize();
        System::set_parent_hash(header.hash());
    }

    fn advance_sets(min_set_id: u64) {
        while Grandpa::current_set_id() < min_set_id {
            start_session();
        }
    }

    fn advance_eras(eras: u32) {
        let target = Staking::active_era().unwrap().index + eras;
        while Staking::active_era().unwrap().index < target {
            start_session();
        }
    }

    fn equivocation_proof(
        set_id: u64,
        round: u64,
        signer: &ed25519::Pair,
        identity: GrandpaId,
        targets: [(Hash, BlockNumber); 2],
    ) -> fg_primitives::EquivocationProof<Hash, BlockNumber> {
        let sign = |(target_hash, target_number): (Hash, BlockNumber)| {
            let prevote = finality_grandpa::Prevote {
                target_hash,
                target_number,
            };
            let payload = fg_primitives::localized_payload(
                round,
                set_id,
                &finality_grandpa::Message::Prevote(prevote.clone()),
            );
            (prevote, signer.sign(&payload).into())
        };
        fg_primitives::EquivocationProof::new(
            set_id,
            fg_primitives::Equivocation::Prevote(finality_grandpa::Equivocation {
                round_number: round,
                identity,
                first: sign(targets[0]),
                second: sign(targets[1]),
            }),
        )
    }

    fn conflicting_proof(
        set_id: u64,
        signer: &ed25519::Pair,
    ) -> fg_primitives::EquivocationProof<Hash, BlockNumber> {
        let targets = [(Hash::repeat_byte(1), 10), (Hash::repeat_byte(2), 10)];
        equivocation_proof(set_id, 1, signer, signer.public().into(), targets)
    }

    fn ownership_proof(authority: &ed25519::Pair) -> fg_primitives::OpaqueKeyOwnershipProof {
        <Runtime as GrandpaApiV3<Block>>::generate_key_ownership_proof(
            Grandpa::current_set_id(),
            authority.public().into(),
        )
        .expect("historical session proofs are always generated")
    }

    fn report(
        proof: fg_primitives::EquivocationProof<Hash, BlockNumber>,
        key_owner_proof: fg_primitives::OpaqueKeyOwnershipProof,
    ) -> frame_support::dispatch::DispatchResultWithPostInfo {
        Grandpa::report_equivocation_unsigned(
            RuntimeOrigin::none(),
            Box::new(proof),
            key_owner_proof.decode().unwrap(),
        )
    }

    fn grandpa_offences() -> usize {
        pallet_offences::ConcurrentReportsIndex::<Runtime>::iter_prefix(*b"grandpa:equivoca")
            .map(|(_, reports)| reports.len())
            .sum()
    }

    fn validator_index(seed: &str) -> u32 {
        Session::validators()
            .iter()
            .position(|v| *v == stash(seed))
            .unwrap() as u32
    }

    #[test]
    fn report_submitted_through_runtime_api_reaches_offences_staking_and_session() {
        let mut ext = new_test_ext();
        let (pool, pool_state) = TestTransactionPoolExt::new();
        ext.register_extension(TransactionPoolExt::new(pool));

        ext.execute_with(|| {
            // Go past the first sets: the report is checked against the previous set's
            // session too, which must not have been pruned.
            advance_sets(3);
            let offender = grandpa_pair(VALIDATORS[1]);
            let set_id = Grandpa::current_set_id();
            let era = Staking::active_era().unwrap().index;
            let offender_index = validator_index(VALIDATORS[1]);

            // What the client does on detecting conflicting votes.
            let key_owner_proof = ownership_proof(&offender);
            assert_eq!(
                <Runtime as GrandpaApiV3<Block>>::submit_report_equivocation_unsigned_extrinsic(
                    conflicting_proof(set_id, &offender),
                    key_owner_proof,
                ),
                Some(())
            );

            let tx = pool_state
                .write()
                .transactions
                .pop()
                .expect("report must reach the pool");
            let xt = UncheckedExtrinsic::decode(&mut &tx[..]).unwrap();
            let call = xt.0.function;
            let RuntimeCall::Grandpa(ref grandpa_call) = call else {
                panic!("unexpected call submitted: {call:?}");
            };
            assert_ok!(
                <Grandpa as sp_runtime::traits::ValidateUnsigned>::validate_unsigned(
                    TransactionSource::Local,
                    grandpa_call,
                )
            );
            // Reports are only accepted from the local node or in a block, never gossiped.
            assert_err!(
                <Grandpa as sp_runtime::traits::ValidateUnsigned>::validate_unsigned(
                    TransactionSource::External,
                    grandpa_call,
                ),
                InvalidTransaction::Call
            );
            assert_ok!(call.clone().dispatch(RuntimeOrigin::none()));

            assert_eq!(grandpa_offences(), 1);
            assert!(System::events().iter().any(|r| matches!(
                &r.event,
                RuntimeEvent::Offences(pallet_offences::Event::Offence { kind, .. })
                    if *kind == *b"grandpa:equivoca"
            )));
            assert!(
                pallet_staking::ValidatorSlashInEra::<Runtime>::get(era, stash(VALIDATORS[1]))
                    .is_some()
            );
            assert!(System::events().iter().any(|r| matches!(
                &r.event,
                RuntimeEvent::Staking(pallet_staking::Event::SlashReported { validator, .. })
                    if *validator == stash(VALIDATORS[1])
            )));
            assert!(Session::disabled_validators().contains(&offender_index));

            // The same offence cannot be reported twice.
            assert_err!(
                <Grandpa as sp_runtime::traits::ValidateUnsigned>::validate_unsigned(
                    TransactionSource::Local,
                    grandpa_call,
                ),
                InvalidTransaction::Stale
            );
            assert_err!(
                call.dispatch(RuntimeOrigin::none()).map_err(|e| e.error),
                pallet_grandpa::Error::<Runtime>::DuplicateOffenceReport
            );
        });
    }

    #[test]
    fn report_for_a_previous_set_is_accepted() {
        new_test_ext().execute_with(|| {
            advance_sets(3);
            let offender = grandpa_pair(VALIDATORS[2]);
            let set_id = Grandpa::current_set_id();
            let key_owner_proof = ownership_proof(&offender);

            // Report as late as possible: staking keeps the historical session roots that key
            // ownership proofs are checked against for `BondingDuration` eras.
            advance_eras(BondingDuration::get());
            assert!(pallet_grandpa::SetIdSession::<Runtime>::get(set_id - 1).is_some());

            assert_ok!(report(
                conflicting_proof(set_id, &offender),
                key_owner_proof
            ));
            assert_eq!(grandpa_offences(), 1);
        });
    }

    #[test]
    fn report_for_a_pruned_set_is_rejected() {
        new_test_ext().execute_with(|| {
            advance_sets(3);
            let offender = grandpa_pair(VALIDATORS[2]);
            let set_id = Grandpa::current_set_id();
            let key_owner_proof = ownership_proof(&offender);

            // One era later than above, the session the proof was made for has been pruned.
            advance_eras(BondingDuration::get() + 1);

            assert_err!(
                report(conflicting_proof(set_id, &offender), key_owner_proof).map_err(|e| e.error),
                pallet_grandpa::Error::<Runtime>::InvalidKeyOwnershipProof
            );
            assert_eq!(grandpa_offences(), 0);
        });
    }

    #[test]
    fn invalid_reports_are_rejected() {
        new_test_ext().execute_with(|| {
            advance_sets(3);
            let offender = grandpa_pair(VALIDATORS[1]);
            let set_id = Grandpa::current_set_id();

            // Two votes for the same target are not an equivocation.
            let same = (Hash::repeat_byte(1), 10);
            assert_err!(
                report(
                    equivocation_proof(
                        set_id,
                        1,
                        &offender,
                        offender.public().into(),
                        [same, same]
                    ),
                    ownership_proof(&offender),
                )
                .map_err(|e| e.error),
                pallet_grandpa::Error::<Runtime>::InvalidEquivocationProof
            );

            // Votes signed by someone other than the authority they claim to be from.
            let forged = equivocation_proof(
                set_id,
                1,
                &grandpa_pair(VALIDATORS[3]),
                offender.public().into(),
                [(Hash::repeat_byte(1), 10), (Hash::repeat_byte(2), 10)],
            );
            assert_err!(
                report(forged, ownership_proof(&offender)).map_err(|e| e.error),
                pallet_grandpa::Error::<Runtime>::InvalidEquivocationProof
            );

            // Ownership proof for a different authority than the offender.
            assert_err!(
                report(
                    conflicting_proof(set_id, &offender),
                    ownership_proof(&grandpa_pair(VALIDATORS[0]))
                )
                .map_err(|e| e.error),
                pallet_grandpa::Error::<Runtime>::InvalidKeyOwnershipProof
            );

            // A set id the ownership proof's session does not belong to.
            assert_err!(
                report(
                    conflicting_proof(set_id + 1, &offender),
                    ownership_proof(&offender)
                )
                .map_err(|e| e.error),
                pallet_grandpa::Error::<Runtime>::InvalidEquivocationProof
            );

            // An authority outside the validator set gets a proof, but only one of absence.
            let outsider = grandpa_pair("//Eve");
            let call = pallet_grandpa::Call::<Runtime>::report_equivocation_unsigned {
                equivocation_proof: Box::new(conflicting_proof(set_id, &outsider)),
                key_owner_proof: ownership_proof(&outsider).decode().unwrap(),
            };
            assert_err!(
                <Grandpa as sp_runtime::traits::ValidateUnsigned>::validate_unsigned(
                    TransactionSource::Local,
                    &call,
                ),
                InvalidTransaction::BadProof
            );

            assert_eq!(grandpa_offences(), 0);
            assert!(Session::disabled_validators().is_empty());
        });
    }
}

#[cfg(test)]
mod multisig_tests {
    use super::{
        Balances, MultiBlockMigrations, Multisig, MultisigDepositBase, MultisigDepositFactor,
        Runtime, RuntimeCall, RuntimeEvent, RuntimeOrigin, Sudo, System,
    };
    use frame_support::{
        assert_noop, assert_ok,
        dispatch::{GetDispatchInfo, Pays},
        traits::PalletInfoAccess,
    };
    use parity_scale_codec::Encode;
    use sp_core::{storage::well_known_keys, H256};
    use sp_runtime::{
        traits::{Hash, ValidateUnsigned},
        transaction_validity::TransactionSource,
        AccountId32, BuildStorage,
    };

    const THRESHOLD: u16 = 2;

    fn alice() -> AccountId32 {
        AccountId32::new([1; 32])
    }
    fn bob() -> AccountId32 {
        AccountId32::new([2; 32])
    }
    fn charlie() -> AccountId32 {
        AccountId32::new([3; 32])
    }

    fn signers() -> Vec<AccountId32> {
        vec![alice(), bob(), charlie()]
    }

    /// The other signatories as `as_multi` wants them: sorted, without `who`.
    fn others(who: &AccountId32) -> Vec<AccountId32> {
        let mut others: Vec<_> = signers().into_iter().filter(|s| s != who).collect();
        others.sort();
        others
    }

    fn multisig() -> AccountId32 {
        Multisig::multi_account_id(&signers(), THRESHOLD)
    }

    /// Alice, Bob and Charlie are funded; the sudo key is their 2-of-3 multisig, which has no
    /// balance of its own.
    fn new_test_ext() -> sp_io::TestExternalities {
        let mut storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        pallet_balances::GenesisConfig::<Runtime> {
            balances: signers()
                .into_iter()
                .map(|s| (s, 1_000 * super::CTC))
                .collect(),
            ..Default::default()
        }
        .assimilate_storage(&mut storage)
        .unwrap();
        pallet_sudo::GenesisConfig::<Runtime> {
            key: Some(multisig()),
        }
        .assimilate_storage(&mut storage)
        .unwrap();
        let mut ext = sp_io::TestExternalities::new(storage);
        ext.execute_with(|| System::set_block_number(1));
        ext
    }

    fn authorize_upgrade_as_root(code_hash: H256) -> RuntimeCall {
        RuntimeCall::Sudo(pallet_sudo::Call::sudo {
            call: Box::new(RuntimeCall::System(frame_system::Call::authorize_upgrade {
                code_hash,
            })),
        })
    }

    /// Alice opens the operation and Bob's approval executes it. Returns the call hash.
    fn execute_as_multisig(call: RuntimeCall) -> [u8; 32] {
        let call_hash = sp_core::blake2_256(&call.encode());
        let max_weight = call.get_dispatch_info().call_weight;
        assert_ok!(Multisig::as_multi(
            RuntimeOrigin::signed(alice()),
            THRESHOLD,
            others(&alice()),
            None,
            Box::new(call.clone()),
            max_weight,
        ));
        let timepoint = pallet_multisig::Multisigs::<Runtime>::get(multisig(), call_hash)
            .expect("operation is pending")
            .when;
        assert_ok!(Multisig::as_multi(
            RuntimeOrigin::signed(bob()),
            THRESHOLD,
            others(&bob()),
            Some(timepoint),
            Box::new(call),
            max_weight,
        ));
        call_hash
    }

    fn upgrade_authorized(code_hash: H256) -> bool {
        System::events().iter().any(|r| {
            r.event
                == RuntimeEvent::System(frame_system::Event::UpgradeAuthorized {
                    code_hash,
                    check_version: true,
                })
        })
    }

    /// Safe mode and `TxPause` must never cut root off: the multisig that holds the sudo key
    /// stays callable while safe mode is on, and nobody can pause it.
    #[test]
    fn sudo_via_multisig_survives_safe_mode_and_tx_pause() {
        use frame_support::{dispatch::DispatchInfo, traits::Contains};
        use sp_runtime::traits::DispatchTransaction;

        new_test_ext().execute_with(|| {
            assert_ok!(super::SafeMode::force_enter(RuntimeOrigin::root()));
            assert!(super::SafeMode::is_entered());

            // The pool accepts the signatories' `as_multi` instead of refusing it as filtered.
            let code_hash = H256::repeat_byte(0x55);
            let inner = authorize_upgrade_as_root(code_hash);
            let open = RuntimeCall::Multisig(pallet_multisig::Call::as_multi {
                threshold: THRESHOLD,
                other_signatories: others(&alice()),
                maybe_timepoint: None,
                call: Box::new(inner.clone()),
                max_weight: inner.get_dispatch_info().call_weight,
            });
            assert!(<Runtime as frame_system::Config>::BaseCallFilter::contains(
                &open
            ));
            assert_ok!(super::CheckSender::<Runtime>::new().validate_only(
                RuntimeOrigin::signed(alice()),
                &open,
                &DispatchInfo::default(),
                0,
                TransactionSource::External,
                0,
            ));

            // And the operation goes all the way through to root.
            execute_as_multisig(inner);
            assert!(upgrade_authorized(code_hash));

            for call in ["as_multi", "approve_as_multi", "cancel_as_multi"] {
                let name = (
                    b"Multisig".to_vec().try_into().unwrap(),
                    call.as_bytes().to_vec().try_into().unwrap(),
                );
                assert_noop!(
                    super::TxPause::pause(RuntimeOrigin::root(), name),
                    pallet_tx_pause::Error::<Runtime>::Unpausable
                );
            }
        });
    }

    /// Indices are implicit in `construct_runtime!`, so a pallet inserted before the end would
    /// shift every later pallet and break the encoded calls and events clients rely on.
    /// `MultiBlockMigrations` is the last pallet live chains already have: pinning it catches an
    /// insertion anywhere before it, and new pallets are checked relative to it.
    #[test]
    fn multisig_is_appended_after_existing_pallets() {
        assert_eq!(<MultiBlockMigrations as PalletInfoAccess>::index(), 29);
        assert_eq!(
            <Multisig as PalletInfoAccess>::index(),
            <MultiBlockMigrations as PalletInfoAccess>::index() + 1
        );
    }

    #[test]
    fn two_of_three_multisig_dispatches_sudo_calls() {
        new_test_ext().execute_with(|| {
            let code_hash = H256::repeat_byte(0xC0);
            let call = authorize_upgrade_as_root(code_hash);
            let call_hash = sp_core::blake2_256(&call.encode());
            let max_weight = call.get_dispatch_info().call_weight;

            // First approval: opens the operation and reserves the deposit, executes nothing.
            assert_ok!(Multisig::as_multi(
                RuntimeOrigin::signed(alice()),
                THRESHOLD,
                others(&alice()),
                None,
                Box::new(call.clone()),
                max_weight,
            ));
            assert!(!upgrade_authorized(code_hash));
            assert_eq!(
                Balances::reserved_balance(alice()),
                MultisigDepositBase::get() + MultisigDepositFactor::get() * u128::from(THRESHOLD),
            );

            // Second approval reaches the threshold and dispatches the call as the sudo key.
            let timepoint = pallet_multisig::Multisigs::<Runtime>::get(multisig(), call_hash)
                .expect("operation is pending")
                .when;
            assert_ok!(Multisig::as_multi(
                RuntimeOrigin::signed(bob()),
                THRESHOLD,
                others(&bob()),
                Some(timepoint),
                Box::new(call),
                max_weight,
            ));

            System::assert_has_event(RuntimeEvent::Multisig(
                pallet_multisig::Event::MultisigExecuted {
                    approving: bob(),
                    timepoint,
                    multisig: multisig(),
                    call_hash,
                    result: Ok(()),
                },
            ));
            System::assert_has_event(RuntimeEvent::Sudo(pallet_sudo::Event::Sudid {
                sudo_result: Ok(()),
            }));
            assert!(upgrade_authorized(code_hash));
            assert!(pallet_multisig::Multisigs::<Runtime>::get(multisig(), call_hash).is_none());
            assert_eq!(Balances::reserved_balance(alice()), 0);
        });
    }

    /// The recommended upgrade flow: the multisig authorizes a code hash through sudo, then anyone
    /// supplies the code, unsigned or signed, without paying a fee. The hash is authorized without
    /// version checks because a unit test has no wasm with a higher spec version; the
    /// runtime-upgrade workflow covers the checked path.
    #[test]
    fn multisig_authorized_upgrade_is_applied_without_a_fee() {
        new_test_ext().execute_with(|| {
            let code = b"not a real runtime".to_vec();
            let code_hash = <Runtime as frame_system::Config>::Hashing::hash(&code);
            let apply = frame_system::Call::apply_authorized_upgrade { code: code.clone() };

            execute_as_multisig(RuntimeCall::Sudo(pallet_sudo::Call::sudo {
                call: Box::new(RuntimeCall::System(
                    frame_system::Call::authorize_upgrade_without_checks { code_hash },
                )),
            }));
            System::assert_has_event(RuntimeEvent::System(
                frame_system::Event::UpgradeAuthorized {
                    code_hash,
                    check_version: false,
                },
            ));

            // The pool accepts the code from an unsigned extrinsic.
            assert_ok!(System::validate_unsigned(
                TransactionSource::External,
                &apply
            ));

            // A signed submitter, who is not a signer, pays nothing.
            let dave = AccountId32::new([4; 32]);
            let applied =
                System::apply_authorized_upgrade(RuntimeOrigin::signed(dave), code.clone())
                    .expect("authorized code is applied");
            assert_eq!(applied.pays_fee, Pays::No);
            System::assert_has_event(RuntimeEvent::System(frame_system::Event::CodeUpdated));
            assert_eq!(
                frame_support::storage::unhashed::get_raw(well_known_keys::CODE),
                Some(code)
            );

            // The authorization is used up.
            assert!(System::validate_unsigned(TransactionSource::External, &apply).is_err());
        });
    }

    /// A sudo call that fails still completes the multisig operation: it is cleared and the
    /// deposit is returned, and the failure shows in `Sudid`.
    #[test]
    fn a_failing_sudo_call_clears_the_operation_and_refunds_the_deposit() {
        new_test_ext().execute_with(|| {
            // Dave holds nothing, so moving his funds fails even with root.
            let failing = RuntimeCall::Balances(pallet_balances::Call::force_transfer {
                source: AccountId32::new([4; 32]).into(),
                dest: alice().into(),
                value: super::CTC,
            });
            let call_hash = execute_as_multisig(RuntimeCall::Sudo(pallet_sudo::Call::sudo {
                call: Box::new(failing),
            }));

            assert!(System::events().iter().any(|r| matches!(
                r.event,
                RuntimeEvent::Sudo(pallet_sudo::Event::Sudid {
                    sudo_result: Err(_)
                })
            )));
            assert!(pallet_multisig::Multisigs::<Runtime>::get(multisig(), call_hash).is_none());
            assert_eq!(Balances::reserved_balance(alice()), 0);
        });
    }

    #[test]
    fn a_single_signer_is_not_the_sudo_key() {
        new_test_ext().execute_with(|| {
            let remark = RuntimeCall::System(frame_system::Call::remark { remark: vec![] });
            assert_noop!(
                Sudo::sudo(RuntimeOrigin::signed(alice()), Box::new(remark)),
                pallet_sudo::Error::<Runtime>::RequireSudo,
            );
        });
    }
}

#[cfg(test)]
mod maintenance_tests {
    use super::{
        Attestation, CheckSender, MaintenanceOperators, Multisig, Runtime, RuntimeCall,
        RuntimeOrigin, SafeMode, SafeModeDuration, System, TxPause, CTC,
    };
    use fp_self_contained::SelfContainedCall;
    use frame_support::{
        assert_noop, assert_ok,
        dispatch::{DispatchInfo, GetDispatchInfo},
        traits::{Contains, Hooks, PalletInfoAccess},
    };
    use parity_scale_codec::Decode;
    use sp_core::{H160, H256, U256};
    use sp_runtime::{
        traits::{DispatchTransaction, Dispatchable},
        transaction_validity::{InvalidTransaction, TransactionSource, TransactionValidityError},
        AccountId32, BuildStorage, DispatchError,
    };

    type Filter = <Runtime as frame_system::Config>::BaseCallFilter;

    fn alice() -> AccountId32 {
        AccountId32::new([1; 32])
    }

    fn new_test_ext() -> sp_io::TestExternalities {
        let mut storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        pallet_balances::GenesisConfig::<Runtime> {
            balances: vec![(alice(), 1_000 * CTC)],
            ..Default::default()
        }
        .assimilate_storage(&mut storage)
        .unwrap();
        let mut ext = sp_io::TestExternalities::new(storage);
        ext.execute_with(|| System::set_block_number(1));
        ext
    }

    fn transfer() -> RuntimeCall {
        RuntimeCall::Balances(pallet_balances::Call::transfer_keep_alive {
            dest: AccountId32::new([2; 32]).into(),
            value: CTC,
        })
    }

    fn name(pallet: &str, call: &str) -> pallet_tx_pause::RuntimeCallNameOf<Runtime> {
        (
            pallet.as_bytes().to_vec().try_into().unwrap(),
            call.as_bytes().to_vec().try_into().unwrap(),
        )
    }

    /// An Ethereum transaction with a well-formed but meaningless signature: the filter guard
    /// runs before the signature is used.
    fn eth_transact() -> RuntimeCall {
        let signature = ethereum::legacy::TransactionSignature::new(
            27,
            H256::repeat_byte(1),
            H256::repeat_byte(1),
        )
        .unwrap();
        let transaction = ethereum::TransactionV3::Legacy(ethereum::LegacyTransaction {
            nonce: U256::zero(),
            gas_price: U256::from(1_000_000_000u64),
            gas_limit: U256::from(21_000u64),
            action: ethereum::TransactionAction::Call(H160::repeat_byte(0xBB)),
            value: U256::zero(),
            input: vec![],
            signature,
        });
        RuntimeCall::Ethereum(pallet_ethereum::Call::transact { transaction })
    }

    fn eth_rejected_as_filtered(call: &RuntimeCall) -> bool {
        let info = call.get_dispatch_info();
        let filtered = Some(Err(TransactionValidityError::Invalid(
            InvalidTransaction::Call,
        )));
        let validate = call
            .validate_self_contained(&H160::repeat_byte(0xAA), &info, 0)
            .map(|v| v.map(|_| ()));
        let pre_dispatch = call.pre_dispatch_self_contained(&H160::repeat_byte(0xAA), &info, 0);
        assert_eq!(validate == filtered, pre_dispatch == filtered);
        pre_dispatch == filtered
    }

    /// Indices are implicit in `construct_runtime!`, so a pallet inserted before the end would
    /// shift every later pallet and break the encoded calls and events clients rely on.
    /// `multisig_is_appended_after_existing_pallets` pins `Multisig`; these follow it.
    #[test]
    fn maintenance_pallets_are_appended_after_existing_pallets() {
        let last = <Multisig as PalletInfoAccess>::index();
        assert_eq!(<SafeMode as PalletInfoAccess>::index(), last + 1);
        assert_eq!(<TxPause as PalletInfoAccess>::index(), last + 2);
        assert_eq!(
            <MaintenanceOperators as PalletInfoAccess>::index(),
            last + 3
        );
    }

    #[test]
    fn outsiders_cannot_enter_safe_mode() {
        new_test_ext().execute_with(|| {
            let alice = RuntimeOrigin::signed(alice());
            assert_noop!(
                SafeMode::force_enter(alice.clone()),
                DispatchError::BadOrigin
            );
            // No deposit is configured, so nobody can enter by bonding funds.
            assert_noop!(
                SafeMode::enter(alice),
                pallet_safe_mode::Error::<Runtime>::NotConfigured
            );
            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));
            assert!(SafeMode::is_entered());
        });
    }

    #[test]
    fn safe_mode_blocks_user_calls_but_keeps_consensus_and_admin_calls() {
        new_test_ext().execute_with(|| {
            assert!(Filter::contains(&transfer()));
            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));

            assert!(!Filter::contains(&transfer()));
            assert_noop!(
                transfer().dispatch(RuntimeOrigin::signed(alice())),
                frame_system::Error::<Runtime>::CallFiltered
            );
            for exempt in [
                RuntimeCall::Timestamp(pallet_timestamp::Call::set { now: 1 }),
                RuntimeCall::DynamicFee(pallet_dynamic_fee::Call::note_min_gas_price_target {
                    target: U256::one(),
                }),
                RuntimeCall::System(frame_system::Call::remark { remark: vec![] }),
                RuntimeCall::Sudo(pallet_sudo::Call::sudo {
                    call: Box::new(transfer()),
                }),
            ] {
                assert!(Filter::contains(&exempt), "{exempt:?} must stay callable");
            }
            for pallet in ["ImOnline", "Babe", "Grandpa", "Session"] {
                assert!(super::is_maintenance_exempt(pallet.as_bytes()));
            }
        });
    }

    #[test]
    fn safe_mode_lifts_itself_when_the_duration_runs_out() {
        new_test_ext().execute_with(|| {
            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));
            let until = 1 + SafeModeDuration::get();

            SafeMode::on_initialize(until);
            assert!(SafeMode::is_entered());

            SafeMode::on_initialize(until + 1);
            assert!(!SafeMode::is_entered());
            assert!(Filter::contains(&transfer()));
        });
    }

    #[test]
    fn tx_pause_blocks_one_call_and_refuses_exempt_pallets() {
        new_test_ext().execute_with(|| {
            assert_noop!(
                TxPause::pause(
                    RuntimeOrigin::signed(alice()),
                    name("Balances", "transfer_keep_alive")
                ),
                DispatchError::BadOrigin
            );
            assert_ok!(TxPause::pause(
                RuntimeOrigin::root(),
                name("Balances", "transfer_keep_alive")
            ));
            assert!(!Filter::contains(&transfer()));
            assert!(Filter::contains(&RuntimeCall::Balances(
                pallet_balances::Call::transfer_allow_death {
                    dest: AccountId32::new([2; 32]).into(),
                    value: CTC,
                }
            )));

            for pallet in [
                "Sudo",
                "Multisig",
                "Timestamp",
                "DynamicFee",
                "ImOnline",
                "SafeMode",
            ] {
                assert_noop!(
                    TxPause::pause(RuntimeOrigin::root(), name(pallet, "any")),
                    pallet_tx_pause::Error::<Runtime>::Unpausable
                );
            }

            assert_ok!(TxPause::unpause(
                RuntimeOrigin::root(),
                name("Balances", "transfer_keep_alive")
            ));
            assert!(Filter::contains(&transfer()));
        });
    }

    /// Ethereum transactions pay their fee inside the dispatch, so one the filter refuses at
    /// dispatch would be included for free. The pool and block builder must refuse it instead.
    #[test]
    fn filtered_ethereum_transactions_are_rejected_before_inclusion() {
        new_test_ext().execute_with(|| {
            let call = eth_transact();
            assert!(!eth_rejected_as_filtered(&call));

            assert_ok!(TxPause::pause(
                RuntimeOrigin::root(),
                name("Ethereum", "transact")
            ));
            assert!(eth_rejected_as_filtered(&call));
            assert_ok!(TxPause::unpause(
                RuntimeOrigin::root(),
                name("Ethereum", "transact")
            ));
            assert!(!eth_rejected_as_filtered(&call));

            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));
            assert!(eth_rejected_as_filtered(&call));
        });
    }

    fn operator() -> AccountId32 {
        AccountId32::new([7; 32])
    }

    #[test]
    fn only_root_manages_maintenance_operators() {
        new_test_ext().execute_with(|| {
            assert_noop!(
                MaintenanceOperators::add_member(RuntimeOrigin::signed(alice()), operator().into()),
                DispatchError::BadOrigin
            );
            assert_ok!(MaintenanceOperators::add_member(
                RuntimeOrigin::root(),
                operator().into()
            ));
            assert!(MaintenanceOperators::contains(&operator()));
        });
    }

    #[test]
    fn maintenance_operators_run_safe_mode_and_tx_pause() {
        new_test_ext().execute_with(|| {
            let op = RuntimeOrigin::signed(operator());
            // Not a member yet.
            assert_noop!(SafeMode::force_enter(op.clone()), DispatchError::BadOrigin);
            assert_noop!(
                TxPause::pause(op.clone(), name("Balances", "transfer_keep_alive")),
                DispatchError::BadOrigin
            );

            assert_ok!(MaintenanceOperators::add_member(
                RuntimeOrigin::root(),
                operator().into()
            ));

            assert_ok!(SafeMode::force_enter(op.clone()));
            assert_eq!(
                pallet_safe_mode::EnteredUntil::<Runtime>::get(),
                Some(1 + SafeModeDuration::get())
            );
            // Only root extends, so an operator cannot stretch a halt indefinitely.
            assert_noop!(SafeMode::force_extend(op.clone()), DispatchError::BadOrigin);
            assert_ok!(SafeMode::force_extend(RuntimeOrigin::root()));
            assert_eq!(
                pallet_safe_mode::EnteredUntil::<Runtime>::get(),
                Some(1 + 2 * SafeModeDuration::get())
            );
            // Only root ends safe mode early, so an operator cannot undo one root entered.
            assert_noop!(SafeMode::force_exit(op.clone()), DispatchError::BadOrigin);
            assert_ok!(SafeMode::force_exit(RuntimeOrigin::root()));
            assert!(!SafeMode::is_entered());

            assert_ok!(TxPause::pause(
                op.clone(),
                name("Balances", "transfer_keep_alive")
            ));
            assert!(!Filter::contains(&transfer()));
            // Members cannot pause the admin path either.
            assert_noop!(
                TxPause::pause(op.clone(), name("Sudo", "sudo")),
                pallet_tx_pause::Error::<Runtime>::Unpausable
            );
            assert_noop!(
                TxPause::unpause(op.clone(), name("Balances", "transfer_keep_alive")),
                DispatchError::BadOrigin
            );
            assert_ok!(TxPause::unpause(
                RuntimeOrigin::root(),
                name("Balances", "transfer_keep_alive")
            ));
            assert!(Filter::contains(&transfer()));

            // Once removed, the account has no say.
            assert_ok!(MaintenanceOperators::remove_member(
                RuntimeOrigin::root(),
                operator().into()
            ));
            assert_noop!(SafeMode::force_enter(op), DispatchError::BadOrigin);
        });
    }

    #[test]
    fn maintenance_operators_are_capped() {
        new_test_ext().execute_with(|| {
            for i in 0..super::MaxMaintenanceOperators::get() {
                assert_ok!(MaintenanceOperators::add_member(
                    RuntimeOrigin::root(),
                    AccountId32::new([10 + i as u8; 32]).into()
                ));
            }
            assert_noop!(
                MaintenanceOperators::add_member(RuntimeOrigin::root(), operator().into()),
                pallet_membership::Error::<Runtime, pallet_membership::Instance2>::TooManyMembers
            );
        });
    }

    /// A `commit_attestation` call. The contents do not matter to the filter, so it is decoded
    /// from zeroes rather than built and signed.
    fn commit_attestation() -> RuntimeCall {
        let mut bytes = vec![<Attestation as PalletInfoAccess>::index() as u8, 9];
        bytes.extend([0u8; 512]);
        let call = RuntimeCall::decode(&mut &bytes[..]).unwrap();
        assert!(matches!(
            call,
            RuntimeCall::Attestation(pallet_attestation::Call::commit_attestation { .. })
        ));
        call
    }

    #[test]
    fn attestation_commits_pass_safe_mode_but_not_tx_pause() {
        new_test_ext().execute_with(|| {
            let commit = commit_attestation();
            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));
            assert!(Filter::contains(&commit));
            // Only the commit: other attestation calls stay blocked.
            assert!(!Filter::contains(&RuntimeCall::Attestation(
                pallet_attestation::Call::withdraw_unbonded {}
            )));

            assert_ok!(TxPause::pause(
                RuntimeOrigin::root(),
                name("Attestation", "commit_attestation")
            ));
            assert!(!Filter::contains(&commit));
        });
    }

    fn check_sender(call: &RuntimeCall) -> Result<(), TransactionValidityError> {
        CheckSender::<Runtime>::new()
            .validate_only(
                RuntimeOrigin::signed(alice()),
                call,
                &DispatchInfo::default(),
                0,
                TransactionSource::External,
                0,
            )
            .map(|_| ())
    }

    /// A signed call the filter refuses would be included and charged its fee only to fail with
    /// `CallFiltered`. The pool and block builder refuse it instead.
    #[test]
    fn filtered_signed_calls_are_rejected_before_inclusion() {
        new_test_ext().execute_with(|| {
            let filtered = Err(InvalidTransaction::Call.into());
            assert_ok!(check_sender(&transfer()));

            assert_ok!(TxPause::pause(
                RuntimeOrigin::root(),
                name("Balances", "transfer_keep_alive")
            ));
            assert_eq!(check_sender(&transfer()), filtered);
            assert_ok!(TxPause::unpause(
                RuntimeOrigin::root(),
                name("Balances", "transfer_keep_alive")
            ));

            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));
            assert_eq!(check_sender(&transfer()), filtered);
            assert_ok!(check_sender(&RuntimeCall::Sudo(pallet_sudo::Call::sudo {
                call: Box::new(transfer()),
            })));
            assert_ok!(check_sender(&commit_attestation()));
        });
    }
}

#[cfg(test)]
mod sudo_timelock_tests {
    use super::{
        Balances, MaintenanceOperators, Preimage, Proxy, ProxyFilter, Runtime, RuntimeCall,
        RuntimeEvent, RuntimeOrigin, SafeMode, Scheduler, Sudo, System, TxPause, CTC, SUDO_DELAY,
    };
    use frame_support::{
        assert_noop, assert_ok,
        traits::{Hooks, PalletInfoAccess},
    };
    use sp_core::H256;
    use sp_runtime::{AccountId32, BuildStorage, DispatchError, DispatchResult};

    /// Stands in for the 3-of-5 multisig.
    fn council() -> AccountId32 {
        AccountId32::new([3; 32])
    }
    /// Stands in for the 4-of-5 multisig.
    fn emergency() -> AccountId32 {
        AccountId32::new([4; 32])
    }
    fn outsider() -> AccountId32 {
        AccountId32::new([9; 32])
    }

    /// Sets the sudo key up the way the rollout does: the council creates a pure proxy, swaps its
    /// own unrestricted access for the two restricted delegates, and sudo is handed over.
    fn new_test_ext() -> (sp_io::TestExternalities, AccountId32) {
        let mut storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        pallet_balances::GenesisConfig::<Runtime> {
            balances: [council(), emergency(), outsider()]
                .map(|who| (who, 1_000 * CTC))
                .to_vec(),
            ..Default::default()
        }
        .assimilate_storage(&mut storage)
        .unwrap();
        pallet_sudo::GenesisConfig::<Runtime> {
            key: Some(outsider()),
        }
        .assimilate_storage(&mut storage)
        .unwrap();
        let mut ext = sp_io::TestExternalities::new(storage);
        let pure = ext.execute_with(|| {
            System::set_block_number(1);
            let pure = Proxy::pure_account(&council(), &ProxyFilter::All, 0, None);
            // The pure proxy pays the deposit for its extra delegates.
            assert_ok!(Balances::transfer_keep_alive(
                RuntimeOrigin::signed(outsider()),
                pure.clone().into(),
                CTC
            ));
            assert_ok!(Proxy::create_pure(
                RuntimeOrigin::signed(council()),
                ProxyFilter::All,
                0,
                0
            ));
            let add = |delegate: AccountId32, proxy_type| {
                RuntimeCall::Proxy(pallet_proxy::Call::add_proxy {
                    delegate: delegate.into(),
                    proxy_type,
                    delay: 0,
                })
            };
            let setup = RuntimeCall::Utility(pallet_utility::Call::batch_all {
                calls: vec![
                    add(council(), ProxyFilter::Timelock),
                    add(emergency(), ProxyFilter::Emergency),
                    RuntimeCall::Proxy(pallet_proxy::Call::remove_proxy {
                        delegate: council().into(),
                        proxy_type: ProxyFilter::All,
                        delay: 0,
                    }),
                ],
            });
            assert_ok!(via_proxy(&council(), &pure, setup));
            assert_ok!(Sudo::set_key(
                RuntimeOrigin::signed(outsider()),
                pure.clone().into()
            ));
            let delegates: Vec<_> = Proxy::proxies(pure.clone())
                .0
                .into_iter()
                .map(|p| (p.delegate, p.proxy_type))
                .collect();
            assert_eq!(
                delegates,
                vec![
                    (council(), ProxyFilter::Timelock),
                    (emergency(), ProxyFilter::Emergency)
                ]
            );
            pure
        });
        (ext, pure)
    }

    /// Dispatches `call` as `real` through `delegate` and returns the inner result.
    fn via_proxy(delegate: &AccountId32, real: &AccountId32, call: RuntimeCall) -> DispatchResult {
        Proxy::proxy(
            RuntimeOrigin::signed(delegate.clone()),
            real.clone().into(),
            None,
            Box::new(call),
        )?;
        System::events()
            .into_iter()
            .rev()
            .find_map(|r| match r.event {
                RuntimeEvent::Proxy(pallet_proxy::Event::ProxyExecuted { result }) => Some(result),
                _ => None,
            })
            .expect("the proxy pallet reports the inner result")
    }

    fn filtered() -> DispatchResult {
        Err(frame_system::Error::<Runtime>::CallFiltered.into())
    }

    fn sudo(call: RuntimeCall) -> RuntimeCall {
        RuntimeCall::Sudo(pallet_sudo::Call::sudo {
            call: Box::new(call),
        })
    }

    fn schedule_after(after: u32, call: RuntimeCall) -> RuntimeCall {
        RuntimeCall::Scheduler(pallet_scheduler::Call::schedule_after {
            after,
            maybe_periodic: None,
            priority: 0,
            call: Box::new(call),
        })
    }

    fn cancel(when: u32) -> RuntimeCall {
        RuntimeCall::Scheduler(pallet_scheduler::Call::cancel { when, index: 0 })
    }

    fn authorize_upgrade() -> RuntimeCall {
        RuntimeCall::System(frame_system::Call::authorize_upgrade {
            code_hash: H256::repeat_byte(0xC0),
        })
    }

    /// Only root can do this, and it leaves a trace to assert on.
    fn root_only() -> RuntimeCall {
        set_storage(1)
    }

    fn set_storage(len: usize) -> RuntimeCall {
        RuntimeCall::System(frame_system::Call::set_storage {
            items: vec![(b"timelock".to_vec(), vec![7; len])],
        })
    }

    fn root_only_ran() -> bool {
        frame_support::storage::unhashed::exists(b"timelock")
    }

    fn run_scheduler_at(block: u32) {
        System::set_block_number(block);
        Scheduler::on_initialize(block);
    }

    /// The block a call scheduled now with the minimum delay runs in.
    fn due() -> u32 {
        System::block_number() + SUDO_DELAY + 1
    }

    #[test]
    fn timelock_pallets_are_appended_after_existing_pallets() {
        let last = <MaintenanceOperators as PalletInfoAccess>::index();
        assert_eq!(<Preimage as PalletInfoAccess>::index(), last + 1);
        assert_eq!(<Scheduler as PalletInfoAccess>::index(), last + 2);
    }

    #[test]
    fn a_scheduled_call_runs_as_root_after_the_delay_and_not_before() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            let due = due();
            let call = schedule_after(SUDO_DELAY, sudo(root_only()));
            assert_ok!(via_proxy(&council(), &pure, call));

            run_scheduler_at(due - 1);
            assert!(!root_only_ran());
            run_scheduler_at(due);
            assert!(root_only_ran());
            System::assert_has_event(RuntimeEvent::Sudo(pallet_sudo::Event::Sudid {
                sudo_result: Ok(()),
            }));
        });
    }

    /// A call over 128 bytes goes through `Preimage`, at no deposit to the sudo key.
    #[test]
    fn a_long_scheduled_call_runs() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            let due = due();
            let call = schedule_after(SUDO_DELAY, sudo(set_storage(10_000)));
            assert_ok!(via_proxy(&council(), &pure, call));
            run_scheduler_at(due);
            assert!(root_only_ran());
        });
    }

    #[test]
    fn the_council_cannot_skip_the_delay() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            let boxed = || Box::new(sudo(root_only()));
            for call in [
                sudo(root_only()),
                sudo(authorize_upgrade()),
                schedule_after(SUDO_DELAY - 1, sudo(root_only())),
                RuntimeCall::Scheduler(pallet_scheduler::Call::schedule_after {
                    after: SUDO_DELAY,
                    maybe_periodic: Some((1, 2)),
                    priority: 0,
                    call: boxed(),
                }),
                RuntimeCall::Scheduler(pallet_scheduler::Call::schedule {
                    when: due(),
                    maybe_periodic: None,
                    priority: 0,
                    call: boxed(),
                }),
                RuntimeCall::Scheduler(pallet_scheduler::Call::schedule_named_after {
                    id: [0; 32],
                    after: SUDO_DELAY,
                    maybe_periodic: None,
                    priority: 0,
                    call: boxed(),
                }),
                RuntimeCall::Utility(pallet_utility::Call::batch_all {
                    calls: vec![sudo(root_only())],
                }),
                RuntimeCall::Proxy(pallet_proxy::Call::add_proxy {
                    delegate: council().into(),
                    proxy_type: ProxyFilter::All,
                    delay: 0,
                }),
            ] {
                assert_eq!(
                    via_proxy(&council(), &pure, call.clone()),
                    filtered(),
                    "{call:?}"
                );
            }
        });
    }

    #[test]
    fn the_emergency_path_runs_any_sudo_call_at_once() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            let name = || {
                (
                    b"Balances".to_vec().try_into().unwrap(),
                    b"transfer_keep_alive".to_vec().try_into().unwrap(),
                )
            };
            for call in [
                RuntimeCall::SafeMode(pallet_safe_mode::Call::force_enter {}),
                RuntimeCall::SafeMode(pallet_safe_mode::Call::force_extend {}),
                RuntimeCall::SafeMode(pallet_safe_mode::Call::force_exit {}),
                RuntimeCall::TxPause(pallet_tx_pause::Call::pause { full_name: name() }),
                RuntimeCall::TxPause(pallet_tx_pause::Call::unpause { ident: name() }),
                authorize_upgrade(),
                root_only(),
                RuntimeCall::Utility(pallet_utility::Call::batch_all {
                    calls: vec![authorize_upgrade()],
                }),
                RuntimeCall::Balances(pallet_balances::Call::force_transfer {
                    source: outsider().into(),
                    dest: council().into(),
                    value: CTC,
                }),
            ] {
                System::reset_events();
                assert_ok!(via_proxy(&emergency(), &pure, sudo(call.clone())));
                System::assert_has_event(RuntimeEvent::Sudo(pallet_sudo::Event::Sudid {
                    sudo_result: Ok(()),
                }));
            }

            let batch =
                |call| RuntimeCall::Utility(pallet_utility::Call::batch_all { calls: vec![call] });
            for call in [
                batch(sudo(authorize_upgrade())),
                RuntimeCall::Sudo(pallet_sudo::Call::remove_key {}),
                schedule_after(0, sudo(root_only())),
                schedule_after(SUDO_DELAY, sudo(root_only())),
                RuntimeCall::Proxy(pallet_proxy::Call::add_proxy {
                    delegate: emergency().into(),
                    proxy_type: ProxyFilter::Emergency,
                    delay: 0,
                }),
            ] {
                assert_eq!(
                    via_proxy(&emergency(), &pure, call.clone()),
                    filtered(),
                    "{call:?}"
                );
            }

            // The rest of the sudo pallet, the key itself included.
            for call in [
                pallet_sudo::Call::sudo_unchecked_weight {
                    call: Box::new(authorize_upgrade()),
                    weight: Default::default(),
                },
                pallet_sudo::Call::sudo_as {
                    who: outsider().into(),
                    call: Box::new(RuntimeCall::System(frame_system::Call::remark {
                        remark: vec![],
                    })),
                },
                pallet_sudo::Call::set_key {
                    new: emergency().into(),
                },
            ] {
                assert_ok!(via_proxy(&emergency(), &pure, RuntimeCall::Sudo(call)));
            }
            assert_eq!(pallet_sudo::Key::<Runtime>::get(), Some(emergency()));
        });
    }

    #[test]
    fn both_multisigs_can_cancel_a_scheduled_call() {
        for who in [council(), emergency()] {
            let (mut ext, pure) = new_test_ext();
            ext.execute_with(|| {
                let due = due();
                let call = schedule_after(SUDO_DELAY, sudo(root_only()));
                assert_ok!(via_proxy(&council(), &pure, call));
                assert_ok!(via_proxy(&who, &pure, cancel(due)));
                run_scheduler_at(due);
                assert!(!root_only_ran());
            });
        }
    }

    /// Signer rotation: the scheduled call acts as the sudo key itself, which may edit its own
    /// delegates once the delay has passed.
    #[test]
    fn delegates_can_be_replaced_through_the_timelock() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            let new_council = AccountId32::new([5; 32]);
            let new_emergency = AccountId32::new([6; 32]);
            let add = |delegate: &AccountId32, proxy_type| {
                RuntimeCall::Proxy(pallet_proxy::Call::add_proxy {
                    delegate: delegate.clone().into(),
                    proxy_type,
                    delay: 0,
                })
            };
            let remove = |delegate: AccountId32, proxy_type| {
                RuntimeCall::Proxy(pallet_proxy::Call::remove_proxy {
                    delegate: delegate.into(),
                    proxy_type,
                    delay: 0,
                })
            };
            let rotate = RuntimeCall::Utility(pallet_utility::Call::batch_all {
                calls: vec![
                    add(&new_council, ProxyFilter::Timelock),
                    add(&new_emergency, ProxyFilter::Emergency),
                    remove(council(), ProxyFilter::Timelock),
                    remove(emergency(), ProxyFilter::Emergency),
                ],
            });
            let due = due();
            let call = schedule_after(SUDO_DELAY, rotate);
            assert_ok!(via_proxy(&council(), &pure, call));
            run_scheduler_at(due);

            let delegates: Vec<_> = Proxy::proxies(pure.clone())
                .0
                .into_iter()
                .map(|p| (p.delegate, p.proxy_type))
                .collect();
            assert_eq!(
                delegates,
                vec![
                    (new_council, ProxyFilter::Timelock),
                    (new_emergency, ProxyFilter::Emergency)
                ]
            );
        });
    }

    /// The check operators run before handing over sudo: a delegate that reaches the pure proxy
    /// gets the scheduler's `BadOrigin`, not a proxy or filter error.
    #[test]
    fn delegates_can_be_checked_before_the_handover() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            pallet_sudo::Key::<Runtime>::put(outsider());
            for who in [council(), emergency()] {
                assert_eq!(
                    via_proxy(&who, &pure, cancel(1)),
                    Err(DispatchError::BadOrigin)
                );
            }
        });
    }

    #[test]
    fn only_the_sudo_key_can_use_the_scheduler() {
        let (mut ext, _) = new_test_ext();
        ext.execute_with(|| {
            let remark = || {
                Box::new(RuntimeCall::System(frame_system::Call::remark {
                    remark: vec![],
                }))
            };
            for who in [council(), emergency(), outsider()] {
                assert_noop!(
                    Scheduler::schedule_after(RuntimeOrigin::signed(who), 1, None, 0, remark()),
                    DispatchError::BadOrigin
                );
            }
        });
    }

    /// Safe mode must not stop a call from being scheduled, run or cancelled, and maintenance
    /// operators must not be able to pause the pallets root acts through.
    #[test]
    fn the_timelock_survives_safe_mode_and_tx_pause() {
        let (mut ext, pure) = new_test_ext();
        ext.execute_with(|| {
            assert_ok!(SafeMode::force_enter(RuntimeOrigin::root()));
            let due = due();
            let call = schedule_after(SUDO_DELAY, sudo(root_only()));
            assert_ok!(via_proxy(&council(), &pure, call.clone()));
            assert_ok!(via_proxy(&council(), &pure, cancel(due)));
            assert_ok!(via_proxy(&council(), &pure, call));
            run_scheduler_at(due);
            assert!(root_only_ran());

            // Users still cannot get a blocked call through by proxying it.
            assert_ok!(Proxy::add_proxy(
                RuntimeOrigin::signed(outsider()),
                council().into(),
                ProxyFilter::All,
                0
            ));
            let transfer = RuntimeCall::Balances(pallet_balances::Call::transfer_keep_alive {
                dest: council().into(),
                value: CTC,
            });
            assert_eq!(via_proxy(&council(), &outsider(), transfer), filtered());

            for (pallet, call) in [("Proxy", "proxy"), ("Scheduler", "cancel")] {
                let name = (
                    pallet.as_bytes().to_vec().try_into().unwrap(),
                    call.as_bytes().to_vec().try_into().unwrap(),
                );
                assert_noop!(
                    TxPause::pause(RuntimeOrigin::root(), name),
                    pallet_tx_pause::Error::<Runtime>::Unpausable
                );
            }
        });
    }
}
