// Auto-generated via `yarn polkadot-types-from-chain`, do not edit
/* eslint-disable */

// import type lookup before we augment - in some environments
// this is required to allow for ambient/previous definitions
import '@polkadot/api-base/types/storage';

import type { ApiTypes, AugmentedQuery, QueryableStorageEntry } from '@polkadot/api-base/types';
import type { Data } from '@polkadot/types';
import type { BTreeMap, Bytes, Null, Option, U256, U8aFixed, Vec, bool, u128, u32, u64 } from '@polkadot/types-codec';
import type { AnyNumber, ITuple } from '@polkadot/types-codec/types';
import type { AccountId32, H160, H256, Perbill, Percent, Permill } from '@polkadot/types/interfaces/runtime';
import type {
    AttestorPrimitivesAttestationCheckpoint,
    AttestorPrimitivesAttestor,
    AttestorPrimitivesSignedAttestation,
    Creditcoin3RuntimeOpaqueSessionKeys,
    EthereumBlock,
    EthereumReceiptReceiptV4,
    EthereumTransactionTransactionV3,
    FpRpcTransactionStatus,
    FrameSupportDispatchPerDispatchClassWeight,
    FrameSupportTokensFungibleImbalance,
    FrameSupportTokensMiscIdAmountRuntimeFreezeReason,
    FrameSupportTokensMiscIdAmountRuntimeHoldReason,
    FrameSystemAccountInfo,
    FrameSystemCodeUpgradeAuthorization,
    FrameSystemEventRecord,
    FrameSystemLastRuntimeUpgradeInfo,
    FrameSystemPhase,
    PalletAttestationAttestorElectionPolicy,
    PalletAttestationClearOrRevertCheckpointPruningState,
    PalletAttestationClearOrRevertRemovedChainCleanupPhase,
    PalletAttestationLedgerAttestorLedger,
    PalletAttestationRetiredAttestorBlsKeyEntry,
    PalletBagsListListBag,
    PalletBagsListListNode,
    PalletBalancesAccountData,
    PalletBalancesBalanceLock,
    PalletBalancesReserveData,
    PalletEvmCodeMetadata,
    PalletFastUnstakeUnstakeRequest,
    PalletGrandpaStoredPendingChange,
    PalletGrandpaStoredState,
    PalletIdentityAuthorityProperties,
    PalletIdentityProvider,
    PalletIdentityRegistrarInfo,
    PalletIdentityRegistration,
    PalletIdentityUsernameInformation,
    PalletImOnlineSr25519AppSr25519Public,
    PalletMigrationsMigrationCursor,
    PalletMultisigMultisig,
    PalletNominationPoolsBondedPoolInner,
    PalletNominationPoolsClaimPermission,
    PalletNominationPoolsPoolMember,
    PalletNominationPoolsRewardPool,
    PalletNominationPoolsSubPools,
    PalletProxyAnnouncement,
    PalletProxyProxyDefinition,
    PalletStakingActiveEraInfo,
    PalletStakingEraRewardPoints,
    PalletStakingForcing,
    PalletStakingNominations,
    PalletStakingRewardDestination,
    PalletStakingSlashingSlashingSpans,
    PalletStakingSlashingSpanRecord,
    PalletStakingStakingLedger,
    PalletStakingUnappliedSlash,
    PalletStakingValidatorPrefs,
    PalletTransactionPaymentReleases,
    SpConsensusBabeAppPublic,
    SpConsensusBabeBabeEpochConfiguration,
    SpConsensusBabeDigestsNextConfigDescriptor,
    SpConsensusBabeDigestsPreDigest,
    SpConsensusGrandpaAppPublic,
    SpCoreCryptoKeyTypeId,
    SpRuntimeDigest,
    SpStakingExposure,
    SpStakingExposurePage,
    SpStakingOffenceOffenceDetails,
    SpStakingPagedExposureMetadata,
    SpWeightsWeightV2Weight,
    SupportedChainsPrimitivesCoreFeeConfig,
    SupportedChainsPrimitivesSupportedChain,
    SupportedChainsPrimitivesWriteAbilityConfig,
} from '@polkadot/types/lookup';
import type { Observable } from '@polkadot/types/types';

export type __AugmentedQuery<ApiType extends ApiTypes> = AugmentedQuery<ApiType, () => unknown>;
export type __QueryableStorageEntry<ApiType extends ApiTypes> = QueryableStorageEntry<ApiType>;

