// Auto-generated via `yarn polkadot-types-from-chain`, do not edit
/* eslint-disable */

// import type lookup before we augment - in some environments
// this is required to allow for ambient/previous definitions
import '@polkadot/api-base/types/consts';

import type { ApiTypes, AugmentedConst } from '@polkadot/api-base/types';
import type { Option, Text, Vec, u128, u16, u32, u64, u8 } from '@polkadot/types-codec';
import type { Codec } from '@polkadot/types-codec/types';
import type {
    FrameSupportPalletId,
    FrameSystemLimitsBlockLength,
    FrameSystemLimitsBlockWeights,
    SpVersionRuntimeVersion,
    SpWeightsRuntimeDbWeight,
    SpWeightsWeightV2Weight,
} from '@polkadot/types/lookup';

export type __AugmentedConst<ApiType extends ApiTypes> = AugmentedConst<ApiType>;

declare module '@polkadot/api-base/types/consts' {
    interface AugmentedConsts<ApiType extends ApiTypes> {
        attestation: {
            /**
             * Number of eras that staked funds must remain bonded for.
             **/
            bondingDuration: u32 & AugmentedConst<ApiType>;
            committmentInterval: u64 & AugmentedConst<ApiType>;
            defaultAttestationChainGenesisBlockNumber: u64 & AugmentedConst<ApiType>;
            defaultAttestationInterval: u64 & AugmentedConst<ApiType>;
            /**
             * Default duration in number of attestations for which we keep attestations after they are condensed in a checkpoint.
             **/
            defaultAttestationRetentionDuration: u32 & AugmentedConst<ApiType>;
            defaultAttestationsPerCheckpoint: u32 & AugmentedConst<ApiType>;
            /**
             * The default maximum catchup bound, expressed in **blocks**.
             * When an attestation chain falls behind the source chain (e.g.
             * during bootstrap or after a network stall), attestors produce
             * larger-than-usual attestations whose continuity proofs span
             * more blocks. To prevent unbounded proof sizes from overwhelming
             * runtime validation (risking an execution chain stall), this
             * parameter caps the continuity proof size: each catchup
             * attestation covers **at most** this many blocks.
             **/
            defaultMaxCatchup: u32 & AugmentedConst<ApiType>;
            defaultMinBondRequirement: u128 & AugmentedConst<ApiType>;
            /**
             * Default [`TargetSampleSize`] for chains registered without an explicit one.
             *
             * Inert — it does not affect quorum. Set at RFC-0174's ~120 sortition floor so the
             * default records the population at which committee sampling would start being worth
             * building, rather than any committee size actually run.
             **/
            defaultTargetSampleSize: u32 & AugmentedConst<ApiType>;
            /**
             * Runtime-safe ceiling for the per-chain checkpoint interval (see
             * [`Pallet::set_attestations_per_checkpoint`]). `CommitAttestationWeight::weigh_data`
             * charges `commit_attestation`'s declared dispatch weight with reads/writes that scale
             * linearly with this interval, so an unbounded value would let a privileged caller
             * inflate `commit_attestation`'s weight past the `Normal` block budget, after which no
             * attestor's commit could be included in a block. This must stay low enough that the
             * interval-driven weight leaves comfortable headroom under the smallest `Normal`
             * extrinsic weight limit configured across build profiles.
             **/
            maxAttestationCheckpointInterval: u32 & AugmentedConst<ApiType>;
            maxAttestationNodes: u32 & AugmentedConst<ApiType>;
            /**
             * Maximum number of successful `commit_attestation` calls per chain in a single block.
             * Attestors pipeline consecutive heights, each extending the one before, so more than
             * one can land per block; this must leave room for those. An over-limit commit fails
             * and stays valid for resubmission in a later block.
             **/
            maxAttestationsPerBlock: u32 & AugmentedConst<ApiType>;
            /**
             * Runtime-safe ceiling for the per-chain `MaxCatchup` (see [`Pallet::set_max_catchup`]).
             * Catch-up commits walk and checkpoint up to this many roots, so `integrity_test` checks
             * their declared weight against the `Normal` extrinsic limit at this value.
             **/
            maxCatchupCeiling: u32 & AugmentedConst<ApiType>;
            /**
             * Runtime-safe ceiling for the per-chain attestation interval (see
             * [`Pallet::set_chain_attestation_interval`]). Bounds `max_roots` (`max(MaxCatchup,
             * interval)`) in continuity-proof validation, so an unbounded value would neuter the
             * `OversizedContinuityProof` guard the same way an unbounded checkpoint interval
             * neuters the `commit_attestation` weight bound.
             **/
            maxChainAttestationInterval: u64 & AugmentedConst<ApiType>;
            /**
             * Maximum length of a chain's [`CheckpointingQueues`] entry. Must be greater than
             * `2 * MaxAttestationCheckpointInterval + 1`.
             **/
            maxCheckpointingQueueLen: u32 & AugmentedConst<ApiType>;
            maxCheckpointsImportedPerCall: u32 & AugmentedConst<ApiType>;
            maxUnlockingChunks: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        babe: {
            /**
             * The amount of time, in slots, that each epoch should last.
             * NOTE: Currently it is not possible to change the epoch duration after
             * the chain has started. Attempting to do so will brick block production.
             **/
            epochDuration: u64 & AugmentedConst<ApiType>;
            /**
             * The expected average block time at which BABE should be creating
             * blocks. Since BABE is probabilistic it is not trivial to figure out
             * what the expected average block time should be based on the slot
             * duration and the security parameter `c` (where `1 - c` represents
             * the probability of a slot being empty).
             **/
            expectedBlockTime: u64 & AugmentedConst<ApiType>;
            /**
             * Max number of authorities allowed
             **/
            maxAuthorities: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of nominators for each validator.
             **/
            maxNominators: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        balances: {
            /**
             * The minimum amount required to keep an account open. MUST BE GREATER THAN ZERO!
             *
             * If you *really* need it to be zero, you can enable the feature `insecure_zero_ed` for
             * this pallet. However, you do so at your own risk: this will open up a major DoS vector.
             * In case you have multiple sources of provider references, you may also get unexpected
             * behaviour if you set this to zero.
             *
             * Bottom line: Do yourself a favour and make it at least one!
             **/
            existentialDeposit: u128 & AugmentedConst<ApiType>;
            /**
             * The maximum number of individual freeze locks that can exist on an account at any time.
             **/
            maxFreezes: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of locks that should exist on an account.
             * Not strictly enforced, but used for weight estimation.
             *
             * Use of locks is deprecated in favour of freezes. See `https://github.com/paritytech/substrate/pull/12951/`
             **/
            maxLocks: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of named reserves that can exist on an account.
             *
             * Use of reserves is deprecated in favour of holds. See `https://github.com/paritytech/substrate/pull/12951/`
             **/
            maxReserves: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        fastUnstake: {
            /**
             * Deposit to take for unstaking, to make sure we're able to slash the it in order to cover
             * the costs of resources on unsuccessful unstake.
             **/
            deposit: u128 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        grandpa: {
            /**
             * Max Authorities in use
             **/
            maxAuthorities: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of nominators for each validator.
             **/
            maxNominators: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of entries to keep in the set id to session index mapping.
             *
             * Since the `SetIdSession` map is only used for validating equivocations this
             * value should relate to the bonding duration of whatever staking system is
             * being used (if any). If equivocation handling is not enabled then this value
             * can be zero.
             **/
            maxSetIdSessionEntries: u64 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        identity: {
            /**
             * The amount held on deposit for a registered identity.
             **/
            basicDeposit: u128 & AugmentedConst<ApiType>;
            /**
             * The amount held on deposit per encoded byte for a registered identity.
             **/
            byteDeposit: u128 & AugmentedConst<ApiType>;
            /**
             * Maximum number of registrars allowed in the system. Needed to bound the complexity
             * of, e.g., updating judgements.
             **/
            maxRegistrars: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of sub-accounts allowed per identified account.
             **/
            maxSubAccounts: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum length of a suffix.
             **/
            maxSuffixLength: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum length of a username, including its suffix and any system-added delimiters.
             **/
            maxUsernameLength: u32 & AugmentedConst<ApiType>;
            /**
             * The number of blocks within which a username grant must be accepted.
             **/
            pendingUsernameExpiration: u32 & AugmentedConst<ApiType>;
            /**
             * The amount held on deposit for a registered subaccount. This should account for the fact
             * that one storage item's value will increase by the size of an account ID, and there will
             * be another trie item whose value is the size of an account ID plus 32 bytes.
             **/
            subAccountDeposit: u128 & AugmentedConst<ApiType>;
            /**
             * The amount held on deposit per registered username. This value should change only in
             * runtime upgrades with proper migration of existing deposits.
             **/
            usernameDeposit: u128 & AugmentedConst<ApiType>;
            /**
             * The number of blocks that must pass to enable the permanent deletion of a username by
             * its respective authority.
             **/
            usernameGracePeriod: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        imOnline: {
            /**
             * A configuration for base priority of unsigned transactions.
             *
             * This is exposed so that it can be tuned for particular runtime, when
             * multiple pallets send unsigned transactions.
             **/
            unsignedPriority: u64 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        multiBlockMigrations: {
            /**
             * The maximal length of an encoded cursor.
             *
             * A good default needs to selected such that no migration will ever have a cursor with MEL
             * above this limit. This is statically checked in `integrity_test`.
             **/
            cursorMaxLen: u32 & AugmentedConst<ApiType>;
            /**
             * The maximal length of an encoded identifier.
             *
             * A good default needs to selected such that no migration will ever have an identifier
             * with MEL above this limit. This is statically checked in `integrity_test`.
             **/
            identifierMaxLen: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        multisig: {
            /**
             * The base amount of currency needed to reserve for creating a multisig execution or to
             * store a dispatch call for later.
             *
             * This is held for an additional storage item whose value size is
             * `4 + sizeof((BlockNumber, Balance, AccountId))` bytes and whose key size is
             * `32 + sizeof(AccountId)` bytes.
             **/
            depositBase: u128 & AugmentedConst<ApiType>;
            /**
             * The amount of currency needed per unit threshold when creating a multisig execution.
             *
             * This is held for adding 32 bytes more into a pre-existing storage value.
             **/
            depositFactor: u128 & AugmentedConst<ApiType>;
            /**
             * The maximum amount of signatories allowed in the multisig.
             **/
            maxSignatories: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        nominationPools: {
            /**
             * The maximum pool points-to-balance ratio that an `open` pool can have.
             *
             * This is important in the event slashing takes place and the pool's points-to-balance
             * ratio becomes disproportional.
             *
             * Moreover, this relates to the `RewardCounter` type as well, as the arithmetic operations
             * are a function of number of points, and by setting this value to e.g. 10, you ensure
             * that the total number of points in the system are at most 10 times the total_issuance of
             * the chain, in the absolute worse case.
             *
             * For a value of 10, the threshold would be a pool points-to-balance ratio of 10:1.
             * Such a scenario would also be the equivalent of the pool being 90% slashed.
             **/
            maxPointsToBalance: u8 & AugmentedConst<ApiType>;
            /**
             * The maximum number of simultaneous unbonding chunks that can exist per member.
             **/
            maxUnbonding: u32 & AugmentedConst<ApiType>;
            /**
             * The nomination pool's pallet id.
             **/
            palletId: FrameSupportPalletId & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        proxy: {
            /**
             * The base amount of currency needed to reserve for creating an announcement.
             *
             * This is held when a new storage item holding a `Balance` is created (typically 16
             * bytes).
             **/
            announcementDepositBase: u128 & AugmentedConst<ApiType>;
            /**
             * The amount of currency needed per announcement made.
             *
             * This is held for adding an `AccountId`, `Hash` and `BlockNumber` (typically 68 bytes)
             * into a pre-existing storage value.
             **/
            announcementDepositFactor: u128 & AugmentedConst<ApiType>;
            /**
             * The maximum amount of time-delayed announcements that are allowed to be pending.
             **/
            maxPending: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum amount of proxies allowed for a single account.
             **/
            maxProxies: u32 & AugmentedConst<ApiType>;
            /**
             * The base amount of currency needed to reserve for creating a proxy.
             *
             * This is held for an additional storage item whose value size is
             * `sizeof(Balance)` bytes and whose key size is `sizeof(AccountId)` bytes.
             **/
            proxyDepositBase: u128 & AugmentedConst<ApiType>;
            /**
             * The amount of currency needed per proxy added.
             *
             * This is held for adding 32 bytes plus an instance of `ProxyType` more into a
             * pre-existing storage value. Thus, when configuring `ProxyDepositFactor` one should take
             * into account `32 + proxy_type.encode().len()` bytes of data.
             **/
            proxyDepositFactor: u128 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        randomness: {
            /**
             * The maximum number of epoch-indexed randomness entries to retain. Once the
             * store is full, inserting a new epoch evicts the oldest (lowest epoch index)
             * entry to make room.
             **/
            maxRandomnessEntries: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        safeMode: {
            /**
             * The amount that will be reserved upon calling [`Pallet::enter`].
             *
             * `None` disallows permissionlessly enabling the safe-mode and is a sane default.
             **/
            enterDepositAmount: Option<u128> & AugmentedConst<ApiType>;
            /**
             * For how many blocks the safe-mode will be entered by [`Pallet::enter`].
             **/
            enterDuration: u32 & AugmentedConst<ApiType>;
            /**
             * The amount that will be reserved upon calling [`Pallet::extend`].
             *
             * `None` disallows permissionlessly extending the safe-mode and is a sane default.
             **/
            extendDepositAmount: Option<u128> & AugmentedConst<ApiType>;
            /**
             * For how many blocks the safe-mode can be extended by each [`Pallet::extend`] call.
             *
             * This does not impose a hard limit as the safe-mode can be extended multiple times.
             **/
            extendDuration: u32 & AugmentedConst<ApiType>;
            /**
             * The minimal duration a deposit will remain reserved after safe-mode is entered or
             * extended, unless [`Pallet::force_release_deposit`] is successfully called sooner.
             *
             * Every deposit is tied to a specific activation or extension, thus each deposit can be
             * released independently after the delay for it has passed.
             *
             * `None` disallows permissionlessly releasing the safe-mode deposits and is a sane
             * default.
             **/
            releaseDelay: Option<u32> & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        scheduler: {
            /**
             * The maximum weight that may be scheduled per block for any dispatchables.
             **/
            maximumWeight: SpWeightsWeightV2Weight & AugmentedConst<ApiType>;
            /**
             * The maximum number of scheduled calls in the queue for a single block.
             *
             * NOTE:
             * + Dependent pallets' benchmarks might require a higher limit for the setting. Set a
             * higher limit under `runtime-benchmarks` feature.
             **/
            maxScheduledPerBlock: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        session: {
            /**
             * The amount to be held when setting keys.
             **/
            keyDeposit: u128 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        staking: {
            /**
             * Number of eras that staked funds must remain bonded for.
             **/
            bondingDuration: u32 & AugmentedConst<ApiType>;
            /**
             * Number of eras to keep in history.
             *
             * Following information is kept for eras in `[current_era -
             * HistoryDepth, current_era]`: `ErasStakers`, `ErasStakersClipped`,
             * `ErasValidatorPrefs`, `ErasValidatorReward`, `ErasRewardPoints`,
             * `ErasTotalStake`, `ErasStartSessionIndex`, `ClaimedRewards`, `ErasStakersPaged`,
             * `ErasStakersOverview`.
             *
             * Must be more than the number of eras delayed by session.
             * I.e. active era must always be in history. I.e. `active_era >
             * current_era - history_depth` must be guaranteed.
             *
             * If migrating an existing pallet from storage value to config value,
             * this should be set to same value or greater as in storage.
             *
             * Note: `HistoryDepth` is used as the upper bound for the `BoundedVec`
             * item `StakingLedger.legacy_claimed_rewards`. Setting this value lower than
             * the existing value can lead to inconsistencies in the
             * `StakingLedger` and will need to be handled properly in a migration.
             * The test `reducing_history_depth_abrupt` shows this effect.
             **/
            historyDepth: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum size of each `T::ExposurePage`.
             *
             * An `ExposurePage` is weakly bounded to a maximum of `MaxExposurePageSize`
             * nominators.
             *
             * For older non-paged exposure, a reward payout was restricted to the top
             * `MaxExposurePageSize` nominators. This is to limit the i/o cost for the
             * nominator payout.
             *
             * Note: `MaxExposurePageSize` is used to bound `ClaimedRewards` and is unsafe to reduce
             * without handling it in a migration.
             **/
            maxExposurePageSize: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum number of `unlocking` chunks a [`StakingLedger`] can
             * have. Effectively determines how many unique eras a staker may be
             * unbonding in.
             *
             * Note: `MaxUnlockingChunks` is used as the upper bound for the
             * `BoundedVec` item `StakingLedger.unlocking`. Setting this value
             * lower than the existing value can lead to inconsistencies in the
             * `StakingLedger` and will need to be handled properly in a runtime
             * migration. The test `reducing_max_unlocking_chunks_abrupt` shows
             * this effect.
             **/
            maxUnlockingChunks: u32 & AugmentedConst<ApiType>;
            /**
             * The absolute maximum of winner validators this pallet should return.
             **/
            maxValidatorSet: u32 & AugmentedConst<ApiType>;
            /**
             * Number of sessions per era.
             **/
            sessionsPerEra: u32 & AugmentedConst<ApiType>;
            /**
             * Number of eras that slashes are deferred by, after computation.
             *
             * This should be less than the bonding duration. Set to 0 if slashes
             * should be applied immediately, without opportunity for intervention.
             **/
            slashDeferDuration: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        supportedChains: {
            /**
             * Determines which maturity strategy attestors will use when fetching source chain
             * blocks and building attestations. Strict strategies such as EvmFinalized delay
             * longer before building attestations, ensuring that attestations won't be created
             * from blocks which could be re-orged.
             *
             * Maturity strategies use the String type for extensability.
             *
             * Expected strategies:
             * - "EvmFinalized" Gets blocks once they are finalized
             * - "EvmSafe" Gets blocks once they are confirmed
             * - "EvmLatest" Gets blocks as soon as available
             * - "FixedDelay: X" Gets blocks after they are X blocks old
             **/
            defaultMaturityStrategy: Text & AugmentedConst<ApiType>;
            /**
             * Maximum number of chains that can be registered at once.
             *
             * The epoch hook elects attestors for every supported chain and applies their pending
             * updates in a single mandatory block, so this is what keeps that work, and the weight it
             * reports, bounded.
             **/
            maxSupportedChains: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        system: {
            /**
             * Maximum number of block number to block hash mappings to keep (oldest pruned first).
             **/
            blockHashCount: u32 & AugmentedConst<ApiType>;
            /**
             * The maximum length of a block (in bytes).
             **/
            blockLength: FrameSystemLimitsBlockLength & AugmentedConst<ApiType>;
            /**
             * Block & extrinsics weights: base values and limits.
             **/
            blockWeights: FrameSystemLimitsBlockWeights & AugmentedConst<ApiType>;
            /**
             * The weight of runtime database operations the runtime can invoke.
             **/
            dbWeight: SpWeightsRuntimeDbWeight & AugmentedConst<ApiType>;
            /**
             * The designated SS58 prefix of this chain.
             *
             * This replaces the "ss58Format" property declared in the chain spec. Reason is
             * that the runtime should know about the prefix in order to make use of it as
             * an identifier of the chain.
             **/
            ss58Prefix: u16 & AugmentedConst<ApiType>;
            /**
             * Get the chain's in-code version.
             **/
            version: SpVersionRuntimeVersion & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        timestamp: {
            /**
             * The minimum period between blocks.
             *
             * Be aware that this is different to the *expected* period that the block production
             * apparatus provides. Your chosen consensus system will generally work with this to
             * determine a sensible block time. For example, in the Aura pallet it will be double this
             * period on default settings.
             **/
            minimumPeriod: u64 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        transactionPayment: {
            /**
             * A fee multiplier for `Operational` extrinsics to compute "virtual tip" to boost their
             * `priority`
             *
             * This value is multiplied by the `final_fee` to obtain a "virtual tip" that is later
             * added to a tip component in regular `priority` calculations.
             * It means that a `Normal` transaction can front-run a similarly-sized `Operational`
             * extrinsic (with no tip), by including a tip value greater than the virtual tip.
             *
             * ```rust,ignore
             * // For `Normal`
             * let priority = priority_calc(tip);
             *
             * // For `Operational`
             * let virtual_tip = (inclusion_fee + tip) * OperationalFeeMultiplier;
             * let priority = priority_calc(tip + virtual_tip);
             * ```
             *
             * Note that since we use `final_fee` the multiplier applies also to the regular `tip`
             * sent with the transaction. So, not only does the transaction get a priority bump based
             * on the `inclusion_fee`, but we also amplify the impact of tips applied to `Operational`
             * transactions.
             **/
            operationalFeeMultiplier: u8 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        txPause: {
            /**
             * Maximum length for pallet name and call name SCALE encoded string names.
             *
             * TOO LONG NAMES WILL BE TREATED AS PAUSED.
             **/
            maxNameLen: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        utility: {
            /**
             * The limit on the number of batched calls.
             **/
            batchedCallsLimit: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
        voterList: {
            /**
             * The list of thresholds separating the various bags.
             *
             * Ids are separated into unsorted bags according to their score. This specifies the
             * thresholds separating the bags. An id's bag is the largest bag for which the id's score
             * is less than or equal to its upper threshold.
             *
             * When ids are iterated, higher bags are iterated completely before lower bags. This means
             * that iteration is _semi-sorted_: ids of higher score tend to come before ids of lower
             * score, but peer ids within a particular bag are sorted in insertion order.
             *
             * # Expressing the constant
             *
             * This constant must be sorted in strictly increasing order. Duplicate items are not
             * permitted.
             *
             * There is an implied upper limit of `Score::MAX`; that value does not need to be
             * specified within the bag. For any two threshold lists, if one ends with
             * `Score::MAX`, the other one does not, and they are otherwise equal, the two
             * lists will behave identically.
             *
             * # Calculation
             *
             * It is recommended to generate the set of thresholds in a geometric series, such that
             * there exists some constant ratio such that `threshold[k + 1] == (threshold[k] *
             * constant_ratio).max(threshold[k] + 1)` for all `k`.
             *
             * The helpers in the `/utils/frame/generate-bags` module can simplify this calculation.
             *
             * # Examples
             *
             * - If `BagThresholds::get().is_empty()`, then all ids are put into the same bag, and
             * iteration is strictly in insertion order.
             * - If `BagThresholds::get().len() == 64`, and the thresholds are determined according to
             * the procedure given above, then the constant ratio is equal to 2.
             * - If `BagThresholds::get().len() == 200`, and the thresholds are determined according to
             * the procedure given above, then the constant ratio is approximately equal to 1.248.
             * - If the threshold list begins `[1, 2, 3, ...]`, then an id with score 0 or 1 will fall
             * into bag 0, an id with score 2 will fall into bag 1, etc.
             *
             * # Migration
             *
             * In the event that this list ever changes, a copy of the old bags list must be retained.
             * With that `List::migrate` can be called, which will perform the appropriate migration.
             **/
            bagThresholds: Vec<u64> & AugmentedConst<ApiType>;
            /**
             * Maximum number of accounts that may be re-bagged automatically in `on_idle`.
             *
             * A value of `0` (obtained by configuring `type MaxAutoRebagPerBlock = ();`) disables
             * the feature.
             **/
            maxAutoRebagPerBlock: u32 & AugmentedConst<ApiType>;
            /**
             * Generic const
             **/
            [key: string]: Codec;
        };
    } // AugmentedConsts
} // declare module