declare module '@polkadot/api-base/types/storage' {
    interface AugmentedQueries<ApiType extends ApiTypes> {
        attestation: {
            activeAttestors: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Vec<AccountId32>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * The genesis block number for the attestation chain.
             * This is used to determine the starting point for the attestation chain.
             **/
            attestationChainGenesisBlockNumber: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<u64>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            attestationCheckpointInterval: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Progress markers for removing [`Attestations`] entries left over after a chain removal
             * or a `revert_to` reversion. Drained by `on_init_clear_attestations`, mirroring
             * [`CheckpointClearingCursors`].
             **/
            attestationClearingCursors: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<Bytes>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * A queue containing the digests of attestations to be removed from storage. When the queue fills beyond
             * AttestationRetentionDuration, we remove attestations from the queue and from the Attestations storage
             * map.
             **/
            attestationRemovalQueues: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Vec<H256>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * The duration in number of attestations for which we keep attestations that have already been
             * condensed in a checkpoint. Keeping these for a time ensures that proofs generated using the
             * attestations in question remain verifyable long enough to be submitted on-chain.
             **/
            attestationRetentionDuration: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            attestations: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: H256 | string | Uint8Array,
                ) => Observable<Option<AttestorPrimitivesSignedAttestation>>,
                [u64, H256]
            > &
                QueryableStorageEntry<ApiType, [u64, H256]>;
            /**
             * Number of successful attestation commits per chain in the block recorded alongside it.
             * Bounded by [`Config::MaxAttestationsPerBlock`].
             **/
            attestationsInBlock: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<ITuple<[u32, u32]>>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Stake bonded for each attestor at registration, settled on unregistration. Attestors
             * registered before this map existed have no entry and fall back to the current
             * [`MinBondRequirement`].
             **/
            attestorCollateral: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<u128>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            /**
             * Write-ability message-vote signing address (EVM / secp256k1) an attestor registered for a
             * chain, proven via [`set_attestor_evm_address`](Pallet::set_attestor_evm_address). This is the
             * address the destination `EOAValidator` set is built from: peers cannot derive it (it is
             * secret-derived, domain-separated from the attestor's substrate/BLS keys), so the attestor
             * self-registers it with a proof of possession. Keyed like [`Attestors`] so the per-chain set
             * is a straight join with [`ActiveAttestors`]. `None`/absent means the attestor has not opted
             * into write-ability. Cleared on [`unregister_attestor`](Pallet::unregister_attestor).
             **/
            attestorEvmAddress: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<H160>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            /**
             * Separate maps preserve the SCALE layout of existing Attestors records. Missing keys
             * are allowed during rollout; registration is optional until an operator enables it.
             **/
            attestorPeerKeys: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<U8aFixed>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            attestors: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<AttestorPrimitivesAttestor>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            /**
             * Number of registered attestors per chain. Maintained incrementally in
             * [`Pallet::try_insert_attestor_and_emit_event`] and
             * [`Pallet::remove_attestor_and_emit_event`] so that
             * [`Pallet::attestor_list_has_space`] is O(1) rather than O(N) over
             * [`Attestors`].
             **/
            attestorsCount: AugmentedQuery<ApiType, (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>, [u64]> &
                QueryableStorageEntry<ApiType, [u64]>;
            authorizedAttestors: AugmentedQuery<
                ApiType,
                (arg1: u64 | AnyNumber | Uint8Array, arg2: AccountId32 | string | Uint8Array) => Observable<Null>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            /**
             * Maps an active BLS public key on a chain to its owning attestor controller account.
             *
             * Used to enforce that no two attestors on the same chain register the same BLS public
             * key. Without this map, distinct [`Attestors`] entries can share a BLS pubkey (each
             * passing the proof-of-possession check independently), which collapses the BLS
             * aggregation quorum: one BLS private key can satisfy threshold-of-N because aggregated
             * keys/signatures are linear in the underlying key.
             *
             * Lifetime: inserted by [`Pallet::start_attesting`], rotated when an idle attestor
             * re-attests with a new key, retained through retirement (the BLS key stays "claimed"
             * while the corresponding [`RetiredAttestorBlsKeys`] entry is still live so attestations
             * referencing the retired controller can still be verified), and finally removed when
             * the retired entry is purged in [`Pallet::withdraw_unbonded`] or when the chain itself
             * is removed.
             **/
            blsKeyOwner: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: U8aFixed | string | Uint8Array,
                ) => Observable<Option<AccountId32>>,
                [u64, U8aFixed]
            > &
                QueryableStorageEntry<ApiType, [u64, U8aFixed]>;
            /**
             * Progress markers for removing checkpoint buckets associated with source chains that are undergoing
             * chain reversion or are no longer supported.
             **/
            bucketClearingCursors: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<Bytes>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            chainAttestationInterval: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<u64>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * The current election policy for each chain.
             * Represents the policy used when electing new attestors after each epoch.
             **/
            chainElectionPolicy: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<PalletAttestationAttestorElectionPolicy>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            checkpointBuckets: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: u64 | AnyNumber | Uint8Array,
                    arg3: u64 | AnyNumber | Uint8Array,
                ) => Observable<Null>,
                [u64, u64, u64]
            > &
                QueryableStorageEntry<ApiType, [u64, u64, u64]>;
            /**
             * Progress markers for removing the checkpoints associated with source chains that are no
             * longer supported. Maps from a chain_key to a cursor representing the point up to which
             * that chain's checkpoints have been removed.
             **/
            checkpointClearingCursors: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<Bytes>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            checkpointingQueues: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Vec<H256>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * The pivot of the next checkpoint bucket to be pruned. This is used during a chain reversion, when
             * we want to remove all `CheckpointBuckets` entries above the height of the checkpoint we reverted to.
             **/
            checkpointPruningStates: AugmentedQuery<
                ApiType,
                (
                    arg: u64 | AnyNumber | Uint8Array,
                ) => Observable<Option<PalletAttestationClearOrRevertCheckpointPruningState>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            checkpoints: AugmentedQuery<
                ApiType,
                (arg1: u64 | AnyNumber | Uint8Array, arg2: u64 | AnyNumber | Uint8Array) => Observable<Option<H256>>,
                [u64, u64]
            > &
                QueryableStorageEntry<ApiType, [u64, u64]>;
            /**
             * Reverse index of [`AttestorEvmAddress`] enforcing that no two attestors on the same chain
             * register the **same** EVM address — mirrors [`BlsKeyOwner`]. Without it, one write-ability
             * signing key could be claimed by multiple controllers and satisfy threshold-of-N on the
             * destination validator (`ecrecover` maps every vote to the one address).
             **/
            evmAddressOwner: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: H160 | string | Uint8Array,
                ) => Observable<Option<AccountId32>>,
                [u64, H160]
            > &
                QueryableStorageEntry<ApiType, [u64, H160]>;
            invulnerables: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<bool>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            /**
             * Controllers an operator kicked, mapped to the first era they may register or attest again:
             * [`Config::BondingDuration`] eras after the kick (2 on the current runtime). A kick of an
             * idle or waiting attestor counts too. An elapsed row is dropped when the controller
             * succeeds in registering or attesting, or when the chain is removed, so one that never
             * returns keeps its row.
             **/
            kickedAttestors: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<u32>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            lastCheckpoint: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<AttestorPrimitivesAttestationCheckpoint>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            lastDigest: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<ITuple<[u64, H256]>>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Map from all (unlocked) "controller" accounts to info regarding staking.
             *
             * Note: All the reads and mutations to this storage *MUST* be done through the methods exposed
             * by [`AttestorLedger`] to ensure data and lock consistency.
             **/
            ledger: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletAttestationLedgerAttestorLedger>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            maxAttestors: AugmentedQuery<ApiType, (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>, [u64]> &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * The maximum catchup bound (in **blocks**) per chain. During catchup,
             * each attestation's continuity proof will span **at most** this many
             * blocks, preventing unbounded proof sizes from stalling the
             * execution chain.
             **/
            maxCatchup: AugmentedQuery<ApiType, (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>, [u64]> &
                QueryableStorageEntry<ApiType, [u64]>;
            maxInvulnerables: AugmentedQuery<ApiType, (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>, [u64]> &
                QueryableStorageEntry<ApiType, [u64]>;
            minBondRequirement: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<u128>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * One controller per networking identity on each source chain.
             **/
            peerKeyOwner: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: U8aFixed | string | Uint8Array,
                ) => Observable<Option<AccountId32>>,
                [u64, U8aFixed]
            > &
                QueryableStorageEntry<ApiType, [u64, U8aFixed]>;
            peerRegistrationRequired: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<bool>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            pendingAttestationInterval: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<u64>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            pendingMaxCatchup: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<u32>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            pendingTargetSampleSize: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<u32>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Where the attestor-side cleanup of a removed chain stands. Drained a bounded batch per
             * block by `on_init_cleanup_removed_chains`; the entry is removed once nothing is left.
             **/
            removedChainCleanup: AugmentedQuery<
                ApiType,
                (
                    arg: u64 | AnyNumber | Uint8Array,
                ) => Observable<Option<PalletAttestationClearOrRevertRemovedChainCleanupPhase>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * BLS public keys kept after [`unregister_attestor`](Pallet::unregister_attestor) so
             * aggregated attestations that still list this controller can be verified until the unbond
             * delay elapses. Purged in [`withdraw_unbonded`](Pallet::withdraw_unbonded) once
             * `purge_at_era` is reached.
             **/
            retiredAttestorBlsKeys: AugmentedQuery<
                ApiType,
                (
                    arg1: u64 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<PalletAttestationRetiredAttestorBlsKeyEntry>>,
                [u64, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u64, AccountId32]>;
            /**
             * Stash accounts with pending [`RetiredAttestorBlsKeys`] entries (for pruning on withdraw).
             **/
            retiredAttestorKeysByStash: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Vec<ITuple<[u64, AccountId32]>>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Reserved for future committee sortition. **Does not affect quorum.**
             *
             * `validate_attestation` derives its threshold from `|ActiveAttestors|` alone (see
             * [`attestor_primitives::calculate_quorum`]). Setting this value changes nothing today; it
             * is kept so RFC-0174 has its parameter when sortition is built.
             *
             * Its default is RFC-0174's ~120 committee floor — the population at which sampling would
             * start being worth building. `MaxAttestationNodes` sits below that, so the ceiling would
             * have to be raised before this value could matter.
             **/
            targetSampleSize: AugmentedQuery<ApiType, (arg: u64 | AnyNumber | Uint8Array) => Observable<u32>, [u64]> &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        authorship: {
            /**
             * Author of current block.
             **/
            author: AugmentedQuery<ApiType, () => Observable<Option<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        babe: {
            /**
             * Current epoch authorities.
             **/
            authorities: AugmentedQuery<ApiType, () => Observable<Vec<ITuple<[SpConsensusBabeAppPublic, u64]>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * This field should always be populated during block processing unless
             * secondary plain slots are enabled (which don't contain a VRF output).
             *
             * It is set in `on_finalize`, before it will contain the value from the last block.
             **/
            authorVrfRandomness: AugmentedQuery<ApiType, () => Observable<Option<U8aFixed>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Current slot number.
             **/
            currentSlot: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The configuration for the current epoch. Should never be `None` as it is initialized in
             * genesis.
             **/
            epochConfig: AugmentedQuery<ApiType, () => Observable<Option<SpConsensusBabeBabeEpochConfiguration>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Current epoch index.
             **/
            epochIndex: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The block numbers when the last and current epoch have started, respectively `N-1` and
             * `N`.
             * NOTE: We track this is in order to annotate the block number when a given pool of
             * entropy was fixed (i.e. it was known to chain observers). Since epochs are defined in
             * slots, which may be skipped, the block numbers may not line up with the slot numbers.
             **/
            epochStart: AugmentedQuery<ApiType, () => Observable<ITuple<[u32, u32]>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The slot at which the first epoch actually started. This is 0
             * until the first block of the chain.
             **/
            genesisSlot: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Temporary value (cleared at block finalization) which is `Some`
             * if per-block initialization has already been called for current block.
             **/
            initialized: AugmentedQuery<
                ApiType,
                () => Observable<Option<Option<SpConsensusBabeDigestsPreDigest>>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * How late the current block is compared to its parent.
             *
             * This entry is populated as part of block execution and is cleaned up
             * on block finalization. Querying this storage entry outside of block
             * execution context should always yield zero.
             **/
            lateness: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Next epoch authorities.
             **/
            nextAuthorities: AugmentedQuery<
                ApiType,
                () => Observable<Vec<ITuple<[SpConsensusBabeAppPublic, u64]>>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The configuration for the next epoch, `None` if the config will not change
             * (you can fallback to `EpochConfig` instead in that case).
             **/
            nextEpochConfig: AugmentedQuery<
                ApiType,
                () => Observable<Option<SpConsensusBabeBabeEpochConfiguration>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Next epoch randomness.
             **/
            nextRandomness: AugmentedQuery<ApiType, () => Observable<U8aFixed>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Pending epoch configuration change that will be applied when the next epoch is enacted.
             **/
            pendingEpochConfigChange: AugmentedQuery<
                ApiType,
                () => Observable<Option<SpConsensusBabeDigestsNextConfigDescriptor>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The epoch randomness for the *current* epoch.
             *
             * # Security
             *
             * This MUST NOT be used for gambling, as it can be influenced by a
             * malicious validator in the short term. It MAY be used in many
             * cryptographic protocols, however, so long as one remembers that this
             * (like everything else on-chain) it is public. For example, it can be
             * used where a number is needed that cannot have been chosen by an
             * adversary, for purposes such as public-coin zero-knowledge proofs.
             **/
            randomness: AugmentedQuery<ApiType, () => Observable<U8aFixed>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Randomness under construction.
             *
             * We make a trade-off between storage accesses and list length.
             * We store the under-construction randomness in segments of up to
             * `UNDER_CONSTRUCTION_SEGMENT_LENGTH`.
             *
             * Once a segment reaches this length, we begin the next one.
             * We reset all segments and return to `0` at the beginning of every
             * epoch.
             **/
            segmentIndex: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * A list of the last 100 skipped epochs and the corresponding session index
             * when the epoch was skipped.
             *
             * This is only used for validating equivocation proofs. An equivocation proof
             * must contains a key-ownership proof for a given session, therefore we need a
             * way to tie together sessions and epoch indices, i.e. we need to validate that
             * a validator was the owner of a given key on a given session, and what the
             * active epoch index was during that session.
             **/
            skippedEpochs: AugmentedQuery<ApiType, () => Observable<Vec<ITuple<[u64, u32]>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * TWOX-NOTE: `SegmentIndex` is an increasing integer, so this is okay.
             **/
            underConstruction: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Vec<U8aFixed>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        balances: {
            /**
             * The Balances pallet example of storing the balance of an account.
             *
             * # Example
             *
             * ```nocompile
             * impl pallet_balances::Config for Runtime {
             * type AccountStore = StorageMapShim<Self::Account<Runtime>, frame_system::Provider<Runtime>, AccountId, Self::AccountData<Balance>>
             * }
             * ```
             *
             * You can also store the balance of an account in the `System` pallet.
             *
             * # Example
             *
             * ```nocompile
             * impl pallet_balances::Config for Runtime {
             * type AccountStore = System
             * }
             * ```
             *
             * But this comes with tradeoffs, storing account balances in the system pallet stores
             * `frame_system` data alongside the account data contrary to storing account balances in the
             * `Balances` pallet, which uses a `StorageMap` to store balances data only.
             * NOTE: This is only used in the case that this pallet is used to store balances.
             **/
            account: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<PalletBalancesAccountData>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Freeze locks on account balances.
             **/
            freezes: AugmentedQuery<
                ApiType,
                (
                    arg: AccountId32 | string | Uint8Array,
                ) => Observable<Vec<FrameSupportTokensMiscIdAmountRuntimeFreezeReason>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Holds on account balances.
             **/
            holds: AugmentedQuery<
                ApiType,
                (
                    arg: AccountId32 | string | Uint8Array,
                ) => Observable<Vec<FrameSupportTokensMiscIdAmountRuntimeHoldReason>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The total units of outstanding deactivated balance in the system.
             **/
            inactiveIssuance: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Any liquidity locks on some account balances.
             * NOTE: Should only be accessed when setting, changing and freeing a lock.
             *
             * Use of locks is deprecated in favour of freezes. See `https://github.com/paritytech/substrate/pull/12951/`
             **/
            locks: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Vec<PalletBalancesBalanceLock>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Named reserves on some account balances.
             *
             * Use of reserves is deprecated in favour of holds. See `https://github.com/paritytech/substrate/pull/12951/`
             **/
            reserves: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Vec<PalletBalancesReserveData>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The total units issued in the system.
             **/
            totalIssuance: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        baseFee: {
            baseFeePerGas: AugmentedQuery<ApiType, () => Observable<U256>, []> & QueryableStorageEntry<ApiType, []>;
            elasticity: AugmentedQuery<ApiType, () => Observable<Permill>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        dynamicFee: {
            minGasPrice: AugmentedQuery<ApiType, () => Observable<U256>, []> & QueryableStorageEntry<ApiType, []>;
            targetMinGasPrice: AugmentedQuery<ApiType, () => Observable<Option<U256>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        ethereum: {
            blockHash: AugmentedQuery<ApiType, (arg: U256 | AnyNumber | Uint8Array) => Observable<H256>, [U256]> &
                QueryableStorageEntry<ApiType, [U256]>;
            /**
             * Counter for the related counted storage map
             **/
            counterForPending: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The current Ethereum block.
             **/
            currentBlock: AugmentedQuery<ApiType, () => Observable<Option<EthereumBlock>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current Ethereum receipts.
             **/
            currentReceipts: AugmentedQuery<ApiType, () => Observable<Option<Vec<EthereumReceiptReceiptV4>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current transaction statuses.
             **/
            currentTransactionStatuses: AugmentedQuery<
                ApiType,
                () => Observable<Option<Vec<FpRpcTransactionStatus>>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Mapping from transaction index to transaction in the current building block.
             **/
            pending: AugmentedQuery<
                ApiType,
                (
                    arg: u32 | AnyNumber | Uint8Array,
                ) => Observable<
                    Option<ITuple<[EthereumTransactionTransactionV3, FpRpcTransactionStatus, EthereumReceiptReceiptV4]>>
                >,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        evm: {
            accountCodes: AugmentedQuery<ApiType, (arg: H160 | string | Uint8Array) => Observable<Bytes>, [H160]> &
                QueryableStorageEntry<ApiType, [H160]>;
            accountCodesMetadata: AugmentedQuery<
                ApiType,
                (arg: H160 | string | Uint8Array) => Observable<Option<PalletEvmCodeMetadata>>,
                [H160]
            > &
                QueryableStorageEntry<ApiType, [H160]>;
            accountStorages: AugmentedQuery<
                ApiType,
                (arg1: H160 | string | Uint8Array, arg2: H256 | string | Uint8Array) => Observable<H256>,
                [H160, H256]
            > &
                QueryableStorageEntry<ApiType, [H160, H256]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        evmChainId: {
            /**
             * The EVM chain ID.
             **/
            chainId: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        fastUnstake: {
            /**
             * Counter for the related counted storage map
             **/
            counterForQueue: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Number of eras to check per block.
             *
             * If set to 0, this pallet does absolutely nothing. Cannot be set to more than
             * [`Config::MaxErasToCheckPerBlock`].
             *
             * Based on the amount of weight available at [`Pallet::on_idle`], up to this many eras are
             * checked. The checking is represented by updating [`UnstakeRequest::checked`], which is
             * stored in [`Head`].
             **/
            erasToCheckPerBlock: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current "head of the queue" being unstaked.
             *
             * The head in itself can be a batch of up to [`Config::BatchSize`] stakers.
             **/
            head: AugmentedQuery<ApiType, () => Observable<Option<PalletFastUnstakeUnstakeRequest>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The map of all accounts wishing to be unstaked.
             *
             * Keeps track of `AccountId` wishing to unstake and it's corresponding deposit.
             **/
            queue: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<u128>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        grandpa: {
            /**
             * The current list of authorities.
             **/
            authorities: AugmentedQuery<
                ApiType,
                () => Observable<Vec<ITuple<[SpConsensusGrandpaAppPublic, u64]>>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The number of changes (both in terms of keys and underlying economic responsibilities)
             * in the "set" of Grandpa validators from genesis.
             **/
            currentSetId: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * next block number where we can force a change.
             **/
            nextForced: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Pending change: (signaled at, scheduled change).
             **/
            pendingChange: AugmentedQuery<ApiType, () => Observable<Option<PalletGrandpaStoredPendingChange>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * A mapping from grandpa set ID to the index of the *most recent* session for which its
             * members were responsible.
             *
             * This is only used for validating equivocation proofs. An equivocation proof must
             * contains a key-ownership proof for a given session, therefore we need a way to tie
             * together sessions and GRANDPA set ids, i.e. we need to validate that a validator
             * was the owner of a given key on a given session, and what the active set ID was
             * during that session.
             *
             * TWOX-NOTE: `SetId` is not under user control.
             **/
            setIdSession: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<u32>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * `true` if we are currently stalled.
             **/
            stalled: AugmentedQuery<ApiType, () => Observable<Option<ITuple<[u32, u32]>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * State of the current authority set.
             **/
            state: AugmentedQuery<ApiType, () => Observable<PalletGrandpaStoredState>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        historical: {
            /**
             * Mapping from historical session indices to session-data root hash and validator count.
             **/
            historicalSessions: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Option<ITuple<[H256, u32]>>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * The range of historical sessions we store. [first, last)
             **/
            storedRange: AugmentedQuery<ApiType, () => Observable<Option<ITuple<[u32, u32]>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        identity: {
            /**
             * A map of the accounts who are authorized to grant usernames.
             **/
            authorityOf: AugmentedQuery<
                ApiType,
                (arg: Bytes | string | Uint8Array) => Observable<Option<PalletIdentityAuthorityProperties>>,
                [Bytes]
            > &
                QueryableStorageEntry<ApiType, [Bytes]>;
            /**
             * Information that is pertinent to identify the entity behind an account. First item is the
             * registration, second is the account's primary username.
             *
             * TWOX-NOTE: OK ― `AccountId` is a secure hash.
             **/
            identityOf: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletIdentityRegistration>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Usernames that an authority has granted, but that the account controller has not confirmed
             * that they want it. Used primarily in cases where the `AccountId` cannot provide a signature
             * because they are a pure proxy, multisig, etc. In order to confirm it, they should call
             * [accept_username](`Call::accept_username`).
             *
             * First tuple item is the account and second is the acceptance deadline.
             **/
            pendingUsernames: AugmentedQuery<
                ApiType,
                (
                    arg: Bytes | string | Uint8Array,
                ) => Observable<Option<ITuple<[AccountId32, u32, PalletIdentityProvider]>>>,
                [Bytes]
            > &
                QueryableStorageEntry<ApiType, [Bytes]>;
            /**
             * The set of registrars. Not expected to get very big as can only be added through a
             * special origin (likely a council motion).
             *
             * The index into this can be cast to `RegistrarIndex` to get a valid value.
             **/
            registrars: AugmentedQuery<ApiType, () => Observable<Vec<Option<PalletIdentityRegistrarInfo>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Alternative "sub" identities of this account.
             *
             * The first item is the deposit, the second is a vector of the accounts.
             *
             * TWOX-NOTE: OK ― `AccountId` is a secure hash.
             **/
            subsOf: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<ITuple<[u128, Vec<AccountId32>]>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The super-identity of an alternative "sub" identity together with its name, within that
             * context. If the account is not some other account's sub-identity, then just `None`.
             **/
            superOf: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<ITuple<[AccountId32, Data]>>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Usernames for which the authority that granted them has started the removal process by
             * unbinding them. Each unbinding username maps to its grace period expiry, which is the first
             * block in which the username could be deleted through a
             * [remove_username](`Call::remove_username`) call.
             **/
            unbindingUsernames: AugmentedQuery<
                ApiType,
                (arg: Bytes | string | Uint8Array) => Observable<Option<u32>>,
                [Bytes]
            > &
                QueryableStorageEntry<ApiType, [Bytes]>;
            /**
             * Reverse lookup from `username` to the `AccountId` that has registered it and the provider of
             * the username. The `owner` value should be a key in the `UsernameOf` map, but it may not if
             * the user has cleared their username or it has been removed.
             *
             * Multiple usernames may map to the same `AccountId`, but `UsernameOf` will only map to one
             * primary username.
             **/
            usernameInfoOf: AugmentedQuery<
                ApiType,
                (arg: Bytes | string | Uint8Array) => Observable<Option<PalletIdentityUsernameInformation>>,
                [Bytes]
            > &
                QueryableStorageEntry<ApiType, [Bytes]>;
            /**
             * Identifies the primary username of an account.
             **/
            usernameOf: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<Bytes>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        imOnline: {
            /**
             * For each session index, we keep a mapping of `ValidatorId<T>` to the
             * number of blocks authored by the given authority.
             **/
            authoredBlocks: AugmentedQuery<
                ApiType,
                (arg1: u32 | AnyNumber | Uint8Array, arg2: AccountId32 | string | Uint8Array) => Observable<u32>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * The block number after which it's ok to send heartbeats in the current
             * session.
             *
             * At the beginning of each session we set this to a value that should fall
             * roughly in the middle of the session duration. The idea is to first wait for
             * the validators to produce a block in the current session, so that the
             * heartbeat later on will not be necessary.
             *
             * This value will only be used as a fallback if we fail to get a proper session
             * progress estimate from `NextSessionRotation`, as those estimates should be
             * more accurate then the value we calculate for `HeartbeatAfter`.
             **/
            heartbeatAfter: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The current set of keys that may issue a heartbeat.
             **/
            keys: AugmentedQuery<ApiType, () => Observable<Vec<PalletImOnlineSr25519AppSr25519Public>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * For each session index, we keep a mapping of `SessionIndex` and `AuthIndex`.
             **/
            receivedHeartbeats: AugmentedQuery<
                ApiType,
                (arg1: u32 | AnyNumber | Uint8Array, arg2: u32 | AnyNumber | Uint8Array) => Observable<Option<bool>>,
                [u32, u32]
            > &
                QueryableStorageEntry<ApiType, [u32, u32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        maintenanceOperators: {
            /**
             * The current membership, stored as an ordered Vec.
             **/
            members: AugmentedQuery<ApiType, () => Observable<Vec<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current prime member, if one exists.
             **/
            prime: AugmentedQuery<ApiType, () => Observable<Option<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        multiBlockMigrations: {
            /**
             * The currently active migration to run and its cursor.
             *
             * `None` indicates that no migration is running.
             **/
            cursor: AugmentedQuery<ApiType, () => Observable<Option<PalletMigrationsMigrationCursor>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Set of all successfully executed migrations.
             *
             * This is used as blacklist, to not re-execute migrations that have not been removed from the
             * codebase yet. Governance can regularly clear this out via `clear_historic`.
             **/
            historic: AugmentedQuery<ApiType, (arg: Bytes | string | Uint8Array) => Observable<Option<Null>>, [Bytes]> &
                QueryableStorageEntry<ApiType, [Bytes]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        multisig: {
            /**
             * The set of open multisig operations.
             **/
            multisigs: AugmentedQuery<
                ApiType,
                (
                    arg1: AccountId32 | string | Uint8Array,
                    arg2: U8aFixed | string | Uint8Array,
                ) => Observable<Option<PalletMultisigMultisig>>,
                [AccountId32, U8aFixed]
            > &
                QueryableStorageEntry<ApiType, [AccountId32, U8aFixed]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        nominationPools: {
            /**
             * Storage for bonded pools.
             **/
            bondedPools: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Option<PalletNominationPoolsBondedPoolInner>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Map from a pool member account to their opted claim permission.
             **/
            claimPermissions: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<PalletNominationPoolsClaimPermission>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Counter for the related counted storage map
             **/
            counterForBondedPools: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForMetadata: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForPoolMembers: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForReversePoolIdLookup: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForRewardPools: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForSubPoolsStorage: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The maximum commission that can be charged by a pool. Used on commission payouts to bound
             * pool commissions that are > `GlobalMaxCommission`, necessary if a future
             * `GlobalMaxCommission` is lower than some current pool commissions.
             **/
            globalMaxCommission: AugmentedQuery<ApiType, () => Observable<Option<Perbill>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Ever increasing number of all pools created so far.
             **/
            lastPoolId: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Maximum number of members that can exist in the system. If `None`, then the count
             * members are not bound on a system wide basis.
             **/
            maxPoolMembers: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Maximum number of members that may belong to pool. If `None`, then the count of
             * members is not bound on a per pool basis.
             **/
            maxPoolMembersPerPool: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Maximum number of nomination pools that can exist. If `None`, then an unbounded number of
             * pools can exist.
             **/
            maxPools: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Metadata for the pool.
             **/
            metadata: AugmentedQuery<ApiType, (arg: u32 | AnyNumber | Uint8Array) => Observable<Bytes>, [u32]> &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Minimum bond required to create a pool.
             *
             * This is the amount that the depositor must put as their initial stake in the pool, as an
             * indication of "skin in the game".
             *
             * This is the value that will always exist in the staking ledger of the pool bonded account
             * while all other accounts leave.
             **/
            minCreateBond: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Minimum amount to bond to join a pool.
             **/
            minJoinBond: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Active members.
             *
             * TWOX-NOTE: SAFE since `AccountId` is a secure hash.
             **/
            poolMembers: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletNominationPoolsPoolMember>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * A reverse lookup from the pool's account id to its id.
             *
             * This is only used for slashing and on automatic withdraw update. In all other instances, the
             * pool id is used, and the accounts are deterministically derived from it.
             **/
            reversePoolIdLookup: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<u32>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Reward pools. This is where there rewards for each pool accumulate. When a members payout is
             * claimed, the balance comes out of the reward pool. Keyed by the bonded pools account.
             **/
            rewardPools: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Option<PalletNominationPoolsRewardPool>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Groups of unbonding pools. Each group of unbonding pools belongs to a
             * bonded pool, hence the name sub-pools. Keyed by the bonded pools account.
             **/
            subPoolsStorage: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Option<PalletNominationPoolsSubPools>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * The sum of funds across all pools.
             *
             * This might be lower but never higher than the sum of `total_balance` of all [`PoolMembers`]
             * because calling `pool_withdraw_unbonded` might decrease the total stake of the pool's
             * `bonded_account` without adjusting the pallet-internal `UnbondingPool`'s.
             **/
            totalValueLocked: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        offences: {
            /**
             * A vector of reports of the same kind that happened at the same time slot.
             **/
            concurrentReportsIndex: AugmentedQuery<
                ApiType,
                (arg1: U8aFixed | string | Uint8Array, arg2: Bytes | string | Uint8Array) => Observable<Vec<H256>>,
                [U8aFixed, Bytes]
            > &
                QueryableStorageEntry<ApiType, [U8aFixed, Bytes]>;
            /**
             * The primary structure that holds all offence records keyed by report identifiers.
             **/
            reports: AugmentedQuery<
                ApiType,
                (arg: H256 | string | Uint8Array) => Observable<Option<SpStakingOffenceOffenceDetails>>,
                [H256]
            > &
                QueryableStorageEntry<ApiType, [H256]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        operators: {
            /**
             * The current membership, stored as an ordered Vec.
             **/
            members: AugmentedQuery<ApiType, () => Observable<Vec<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current prime member, if one exists.
             **/
            prime: AugmentedQuery<ApiType, () => Observable<Option<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        proxy: {
            /**
             * The announcements made by the proxy (key).
             **/
            announcements: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<ITuple<[Vec<PalletProxyAnnouncement>, u128]>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The set of account proxies. Maps the account which has delegated to the accounts
             * which are being delegated to, together with the amount held on deposit.
             **/
            proxies: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<ITuple<[Vec<PalletProxyProxyDefinition>, u128]>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        randomness: {
            lastSeenEpochIndex: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Randomness keyed by epoch index, bounded to the latest
             * [`Config::MaxRandomnessEntries`] epochs. Backed by a [`BoundedBTreeMap`] so
             * entries stay ordered by epoch index, which makes evicting the oldest entry
             * (the lowest key) cheap.
             **/
            randomnessByEpochIndex: AugmentedQuery<ApiType, () => Observable<BTreeMap<u64, U8aFixed>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        safeMode: {
            /**
             * Holds the reserve that was taken from an account at a specific block number.
             *
             * This helps governance to have an overview of outstanding deposits that should be returned or
             * slashed.
             **/
            deposits: AugmentedQuery<
                ApiType,
                (
                    arg1: AccountId32 | string | Uint8Array,
                    arg2: u32 | AnyNumber | Uint8Array,
                ) => Observable<Option<u128>>,
                [AccountId32, u32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32, u32]>;
            /**
             * Contains the last block number that the safe-mode will remain entered in.
             *
             * Set to `None` when safe-mode is exited.
             *
             * Safe-mode is automatically exited when the current block number exceeds this value.
             **/
            enteredUntil: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        session: {
            /**
             * Current index of the session.
             **/
            currentIndex: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Indices of disabled validators.
             *
             * The vec is always kept sorted so that we can find whether a given validator is
             * disabled using binary search. It gets cleared when `on_session_ending` returns
             * a new set of identities.
             **/
            disabledValidators: AugmentedQuery<ApiType, () => Observable<Vec<ITuple<[u32, Perbill]>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Accounts whose keys were set via `SessionInterface` (external path) without
             * incrementing the consumer reference or placing a key deposit. `do_purge_keys`
             * only decrements consumers for accounts that were registered through the local
             * session pallet.
             **/
            externallySetKeys: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<Null>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The owner of a key. The key is the `KeyTypeId` + the encoded key.
             **/
            keyOwner: AugmentedQuery<
                ApiType,
                (
                    arg:
                        | ITuple<[SpCoreCryptoKeyTypeId, Bytes]>
                        | [SpCoreCryptoKeyTypeId | string | Uint8Array, Bytes | string | Uint8Array],
                ) => Observable<Option<AccountId32>>,
                [ITuple<[SpCoreCryptoKeyTypeId, Bytes]>]
            > &
                QueryableStorageEntry<ApiType, [ITuple<[SpCoreCryptoKeyTypeId, Bytes]>]>;
            /**
             * The next session keys for a validator.
             **/
            nextKeys: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<Creditcoin3RuntimeOpaqueSessionKeys>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * True if the underlying economic identities or weighting behind the validators
             * has changed in the queued validator set.
             **/
            queuedChanged: AugmentedQuery<ApiType, () => Observable<bool>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The queued keys for the next session. When the next session begins, these keys
             * will be used to determine the validator's session keys.
             **/
            queuedKeys: AugmentedQuery<
                ApiType,
                () => Observable<Vec<ITuple<[AccountId32, Creditcoin3RuntimeOpaqueSessionKeys]>>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current set of validators.
             **/
            validators: AugmentedQuery<ApiType, () => Observable<Vec<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        staking: {
            /**
             * The active era information, it holds index and start.
             *
             * The active era is the era being currently rewarded. Validator set of this era must be
             * equal to [`SessionInterface::validators`].
             **/
            activeEra: AugmentedQuery<ApiType, () => Observable<Option<PalletStakingActiveEraInfo>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Map from all locked "stash" accounts to the controller account.
             *
             * TWOX-NOTE: SAFE since `AccountId` is a secure hash.
             **/
            bonded: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<AccountId32>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * A mapping from still-bonded eras to the first session index of that era.
             *
             * Must contains information for eras for the range:
             * `[active_era - bounding_duration; active_era]`
             **/
            bondedEras: AugmentedQuery<ApiType, () => Observable<Vec<ITuple<[u32, u32]>>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The amount of currency given to reporters of a slash event which was
             * canceled by extraordinary circumstances (e.g. governance).
             **/
            canceledSlashPayout: AugmentedQuery<ApiType, () => Observable<u128>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The threshold for when users can start calling `chill_other` for other validators /
             * nominators. The threshold is compared to the actual number of validators / nominators
             * (`CountFor*`) in the system compared to the configured max (`Max*Count`).
             **/
            chillThreshold: AugmentedQuery<ApiType, () => Observable<Option<Percent>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * History of claimed paged rewards by era and validator.
             *
             * This is keyed by era and validator stash which maps to the set of page indexes which have
             * been claimed.
             *
             * It is removed after [`Config::HistoryDepth`] eras.
             **/
            claimedRewards: AugmentedQuery<
                ApiType,
                (arg1: u32 | AnyNumber | Uint8Array, arg2: AccountId32 | string | Uint8Array) => Observable<Vec<u32>>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * Counter for the related counted storage map
             **/
            counterForNominators: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForValidators: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForVirtualStakers: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current era index.
             *
             * This is the latest planned era, depending on how the Session pallet queues the validator
             * set, it might be active or not.
             **/
            currentEra: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The last planned session scheduled by the session pallet.
             *
             * This is basically in sync with the call to [`pallet_session::SessionManager::new_session`].
             **/
            currentPlannedSession: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Rewards for the last [`Config::HistoryDepth`] eras.
             * If reward hasn't been set or has been removed then 0 reward is returned.
             **/
            erasRewardPoints: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<PalletStakingEraRewardPoints>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Exposure of validator at era.
             *
             * This is keyed first by the era index to allow bulk deletion and then the stash account.
             *
             * Is it removed after [`Config::HistoryDepth`] eras.
             * If stakers hasn't been set or has been removed then empty exposure is returned.
             *
             * Note: Deprecated since v14. Use `EraInfo` instead to work with exposures.
             **/
            erasStakers: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<SpStakingExposure>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * Clipped Exposure of validator at era.
             *
             * Note: This is deprecated, should be used as read-only and will be removed in the future.
             * New `Exposure`s are stored in a paged manner in `ErasStakersPaged` instead.
             *
             * This is similar to [`ErasStakers`] but number of nominators exposed is reduced to the
             * `T::MaxExposurePageSize` biggest stakers.
             * (Note: the field `total` and `own` of the exposure remains unchanged).
             * This is used to limit the i/o cost for the nominator payout.
             *
             * This is keyed fist by the era index to allow bulk deletion and then the stash account.
             *
             * It is removed after [`Config::HistoryDepth`] eras.
             * If stakers hasn't been set or has been removed then empty exposure is returned.
             *
             * Note: Deprecated since v14. Use `EraInfo` instead to work with exposures.
             **/
            erasStakersClipped: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<SpStakingExposure>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * Summary of validator exposure at a given era.
             *
             * This contains the total stake in support of the validator and their own stake. In addition,
             * it can also be used to get the number of nominators backing this validator and the number of
             * exposure pages they are divided into. The page count is useful to determine the number of
             * pages of rewards that needs to be claimed.
             *
             * This is keyed first by the era index to allow bulk deletion and then the stash account.
             * Should only be accessed through `EraInfo`.
             *
             * Is it removed after [`Config::HistoryDepth`] eras.
             * If stakers hasn't been set or has been removed then empty overview is returned.
             **/
            erasStakersOverview: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<SpStakingPagedExposureMetadata>>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * Paginated exposure of a validator at given era.
             *
             * This is keyed first by the era index to allow bulk deletion, then stash account and finally
             * the page. Should only be accessed through `EraInfo`.
             *
             * This is cleared after [`Config::HistoryDepth`] eras.
             **/
            erasStakersPaged: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                    arg3: u32 | AnyNumber | Uint8Array,
                ) => Observable<Option<SpStakingExposurePage>>,
                [u32, AccountId32, u32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32, u32]>;
            /**
             * The session index at which the era start for the last [`Config::HistoryDepth`] eras.
             *
             * Note: This tracks the starting session (i.e. session index when era start being active)
             * for the eras in `[CurrentEra - HISTORY_DEPTH, CurrentEra]`.
             **/
            erasStartSessionIndex: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Option<u32>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * The total amount staked for the last [`Config::HistoryDepth`] eras.
             * If total hasn't been set or has been removed then 0 stake is returned.
             **/
            erasTotalStake: AugmentedQuery<ApiType, (arg: u32 | AnyNumber | Uint8Array) => Observable<u128>, [u32]> &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Similar to `ErasStakers`, this holds the preferences of validators.
             *
             * This is keyed first by the era index to allow bulk deletion and then the stash account.
             *
             * Is it removed after [`Config::HistoryDepth`] eras.
             **/
            erasValidatorPrefs: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<PalletStakingValidatorPrefs>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * The total validator era payout for the last [`Config::HistoryDepth`] eras.
             *
             * Eras that haven't finished yet or has been removed doesn't have reward.
             **/
            erasValidatorReward: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Option<u128>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * Mode of era forcing.
             **/
            forceEra: AugmentedQuery<ApiType, () => Observable<PalletStakingForcing>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Any validators that may never be slashed or forcibly kicked. It's a Vec since they're
             * easy to initialize and the performance hit is minimal (we expect no more than four
             * invulnerables) and restricted to testnets.
             **/
            invulnerables: AugmentedQuery<ApiType, () => Observable<Vec<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Map from all (unlocked) "controller" accounts to the info regarding the staking.
             *
             * Note: All the reads and mutations to this storage *MUST* be done through the methods exposed
             * by [`StakingLedger`] to ensure data and lock consistency.
             **/
            ledger: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletStakingStakingLedger>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The maximum nominator count before we stop allowing new validators to join.
             *
             * When this value is not set, no limits are enforced.
             **/
            maxNominatorsCount: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Maximum staked rewards, i.e. the percentage of the era inflation that
             * is used for stake rewards.
             * See [Era payout](./index.html#era-payout).
             **/
            maxStakedRewards: AugmentedQuery<ApiType, () => Observable<Option<Percent>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The maximum validator count before we stop allowing new validators to join.
             *
             * When this value is not set, no limits are enforced.
             **/
            maxValidatorsCount: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The minimum amount of commission that validators can set.
             *
             * If set to `0`, no limit exists.
             **/
            minCommission: AugmentedQuery<ApiType, () => Observable<Perbill>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The minimum active nominator stake of the last successful election.
             **/
            minimumActiveStake: AugmentedQuery<ApiType, () => Observable<u128>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Minimum number of staking participants before emergency conditions are imposed.
             **/
            minimumValidatorCount: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The minimum active bond to become and maintain the role of a nominator.
             **/
            minNominatorBond: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The minimum active bond to become and maintain the role of a validator.
             **/
            minValidatorBond: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The map from nominator stash key to their nomination preferences, namely the validators that
             * they wish to support.
             *
             * Note that the keys of this storage map might become non-decodable in case the
             * account's [`NominationsQuota::MaxNominations`] configuration is decreased.
             * In this rare case, these nominators
             * are still existent in storage, their key is correct and retrievable (i.e. `contains_key`
             * indicates that they exist), but their value cannot be decoded. Therefore, the non-decodable
             * nominators will effectively not-exist, until they re-submit their preferences such that it
             * is within the bounds of the newly set `Config::MaxNominations`.
             *
             * This implies that `::iter_keys().count()` and `::iter().count()` might return different
             * values for this map. Moreover, the main `::count()` is aligned with the former, namely the
             * number of keys that exist.
             *
             * Lastly, if any of the nominators become non-decodable, they can be chilled immediately via
             * [`Call::chill_other`] dispatchable by anyone.
             *
             * TWOX-NOTE: SAFE since `AccountId` is a secure hash.
             **/
            nominators: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletStakingNominations>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * All slashing events on nominators, mapped by era to the highest slash value of the era.
             **/
            nominatorSlashInEra: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<u128>>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * Where the reward payment should be made. Keyed by stash.
             *
             * TWOX-NOTE: SAFE since `AccountId` is a secure hash.
             **/
            payee: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletStakingRewardDestination>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Slashing spans for stash accounts.
             **/
            slashingSpans: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletStakingSlashingSlashingSpans>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * The percentage of the slash that is distributed to reporters.
             *
             * The rest of the slashed value is handled by the `Slash`.
             **/
            slashRewardFraction: AugmentedQuery<ApiType, () => Observable<Perbill>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Records information about the maximum slash of a stash within a slashing span,
             * as well as how much reward has been paid out.
             **/
            spanSlash: AugmentedQuery<
                ApiType,
                (
                    arg: ITuple<[AccountId32, u32]> | [AccountId32 | string | Uint8Array, u32 | AnyNumber | Uint8Array],
                ) => Observable<PalletStakingSlashingSpanRecord>,
                [ITuple<[AccountId32, u32]>]
            > &
                QueryableStorageEntry<ApiType, [ITuple<[AccountId32, u32]>]>;
            /**
             * All unapplied slashes that are queued for later.
             **/
            unappliedSlashes: AugmentedQuery<
                ApiType,
                (arg: u32 | AnyNumber | Uint8Array) => Observable<Vec<PalletStakingUnappliedSlash>>,
                [u32]
            > &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * The ideal number of active validators.
             **/
            validatorCount: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The map from (wannabe) validator stash key to the preferences of that validator.
             *
             * TWOX-NOTE: SAFE since `AccountId` is a secure hash.
             **/
            validators: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<PalletStakingValidatorPrefs>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * All slashing events on validators, mapped by era to the highest slash proportion
             * and slash value of the era.
             **/
            validatorSlashInEra: AugmentedQuery<
                ApiType,
                (
                    arg1: u32 | AnyNumber | Uint8Array,
                    arg2: AccountId32 | string | Uint8Array,
                ) => Observable<Option<ITuple<[Perbill, u128]>>>,
                [u32, AccountId32]
            > &
                QueryableStorageEntry<ApiType, [u32, AccountId32]>;
            /**
             * Stakers whose funds are managed by other pallets.
             *
             * This pallet does not apply any locks on them, therefore they are only virtually bonded. They
             * are expected to be keyless accounts and hence should not be allowed to mutate their ledger
             * directly via this pallet. Instead, these accounts are managed by other pallets and accessed
             * via low level apis. We keep track of them to do minimal integrity checks.
             **/
            virtualStakers: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<Null>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        sudo: {
            /**
             * The `AccountId` of the sudo key.
             **/
            key: AugmentedQuery<ApiType, () => Observable<Option<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        supportedChains: {
            chainIdAndNameToUniqKey: AugmentedQuery<
                ApiType,
                (arg1: u64 | AnyNumber | Uint8Array, arg2: Bytes | string | Uint8Array) => Observable<Option<u64>>,
                [u64, Bytes]
            > &
                QueryableStorageEntry<ApiType, [u64, Bytes]>;
            chainKeyValue: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Per-chain USC write-ability core (protocol) fee, charged by the Outbox on every
             * `publishMessage`. Read live by the EVM through the chain-info precompile
             * (`get_core_fee(uint32)`), so a governance change takes effect on the next publish with no
             * contract redeploys. No entry (or a zero amount) means no fee is charged.
             **/
            coreFees: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<SupportedChainsPrimitivesCoreFeeConfig>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Per-chain Outbox discovery-registry address (`OutboxDeployer`/`OutboxDiscovery` in
             * asc-contracts) — a queryable, access-controlled mapping of `chainKey` to the current
             * Outbox, unlike `OutboxFactories` above, which only identifies the permissionless factory
             * whose deployment logs an attacker can spoof. Read live by the EVM through the chain-info
             * precompile (`get_outbox_discovery_address(uint64)`) so attestor/relayer resolvers can bind
             * the Outbox from this registry instead of trusting the newest `OutboxCreated` log.
             **/
            outboxDiscoveries: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<H160>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            outboxFactories: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<H160>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            supportedChains: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<SupportedChainsPrimitivesSupportedChain>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Number of entries in [`SupportedChains`], kept in lock-step with it so the
             * [`Config::MaxSupportedChains`] check in `register_chain` is O(1).
             **/
            supportedChainsCount: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The chain each `write_ability_chain_key` is bound to. Attestor EVM keys are shared across
             * chains, so two chains on one key would accept each other's message-attestation quorums.
             * A binding is permanent: it outlives a re-key or `remove_chain`, so a key a chain once used
             * is never handed to another chain, whatever the old quorums signed under it could do there.
             **/
            writeAbilityChainKeyOwners: AugmentedQuery<
                ApiType,
                (arg: U8aFixed | string | Uint8Array) => Observable<Option<u64>>,
                [U8aFixed]
            > &
                QueryableStorageEntry<ApiType, [U8aFixed]>;
            /**
             * Per-chain USC write-ability metadata
             **/
            writeAbilityConfigs: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<SupportedChainsPrimitivesWriteAbilityConfig>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        system: {
            /**
             * The full account information for a particular account ID.
             **/
            account: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<FrameSystemAccountInfo>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Total length (in bytes) for all extrinsics put together, for the current block.
             **/
            allExtrinsicsLen: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * `Some` if a code upgrade has been authorized.
             **/
            authorizedUpgrade: AugmentedQuery<
                ApiType,
                () => Observable<Option<FrameSystemCodeUpgradeAuthorization>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Map of block numbers to block hashes.
             **/
            blockHash: AugmentedQuery<ApiType, (arg: u32 | AnyNumber | Uint8Array) => Observable<H256>, [u32]> &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * The current weight for the block.
             **/
            blockWeight: AugmentedQuery<ApiType, () => Observable<FrameSupportDispatchPerDispatchClassWeight>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Digest of the current block, also part of the block header.
             **/
            digest: AugmentedQuery<ApiType, () => Observable<SpRuntimeDigest>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The number of events in the `Events<T>` list.
             **/
            eventCount: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Events deposited for the current block.
             *
             * NOTE: The item is unbound and should therefore never be read on chain.
             * It could otherwise inflate the PoV size of a block.
             *
             * Events have a large in-memory size. Box the events to not go out-of-memory
             * just in case someone still reads them from within the runtime.
             **/
            events: AugmentedQuery<ApiType, () => Observable<Vec<FrameSystemEventRecord>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Mapping between a topic (represented by T::Hash) and a vector of indexes
             * of events in the `<Events<T>>` list.
             *
             * All topic vectors have deterministic storage locations depending on the topic. This
             * allows light-clients to leverage the changes trie storage tracking mechanism and
             * in case of changes fetch the list of events of interest.
             *
             * The value has the type `(BlockNumberFor<T>, EventIndex)` because if we used only just
             * the `EventIndex` then in case if the topic has the same contents on the next block
             * no notification will be triggered thus the event might be lost.
             **/
            eventTopics: AugmentedQuery<
                ApiType,
                (arg: H256 | string | Uint8Array) => Observable<Vec<ITuple<[u32, u32]>>>,
                [H256]
            > &
                QueryableStorageEntry<ApiType, [H256]>;
            /**
             * The execution phase of the block.
             **/
            executionPhase: AugmentedQuery<ApiType, () => Observable<Option<FrameSystemPhase>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Total extrinsics count for the current block.
             **/
            extrinsicCount: AugmentedQuery<ApiType, () => Observable<Option<u32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Extrinsics data for the current block (maps an extrinsic's index to its data).
             **/
            extrinsicData: AugmentedQuery<ApiType, (arg: u32 | AnyNumber | Uint8Array) => Observable<Bytes>, [u32]> &
                QueryableStorageEntry<ApiType, [u32]>;
            /**
             * The weight reclaimed for the extrinsic.
             *
             * This information is available until the end of the extrinsic execution.
             * More precisely this information is removed in `note_applied_extrinsic`.
             *
             * Logic doing some post dispatch weight reduction must update this storage to avoid duplicate
             * reduction.
             **/
            extrinsicWeightReclaimed: AugmentedQuery<ApiType, () => Observable<SpWeightsWeightV2Weight>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Whether all inherents have been applied.
             **/
            inherentsApplied: AugmentedQuery<ApiType, () => Observable<bool>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Stores the `spec_version` and `spec_name` of when the last runtime upgrade happened.
             **/
            lastRuntimeUpgrade: AugmentedQuery<
                ApiType,
                () => Observable<Option<FrameSystemLastRuntimeUpgradeInfo>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The current block number being processed. Set by `execute_block`.
             **/
            number: AugmentedQuery<ApiType, () => Observable<u32>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Hash of the previous block.
             **/
            parentHash: AugmentedQuery<ApiType, () => Observable<H256>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * True if we have upgraded so that AccountInfo contains three types of `RefCount`. False
             * (default) if not.
             **/
            upgradedToTripleRefCount: AugmentedQuery<ApiType, () => Observable<bool>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * True if we have upgraded so that `type RefCount` is `u32`. False (default) if not.
             **/
            upgradedToU32RefCount: AugmentedQuery<ApiType, () => Observable<bool>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        timestamp: {
            /**
             * Whether the timestamp has been updated in this block.
             *
             * This value is updated to `true` upon successful submission of a timestamp by a node.
             * It is then checked at the end of each block execution in the `on_finalize` hook.
             **/
            didUpdate: AugmentedQuery<ApiType, () => Observable<bool>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * The current time for the current block.
             **/
            now: AugmentedQuery<ApiType, () => Observable<u64>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        transactionPayment: {
            nextFeeMultiplier: AugmentedQuery<ApiType, () => Observable<u128>, []> & QueryableStorageEntry<ApiType, []>;
            storageVersion: AugmentedQuery<ApiType, () => Observable<PalletTransactionPaymentReleases>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * The `OnChargeTransaction` stores the withdrawn tx fee here.
             *
             * Use `withdraw_txfee` and `remaining_txfee` to access from outside the crate.
             **/
            txPaymentCredit: AugmentedQuery<
                ApiType,
                () => Observable<Option<FrameSupportTokensFungibleImbalance>>,
                []
            > &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        txPause: {
            /**
             * The set of calls that are explicitly paused.
             **/
            pausedCalls: AugmentedQuery<
                ApiType,
                (
                    arg: ITuple<[Bytes, Bytes]> | [Bytes | string | Uint8Array, Bytes | string | Uint8Array],
                ) => Observable<Option<Null>>,
                [ITuple<[Bytes, Bytes]>]
            > &
                QueryableStorageEntry<ApiType, [ITuple<[Bytes, Bytes]>]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
        voterList: {
            /**
             * Counter for the related counted storage map
             **/
            counterForListNodes: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Counter for the related counted storage map
             **/
            counterForPendingRebag: AugmentedQuery<ApiType, () => Observable<u32>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * A bag stored in storage.
             *
             * Stores a `Bag` struct, which stores head and tail pointers to itself.
             **/
            listBags: AugmentedQuery<
                ApiType,
                (arg: u64 | AnyNumber | Uint8Array) => Observable<Option<PalletBagsListListBag>>,
                [u64]
            > &
                QueryableStorageEntry<ApiType, [u64]>;
            /**
             * A single node, within some bag.
             *
             * Nodes store links forward and back within their respective bags.
             **/
            listNodes: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<PalletBagsListListNode>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Lock all updates to this pallet.
             *
             * If any nodes needs updating, removal or addition due to a temporary lock, the
             * [`Call::rebag`] can be used.
             **/
            lock: AugmentedQuery<ApiType, () => Observable<Option<Null>>, []> & QueryableStorageEntry<ApiType, []>;
            /**
             * Pointer that remembers the next node that will be auto-rebagged.
             * When `None`, the next scan will start from the list head again.
             **/
            nextNodeAutoRebagged: AugmentedQuery<ApiType, () => Observable<Option<AccountId32>>, []> &
                QueryableStorageEntry<ApiType, []>;
            /**
             * Accounts that failed to be inserted into the bags-list due to locking.
             * These accounts will be processed with priority in `on_idle` or via `rebag` extrinsic.
             *
             * Note: This storage is intentionally unbounded. The following factors make bounding
             * unnecessary:
             * 1. The storage usage is temporary - accounts are processed and removed in `on_idle`
             * 2. The pallet is only locked during snapshot generation, which is weight-limited
             * 3. Processing happens at multiple accounts per block, clearing even large backlogs quickly
             * 4. An artificial limit could be exhausted by an attacker, preventing legitimate
             * auto-rebagging from putting accounts in the correct position
             *
             * We don't store the score here - it's always fetched from `ScoreProvider` when processing,
             * ensuring we use the most up-to-date score (accounts may have been slashed, rewarded, etc.
             * while waiting in the queue).
             **/
            pendingRebag: AugmentedQuery<
                ApiType,
                (arg: AccountId32 | string | Uint8Array) => Observable<Option<Null>>,
                [AccountId32]
            > &
                QueryableStorageEntry<ApiType, [AccountId32]>;
            /**
             * Generic query
             **/
            [key: string]: QueryableStorageEntry<ApiType>;
        };
    } // AugmentedQueries
} // declare module
