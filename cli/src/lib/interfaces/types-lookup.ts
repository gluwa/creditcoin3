// Auto-generated via `yarn polkadot-types-from-defs`, do not edit
/* eslint-disable */

// import type lookup before we augment - in some environments
// this is required to allow for ambient/previous definitions
import '@polkadot/types/lookup';

import type { Data } from '@polkadot/types';
import type {
    BTreeMap,
    Bytes,
    Compact,
    Enum,
    Null,
    Option,
    Result,
    Struct,
    Text,
    U256,
    U8aFixed,
    Vec,
    bool,
    u128,
    u16,
    u32,
    u64,
    u8,
} from '@polkadot/types-codec';
import type { ITuple } from '@polkadot/types-codec/types';
import type {
    AccountId32,
    Call,
    H160,
    H256,
    MultiAddress,
    Perbill,
    Percent,
    Permill,
} from '@polkadot/types/interfaces/runtime';
import type { Event } from '@polkadot/types/interfaces/system';

declare module '@polkadot/types/lookup' {
    /** @name FrameSystemAccountInfo (3) */
    interface FrameSystemAccountInfo extends Struct {
        readonly nonce: u32;
        readonly consumers: u32;
        readonly providers: u32;
        readonly sufficients: u32;
        readonly data: PalletBalancesAccountData;
    }

    /** @name PalletBalancesAccountData (5) */
    interface PalletBalancesAccountData extends Struct {
        readonly free: u128;
        readonly reserved: u128;
        readonly frozen: u128;
        readonly flags: u128;
    }

    /** @name FrameSupportDispatchPerDispatchClassWeight (9) */
    interface FrameSupportDispatchPerDispatchClassWeight extends Struct {
        readonly normal: SpWeightsWeightV2Weight;
        readonly operational: SpWeightsWeightV2Weight;
        readonly mandatory: SpWeightsWeightV2Weight;
    }

    /** @name SpWeightsWeightV2Weight (10) */
    interface SpWeightsWeightV2Weight extends Struct {
        readonly refTime: Compact<u64>;
        readonly proofSize: Compact<u64>;
    }

    /** @name SpRuntimeDigest (15) */
    interface SpRuntimeDigest extends Struct {
        readonly logs: Vec<SpRuntimeDigestDigestItem>;
    }

    /** @name SpRuntimeDigestDigestItem (17) */
    interface SpRuntimeDigestDigestItem extends Enum {
        readonly isOther: boolean;
        readonly asOther: Bytes;
        readonly isConsensus: boolean;
        readonly asConsensus: ITuple<[U8aFixed, Bytes]>;
        readonly isSeal: boolean;
        readonly asSeal: ITuple<[U8aFixed, Bytes]>;
        readonly isPreRuntime: boolean;
        readonly asPreRuntime: ITuple<[U8aFixed, Bytes]>;
        readonly isRuntimeEnvironmentUpdated: boolean;
        readonly type: 'Other' | 'Consensus' | 'Seal' | 'PreRuntime' | 'RuntimeEnvironmentUpdated';
    }

    /** @name FrameSystemEventRecord (20) */
    interface FrameSystemEventRecord extends Struct {
        readonly phase: FrameSystemPhase;
        readonly event: Event;
        readonly topics: Vec<H256>;
    }

    /** @name FrameSystemEvent (22) */
    interface FrameSystemEvent extends Enum {
        readonly isExtrinsicSuccess: boolean;
        readonly asExtrinsicSuccess: {
            readonly dispatchInfo: FrameSystemDispatchEventInfo;
        } & Struct;
        readonly isExtrinsicFailed: boolean;
        readonly asExtrinsicFailed: {
            readonly dispatchError: SpRuntimeDispatchError;
            readonly dispatchInfo: FrameSystemDispatchEventInfo;
        } & Struct;
        readonly isCodeUpdated: boolean;
        readonly isNewAccount: boolean;
        readonly asNewAccount: {
            readonly account: AccountId32;
        } & Struct;
        readonly isKilledAccount: boolean;
        readonly asKilledAccount: {
            readonly account: AccountId32;
        } & Struct;
        readonly isRemarked: boolean;
        readonly asRemarked: {
            readonly sender: AccountId32;
            readonly hash_: H256;
        } & Struct;
        readonly isUpgradeAuthorized: boolean;
        readonly asUpgradeAuthorized: {
            readonly codeHash: H256;
            readonly checkVersion: bool;
        } & Struct;
        readonly isRejectedInvalidAuthorizedUpgrade: boolean;
        readonly asRejectedInvalidAuthorizedUpgrade: {
            readonly codeHash: H256;
            readonly error: SpRuntimeDispatchError;
        } & Struct;
        readonly type:
            | 'ExtrinsicSuccess'
            | 'ExtrinsicFailed'
            | 'CodeUpdated'
            | 'NewAccount'
            | 'KilledAccount'
            | 'Remarked'
            | 'UpgradeAuthorized'
            | 'RejectedInvalidAuthorizedUpgrade';
    }

    /** @name FrameSystemDispatchEventInfo (23) */
    interface FrameSystemDispatchEventInfo extends Struct {
        readonly weight: SpWeightsWeightV2Weight;
        readonly class: FrameSupportDispatchDispatchClass;
        readonly paysFee: FrameSupportDispatchPays;
    }

    /** @name FrameSupportDispatchDispatchClass (24) */
    interface FrameSupportDispatchDispatchClass extends Enum {
        readonly isNormal: boolean;
        readonly isOperational: boolean;
        readonly isMandatory: boolean;
        readonly type: 'Normal' | 'Operational' | 'Mandatory';
    }

    /** @name FrameSupportDispatchPays (25) */
    interface FrameSupportDispatchPays extends Enum {
        readonly isYes: boolean;
        readonly isNo: boolean;
        readonly type: 'Yes' | 'No';
    }

    /** @name SpRuntimeDispatchError (26) */
    interface SpRuntimeDispatchError extends Enum {
        readonly isOther: boolean;
        readonly isCannotLookup: boolean;
        readonly isBadOrigin: boolean;
        readonly isModule: boolean;
        readonly asModule: SpRuntimeModuleError;
        readonly isConsumerRemaining: boolean;
        readonly isNoProviders: boolean;
        readonly isTooManyConsumers: boolean;
        readonly isToken: boolean;
        readonly asToken: SpRuntimeTokenError;
        readonly isArithmetic: boolean;
        readonly asArithmetic: SpArithmeticArithmeticError;
        readonly isTransactional: boolean;
        readonly asTransactional: SpRuntimeTransactionalError;
        readonly isExhausted: boolean;
        readonly isCorruption: boolean;
        readonly isUnavailable: boolean;
        readonly isRootNotAllowed: boolean;
        readonly isTrie: boolean;
        readonly asTrie: SpRuntimeProvingTrieTrieError;
        readonly type:
            | 'Other'
            | 'CannotLookup'
            | 'BadOrigin'
            | 'Module'
            | 'ConsumerRemaining'
            | 'NoProviders'
            | 'TooManyConsumers'
            | 'Token'
            | 'Arithmetic'
            | 'Transactional'
            | 'Exhausted'
            | 'Corruption'
            | 'Unavailable'
            | 'RootNotAllowed'
            | 'Trie';
    }

    /** @name SpRuntimeModuleError (27) */
    interface SpRuntimeModuleError extends Struct {
        readonly index: u8;
        readonly error: U8aFixed;
    }

    /** @name SpRuntimeTokenError (28) */
    interface SpRuntimeTokenError extends Enum {
        readonly isFundsUnavailable: boolean;
        readonly isOnlyProvider: boolean;
        readonly isBelowMinimum: boolean;
        readonly isCannotCreate: boolean;
        readonly isUnknownAsset: boolean;
        readonly isFrozen: boolean;
        readonly isUnsupported: boolean;
        readonly isCannotCreateHold: boolean;
        readonly isNotExpendable: boolean;
        readonly isBlocked: boolean;
        readonly type:
            | 'FundsUnavailable'
            | 'OnlyProvider'
            | 'BelowMinimum'
            | 'CannotCreate'
            | 'UnknownAsset'
            | 'Frozen'
            | 'Unsupported'
            | 'CannotCreateHold'
            | 'NotExpendable'
            | 'Blocked';
    }

    /** @name SpArithmeticArithmeticError (29) */
    interface SpArithmeticArithmeticError extends Enum {
        readonly isUnderflow: boolean;
        readonly isOverflow: boolean;
        readonly isDivisionByZero: boolean;
        readonly type: 'Underflow' | 'Overflow' | 'DivisionByZero';
    }

    /** @name SpRuntimeTransactionalError (30) */
    interface SpRuntimeTransactionalError extends Enum {
        readonly isLimitReached: boolean;
        readonly isNoLayer: boolean;
        readonly type: 'LimitReached' | 'NoLayer';
    }

    /** @name SpRuntimeProvingTrieTrieError (31) */
    interface SpRuntimeProvingTrieTrieError extends Enum {
        readonly isInvalidStateRoot: boolean;
        readonly isIncompleteDatabase: boolean;
        readonly isValueAtIncompleteKey: boolean;
        readonly isDecoderError: boolean;
        readonly isInvalidHash: boolean;
        readonly isDuplicateKey: boolean;
        readonly isExtraneousNode: boolean;
        readonly isExtraneousValue: boolean;
        readonly isExtraneousHashReference: boolean;
        readonly isInvalidChildReference: boolean;
        readonly isValueMismatch: boolean;
        readonly isIncompleteProof: boolean;
        readonly isRootMismatch: boolean;
        readonly isDecodeError: boolean;
        readonly type:
            | 'InvalidStateRoot'
            | 'IncompleteDatabase'
            | 'ValueAtIncompleteKey'
            | 'DecoderError'
            | 'InvalidHash'
            | 'DuplicateKey'
            | 'ExtraneousNode'
            | 'ExtraneousValue'
            | 'ExtraneousHashReference'
            | 'InvalidChildReference'
            | 'ValueMismatch'
            | 'IncompleteProof'
            | 'RootMismatch'
            | 'DecodeError';
    }

    /** @name PalletBalancesEvent (32) */
    interface PalletBalancesEvent extends Enum {
        readonly isEndowed: boolean;
        readonly asEndowed: {
            readonly account: AccountId32;
            readonly freeBalance: u128;
        } & Struct;
        readonly isDustLost: boolean;
        readonly asDustLost: {
            readonly account: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isTransfer: boolean;
        readonly asTransfer: {
            readonly from: AccountId32;
            readonly to: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isBalanceSet: boolean;
        readonly asBalanceSet: {
            readonly who: AccountId32;
            readonly free: u128;
        } & Struct;
        readonly isReserved: boolean;
        readonly asReserved: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isUnreserved: boolean;
        readonly asUnreserved: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isReserveRepatriated: boolean;
        readonly asReserveRepatriated: {
            readonly from: AccountId32;
            readonly to: AccountId32;
            readonly amount: u128;
            readonly destinationStatus: FrameSupportTokensMiscBalanceStatus;
        } & Struct;
        readonly isDeposit: boolean;
        readonly asDeposit: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isWithdraw: boolean;
        readonly asWithdraw: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isSlashed: boolean;
        readonly asSlashed: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isMinted: boolean;
        readonly asMinted: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isMintedCredit: boolean;
        readonly asMintedCredit: {
            readonly amount: u128;
        } & Struct;
        readonly isBurned: boolean;
        readonly asBurned: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isBurnedDebt: boolean;
        readonly asBurnedDebt: {
            readonly amount: u128;
        } & Struct;
        readonly isSuspended: boolean;
        readonly asSuspended: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isRestored: boolean;
        readonly asRestored: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isUpgraded: boolean;
        readonly asUpgraded: {
            readonly who: AccountId32;
        } & Struct;
        readonly isIssued: boolean;
        readonly asIssued: {
            readonly amount: u128;
        } & Struct;
        readonly isRescinded: boolean;
        readonly asRescinded: {
            readonly amount: u128;
        } & Struct;
        readonly isLocked: boolean;
        readonly asLocked: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isUnlocked: boolean;
        readonly asUnlocked: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isFrozen: boolean;
        readonly asFrozen: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isThawed: boolean;
        readonly asThawed: {
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isTotalIssuanceForced: boolean;
        readonly asTotalIssuanceForced: {
            readonly old: u128;
            readonly new_: u128;
        } & Struct;
        readonly isHeld: boolean;
        readonly asHeld: {
            readonly reason: Creditcoin3RuntimeRuntimeHoldReason;
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isBurnedHeld: boolean;
        readonly asBurnedHeld: {
            readonly reason: Creditcoin3RuntimeRuntimeHoldReason;
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isTransferOnHold: boolean;
        readonly asTransferOnHold: {
            readonly reason: Creditcoin3RuntimeRuntimeHoldReason;
            readonly source: AccountId32;
            readonly dest: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isTransferAndHold: boolean;
        readonly asTransferAndHold: {
            readonly reason: Creditcoin3RuntimeRuntimeHoldReason;
            readonly source: AccountId32;
            readonly dest: AccountId32;
            readonly transferred: u128;
        } & Struct;
        readonly isReleased: boolean;
        readonly asReleased: {
            readonly reason: Creditcoin3RuntimeRuntimeHoldReason;
            readonly who: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isUnexpected: boolean;
        readonly asUnexpected: PalletBalancesUnexpectedKind;
        readonly type:
            | 'Endowed'
            | 'DustLost'
            | 'Transfer'
            | 'BalanceSet'
            | 'Reserved'
            | 'Unreserved'
            | 'ReserveRepatriated'
            | 'Deposit'
            | 'Withdraw'
            | 'Slashed'
            | 'Minted'
            | 'MintedCredit'
            | 'Burned'
            | 'BurnedDebt'
            | 'Suspended'
            | 'Restored'
            | 'Upgraded'
            | 'Issued'
            | 'Rescinded'
            | 'Locked'
            | 'Unlocked'
            | 'Frozen'
            | 'Thawed'
            | 'TotalIssuanceForced'
            | 'Held'
            | 'BurnedHeld'
            | 'TransferOnHold'
            | 'TransferAndHold'
            | 'Released'
            | 'Unexpected';
    }

    /** @name FrameSupportTokensMiscBalanceStatus (33) */
    interface FrameSupportTokensMiscBalanceStatus extends Enum {
        readonly isFree: boolean;
        readonly isReserved: boolean;
        readonly type: 'Free' | 'Reserved';
    }

    /** @name Creditcoin3RuntimeRuntimeHoldReason (34) */
    interface Creditcoin3RuntimeRuntimeHoldReason extends Enum {
        readonly isStaking: boolean;
        readonly asStaking: PalletStakingPalletHoldReason;
        readonly isSession: boolean;
        readonly asSession: PalletSessionHoldReason;
        readonly isSafeMode: boolean;
        readonly asSafeMode: PalletSafeModeHoldReason;
        readonly isPreimage: boolean;
        readonly asPreimage: PalletPreimageHoldReason;
        readonly type: 'Staking' | 'Session' | 'SafeMode' | 'Preimage';
    }

    /** @name PalletStakingPalletHoldReason (35) */
    interface PalletStakingPalletHoldReason extends Enum {
        readonly isStaking: boolean;
        readonly type: 'Staking';
    }

    /** @name PalletSessionHoldReason (36) */
    interface PalletSessionHoldReason extends Enum {
        readonly isKeys: boolean;
        readonly type: 'Keys';
    }

    /** @name PalletSafeModeHoldReason (37) */
    interface PalletSafeModeHoldReason extends Enum {
        readonly isEnterOrExtend: boolean;
        readonly type: 'EnterOrExtend';
    }

    /** @name PalletPreimageHoldReason (38) */
    interface PalletPreimageHoldReason extends Enum {
        readonly isPreimage: boolean;
        readonly type: 'Preimage';
    }

    /** @name PalletBalancesUnexpectedKind (39) */
    interface PalletBalancesUnexpectedKind extends Enum {
        readonly isBalanceUpdated: boolean;
        readonly isFailedToMutateAccount: boolean;
        readonly type: 'BalanceUpdated' | 'FailedToMutateAccount';
    }

    /** @name PalletStakingPalletEvent (40) */
    interface PalletStakingPalletEvent extends Enum {
        readonly isEraPaid: boolean;
        readonly asEraPaid: {
            readonly eraIndex: u32;
            readonly validatorPayout: u128;
            readonly remainder: u128;
        } & Struct;
        readonly isRewarded: boolean;
        readonly asRewarded: {
            readonly stash: AccountId32;
            readonly dest: PalletStakingRewardDestination;
            readonly amount: u128;
        } & Struct;
        readonly isSlashed: boolean;
        readonly asSlashed: {
            readonly staker: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isSlashReported: boolean;
        readonly asSlashReported: {
            readonly validator: AccountId32;
            readonly fraction: Perbill;
            readonly slashEra: u32;
        } & Struct;
        readonly isOldSlashingReportDiscarded: boolean;
        readonly asOldSlashingReportDiscarded: {
            readonly sessionIndex: u32;
        } & Struct;
        readonly isStakersElected: boolean;
        readonly isBonded: boolean;
        readonly asBonded: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isUnbonded: boolean;
        readonly asUnbonded: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isWithdrawn: boolean;
        readonly asWithdrawn: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isKicked: boolean;
        readonly asKicked: {
            readonly nominator: AccountId32;
            readonly stash: AccountId32;
        } & Struct;
        readonly isStakingElectionFailed: boolean;
        readonly isChilled: boolean;
        readonly asChilled: {
            readonly stash: AccountId32;
        } & Struct;
        readonly isPayoutStarted: boolean;
        readonly asPayoutStarted: {
            readonly eraIndex: u32;
            readonly validatorStash: AccountId32;
            readonly page: u32;
            readonly next: Option<u32>;
        } & Struct;
        readonly isValidatorPrefsSet: boolean;
        readonly asValidatorPrefsSet: {
            readonly stash: AccountId32;
            readonly prefs: PalletStakingValidatorPrefs;
        } & Struct;
        readonly isSnapshotVotersSizeExceeded: boolean;
        readonly asSnapshotVotersSizeExceeded: {
            readonly size_: u32;
        } & Struct;
        readonly isSnapshotTargetsSizeExceeded: boolean;
        readonly asSnapshotTargetsSizeExceeded: {
            readonly size_: u32;
        } & Struct;
        readonly isForceEra: boolean;
        readonly asForceEra: {
            readonly mode: PalletStakingForcing;
        } & Struct;
        readonly isControllerBatchDeprecated: boolean;
        readonly asControllerBatchDeprecated: {
            readonly failures: u32;
        } & Struct;
        readonly isCurrencyMigrated: boolean;
        readonly asCurrencyMigrated: {
            readonly stash: AccountId32;
            readonly forceWithdraw: u128;
        } & Struct;
        readonly type:
            | 'EraPaid'
            | 'Rewarded'
            | 'Slashed'
            | 'SlashReported'
            | 'OldSlashingReportDiscarded'
            | 'StakersElected'
            | 'Bonded'
            | 'Unbonded'
            | 'Withdrawn'
            | 'Kicked'
            | 'StakingElectionFailed'
            | 'Chilled'
            | 'PayoutStarted'
            | 'ValidatorPrefsSet'
            | 'SnapshotVotersSizeExceeded'
            | 'SnapshotTargetsSizeExceeded'
            | 'ForceEra'
            | 'ControllerBatchDeprecated'
            | 'CurrencyMigrated';
    }

    /** @name PalletStakingRewardDestination (41) */
    interface PalletStakingRewardDestination extends Enum {
        readonly isStaked: boolean;
        readonly isStash: boolean;
        readonly isController: boolean;
        readonly isAccount: boolean;
        readonly asAccount: AccountId32;
        readonly isNone: boolean;
        readonly type: 'Staked' | 'Stash' | 'Controller' | 'Account' | 'None';
    }

    /** @name PalletStakingValidatorPrefs (44) */
    interface PalletStakingValidatorPrefs extends Struct {
        readonly commission: Compact<Perbill>;
        readonly blocked: bool;
    }

    /** @name PalletStakingForcing (46) */
    interface PalletStakingForcing extends Enum {
        readonly isNotForcing: boolean;
        readonly isForceNew: boolean;
        readonly isForceNone: boolean;
        readonly isForceAlways: boolean;
        readonly type: 'NotForcing' | 'ForceNew' | 'ForceNone' | 'ForceAlways';
    }

    /** @name PalletOffencesEvent (47) */
    interface PalletOffencesEvent extends Enum {
        readonly isOffence: boolean;
        readonly asOffence: {
            readonly kind: U8aFixed;
            readonly timeslot: Bytes;
        } & Struct;
        readonly type: 'Offence';
    }

    /** @name PalletSessionEvent (49) */
    interface PalletSessionEvent extends Enum {
        readonly isNewSession: boolean;
        readonly asNewSession: {
            readonly sessionIndex: u32;
        } & Struct;
        readonly isNewQueued: boolean;
        readonly isValidatorDisabled: boolean;
        readonly asValidatorDisabled: {
            readonly validator: AccountId32;
        } & Struct;
        readonly isValidatorReenabled: boolean;
        readonly asValidatorReenabled: {
            readonly validator: AccountId32;
        } & Struct;
        readonly type: 'NewSession' | 'NewQueued' | 'ValidatorDisabled' | 'ValidatorReenabled';
    }

    /** @name PalletGrandpaEvent (50) */
    interface PalletGrandpaEvent extends Enum {
        readonly isNewAuthorities: boolean;
        readonly asNewAuthorities: {
            readonly authoritySet: Vec<ITuple<[SpConsensusGrandpaAppPublic, u64]>>;
        } & Struct;
        readonly isPaused: boolean;
        readonly isResumed: boolean;
        readonly type: 'NewAuthorities' | 'Paused' | 'Resumed';
    }

    /** @name SpConsensusGrandpaAppPublic (53) */
    interface SpConsensusGrandpaAppPublic extends U8aFixed {}

    /** @name PalletImOnlineEvent (54) */
    interface PalletImOnlineEvent extends Enum {
        readonly isHeartbeatReceived: boolean;
        readonly asHeartbeatReceived: {
            readonly authorityId: PalletImOnlineSr25519AppSr25519Public;
        } & Struct;
        readonly isAllGood: boolean;
        readonly isSomeOffline: boolean;
        readonly asSomeOffline: {
            readonly offline: Vec<ITuple<[AccountId32, SpStakingExposure]>>;
        } & Struct;
        readonly type: 'HeartbeatReceived' | 'AllGood' | 'SomeOffline';
    }

    /** @name PalletImOnlineSr25519AppSr25519Public (55) */
    interface PalletImOnlineSr25519AppSr25519Public extends U8aFixed {}

    /** @name SpStakingExposure (58) */
    interface SpStakingExposure extends Struct {
        readonly total: Compact<u128>;
        readonly own: Compact<u128>;
        readonly others: Vec<SpStakingIndividualExposure>;
    }

    /** @name SpStakingIndividualExposure (61) */
    interface SpStakingIndividualExposure extends Struct {
        readonly who: AccountId32;
        readonly value: Compact<u128>;
    }

    /** @name PalletBagsListEvent (62) */
    interface PalletBagsListEvent extends Enum {
        readonly isRebagged: boolean;
        readonly asRebagged: {
            readonly who: AccountId32;
            readonly from: u64;
            readonly to: u64;
        } & Struct;
        readonly isScoreUpdated: boolean;
        readonly asScoreUpdated: {
            readonly who: AccountId32;
            readonly newScore: u64;
        } & Struct;
        readonly type: 'Rebagged' | 'ScoreUpdated';
    }

    /** @name PalletSessionHistoricalPalletEvent (63) */
    interface PalletSessionHistoricalPalletEvent extends Enum {
        readonly isRootStored: boolean;
        readonly asRootStored: {
            readonly index: u32;
        } & Struct;
        readonly isRootsPruned: boolean;
        readonly asRootsPruned: {
            readonly upTo: u32;
        } & Struct;
        readonly type: 'RootStored' | 'RootsPruned';
    }

    /** @name PalletTransactionPaymentEvent (64) */
    interface PalletTransactionPaymentEvent extends Enum {
        readonly isTransactionFeePaid: boolean;
        readonly asTransactionFeePaid: {
            readonly who: AccountId32;
            readonly actualFee: u128;
            readonly tip: u128;
        } & Struct;
        readonly type: 'TransactionFeePaid';
    }

    /** @name PalletSudoEvent (65) */
    interface PalletSudoEvent extends Enum {
        readonly isSudid: boolean;
        readonly asSudid: {
            readonly sudoResult: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly isKeyChanged: boolean;
        readonly asKeyChanged: {
            readonly old: Option<AccountId32>;
            readonly new_: AccountId32;
        } & Struct;
        readonly isKeyRemoved: boolean;
        readonly isSudoAsDone: boolean;
        readonly asSudoAsDone: {
            readonly sudoResult: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly type: 'Sudid' | 'KeyChanged' | 'KeyRemoved' | 'SudoAsDone';
    }

    /** @name PalletUtilityEvent (69) */
    interface PalletUtilityEvent extends Enum {
        readonly isBatchInterrupted: boolean;
        readonly asBatchInterrupted: {
            readonly index: u32;
            readonly error: SpRuntimeDispatchError;
        } & Struct;
        readonly isBatchCompleted: boolean;
        readonly isBatchCompletedWithErrors: boolean;
        readonly isItemCompleted: boolean;
        readonly isItemFailed: boolean;
        readonly asItemFailed: {
            readonly error: SpRuntimeDispatchError;
        } & Struct;
        readonly isDispatchedAs: boolean;
        readonly asDispatchedAs: {
            readonly result: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly isIfElseMainSuccess: boolean;
        readonly isIfElseFallbackCalled: boolean;
        readonly asIfElseFallbackCalled: {
            readonly mainError: SpRuntimeDispatchError;
        } & Struct;
        readonly type:
            | 'BatchInterrupted'
            | 'BatchCompleted'
            | 'BatchCompletedWithErrors'
            | 'ItemCompleted'
            | 'ItemFailed'
            | 'DispatchedAs'
            | 'IfElseMainSuccess'
            | 'IfElseFallbackCalled';
    }

    /** @name PalletProxyEvent (70) */
    interface PalletProxyEvent extends Enum {
        readonly isProxyExecuted: boolean;
        readonly asProxyExecuted: {
            readonly result: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly isPureCreated: boolean;
        readonly asPureCreated: {
            readonly pure: AccountId32;
            readonly who: AccountId32;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly disambiguationIndex: u16;
            readonly at: u32;
            readonly extrinsicIndex: u32;
        } & Struct;
        readonly isPureKilled: boolean;
        readonly asPureKilled: {
            readonly pure: AccountId32;
            readonly spawner: AccountId32;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly disambiguationIndex: u16;
        } & Struct;
        readonly isAnnounced: boolean;
        readonly asAnnounced: {
            readonly real: AccountId32;
            readonly proxy: AccountId32;
            readonly callHash: H256;
        } & Struct;
        readonly isProxyAdded: boolean;
        readonly asProxyAdded: {
            readonly delegator: AccountId32;
            readonly delegatee: AccountId32;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly delay: u32;
        } & Struct;
        readonly isProxyRemoved: boolean;
        readonly asProxyRemoved: {
            readonly delegator: AccountId32;
            readonly delegatee: AccountId32;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly delay: u32;
        } & Struct;
        readonly isDepositPoked: boolean;
        readonly asDepositPoked: {
            readonly who: AccountId32;
            readonly kind: PalletProxyDepositKind;
            readonly oldDeposit: u128;
            readonly newDeposit: u128;
        } & Struct;
        readonly type:
            | 'ProxyExecuted'
            | 'PureCreated'
            | 'PureKilled'
            | 'Announced'
            | 'ProxyAdded'
            | 'ProxyRemoved'
            | 'DepositPoked';
    }

    /** @name Creditcoin3RuntimeProxyFilter (71) */
    interface Creditcoin3RuntimeProxyFilter extends Enum {
        readonly isAll: boolean;
        readonly isNonTransfer: boolean;
        readonly isStaking: boolean;
        readonly isTimelock: boolean;
        readonly isEmergency: boolean;
        readonly type: 'All' | 'NonTransfer' | 'Staking' | 'Timelock' | 'Emergency';
    }

    /** @name PalletProxyDepositKind (73) */
    interface PalletProxyDepositKind extends Enum {
        readonly isProxies: boolean;
        readonly isAnnouncements: boolean;
        readonly type: 'Proxies' | 'Announcements';
    }

    /** @name PalletIdentityEvent (74) */
    interface PalletIdentityEvent extends Enum {
        readonly isIdentitySet: boolean;
        readonly asIdentitySet: {
            readonly who: AccountId32;
        } & Struct;
        readonly isIdentityCleared: boolean;
        readonly asIdentityCleared: {
            readonly who: AccountId32;
            readonly deposit: u128;
        } & Struct;
        readonly isIdentityKilled: boolean;
        readonly asIdentityKilled: {
            readonly who: AccountId32;
            readonly deposit: u128;
        } & Struct;
        readonly isJudgementRequested: boolean;
        readonly asJudgementRequested: {
            readonly who: AccountId32;
            readonly registrarIndex: u32;
        } & Struct;
        readonly isJudgementUnrequested: boolean;
        readonly asJudgementUnrequested: {
            readonly who: AccountId32;
            readonly registrarIndex: u32;
        } & Struct;
        readonly isJudgementGiven: boolean;
        readonly asJudgementGiven: {
            readonly target: AccountId32;
            readonly registrarIndex: u32;
        } & Struct;
        readonly isRegistrarAdded: boolean;
        readonly asRegistrarAdded: {
            readonly registrarIndex: u32;
        } & Struct;
        readonly isSubIdentityAdded: boolean;
        readonly asSubIdentityAdded: {
            readonly sub: AccountId32;
            readonly main: AccountId32;
            readonly deposit: u128;
        } & Struct;
        readonly isSubIdentitiesSet: boolean;
        readonly asSubIdentitiesSet: {
            readonly main: AccountId32;
            readonly numberOfSubs: u32;
            readonly newDeposit: u128;
        } & Struct;
        readonly isSubIdentityRenamed: boolean;
        readonly asSubIdentityRenamed: {
            readonly sub: AccountId32;
            readonly main: AccountId32;
        } & Struct;
        readonly isSubIdentityRemoved: boolean;
        readonly asSubIdentityRemoved: {
            readonly sub: AccountId32;
            readonly main: AccountId32;
            readonly deposit: u128;
        } & Struct;
        readonly isSubIdentityRevoked: boolean;
        readonly asSubIdentityRevoked: {
            readonly sub: AccountId32;
            readonly main: AccountId32;
            readonly deposit: u128;
        } & Struct;
        readonly isAuthorityAdded: boolean;
        readonly asAuthorityAdded: {
            readonly authority: AccountId32;
        } & Struct;
        readonly isAuthorityRemoved: boolean;
        readonly asAuthorityRemoved: {
            readonly authority: AccountId32;
        } & Struct;
        readonly isUsernameSet: boolean;
        readonly asUsernameSet: {
            readonly who: AccountId32;
            readonly username: Bytes;
        } & Struct;
        readonly isUsernameQueued: boolean;
        readonly asUsernameQueued: {
            readonly who: AccountId32;
            readonly username: Bytes;
            readonly expiration: u32;
        } & Struct;
        readonly isPreapprovalExpired: boolean;
        readonly asPreapprovalExpired: {
            readonly whose: AccountId32;
        } & Struct;
        readonly isPrimaryUsernameSet: boolean;
        readonly asPrimaryUsernameSet: {
            readonly who: AccountId32;
            readonly username: Bytes;
        } & Struct;
        readonly isDanglingUsernameRemoved: boolean;
        readonly asDanglingUsernameRemoved: {
            readonly who: AccountId32;
            readonly username: Bytes;
        } & Struct;
        readonly isUsernameUnbound: boolean;
        readonly asUsernameUnbound: {
            readonly username: Bytes;
        } & Struct;
        readonly isUsernameRemoved: boolean;
        readonly asUsernameRemoved: {
            readonly username: Bytes;
        } & Struct;
        readonly isUsernameKilled: boolean;
        readonly asUsernameKilled: {
            readonly username: Bytes;
        } & Struct;
        readonly type:
            | 'IdentitySet'
            | 'IdentityCleared'
            | 'IdentityKilled'
            | 'JudgementRequested'
            | 'JudgementUnrequested'
            | 'JudgementGiven'
            | 'RegistrarAdded'
            | 'SubIdentityAdded'
            | 'SubIdentitiesSet'
            | 'SubIdentityRenamed'
            | 'SubIdentityRemoved'
            | 'SubIdentityRevoked'
            | 'AuthorityAdded'
            | 'AuthorityRemoved'
            | 'UsernameSet'
            | 'UsernameQueued'
            | 'PreapprovalExpired'
            | 'PrimaryUsernameSet'
            | 'DanglingUsernameRemoved'
            | 'UsernameUnbound'
            | 'UsernameRemoved'
            | 'UsernameKilled';
    }

    /** @name PalletFastUnstakeEvent (76) */
    interface PalletFastUnstakeEvent extends Enum {
        readonly isUnstaked: boolean;
        readonly asUnstaked: {
            readonly stash: AccountId32;
            readonly result: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly isSlashed: boolean;
        readonly asSlashed: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isBatchChecked: boolean;
        readonly asBatchChecked: {
            readonly eras: Vec<u32>;
        } & Struct;
        readonly isBatchFinished: boolean;
        readonly asBatchFinished: {
            readonly size_: u32;
        } & Struct;
        readonly isInternalError: boolean;
        readonly type: 'Unstaked' | 'Slashed' | 'BatchChecked' | 'BatchFinished' | 'InternalError';
    }

    /** @name PalletNominationPoolsEvent (78) */
    interface PalletNominationPoolsEvent extends Enum {
        readonly isCreated: boolean;
        readonly asCreated: {
            readonly depositor: AccountId32;
            readonly poolId: u32;
        } & Struct;
        readonly isBonded: boolean;
        readonly asBonded: {
            readonly member: AccountId32;
            readonly poolId: u32;
            readonly bonded: u128;
            readonly joined: bool;
        } & Struct;
        readonly isPaidOut: boolean;
        readonly asPaidOut: {
            readonly member: AccountId32;
            readonly poolId: u32;
            readonly payout: u128;
        } & Struct;
        readonly isUnbonded: boolean;
        readonly asUnbonded: {
            readonly member: AccountId32;
            readonly poolId: u32;
            readonly balance: u128;
            readonly points: u128;
            readonly era: u32;
        } & Struct;
        readonly isWithdrawn: boolean;
        readonly asWithdrawn: {
            readonly member: AccountId32;
            readonly poolId: u32;
            readonly balance: u128;
            readonly points: u128;
        } & Struct;
        readonly isDestroyed: boolean;
        readonly asDestroyed: {
            readonly poolId: u32;
        } & Struct;
        readonly isStateChanged: boolean;
        readonly asStateChanged: {
            readonly poolId: u32;
            readonly newState: PalletNominationPoolsPoolState;
        } & Struct;
        readonly isMemberRemoved: boolean;
        readonly asMemberRemoved: {
            readonly poolId: u32;
            readonly member: AccountId32;
            readonly releasedBalance: u128;
        } & Struct;
        readonly isRolesUpdated: boolean;
        readonly asRolesUpdated: {
            readonly root: Option<AccountId32>;
            readonly bouncer: Option<AccountId32>;
            readonly nominator: Option<AccountId32>;
        } & Struct;
        readonly isPoolSlashed: boolean;
        readonly asPoolSlashed: {
            readonly poolId: u32;
            readonly balance: u128;
        } & Struct;
        readonly isUnbondingPoolSlashed: boolean;
        readonly asUnbondingPoolSlashed: {
            readonly poolId: u32;
            readonly era: u32;
            readonly balance: u128;
        } & Struct;
        readonly isPoolCommissionUpdated: boolean;
        readonly asPoolCommissionUpdated: {
            readonly poolId: u32;
            readonly current: Option<ITuple<[Perbill, AccountId32]>>;
        } & Struct;
        readonly isPoolMaxCommissionUpdated: boolean;
        readonly asPoolMaxCommissionUpdated: {
            readonly poolId: u32;
            readonly maxCommission: Perbill;
        } & Struct;
        readonly isPoolCommissionChangeRateUpdated: boolean;
        readonly asPoolCommissionChangeRateUpdated: {
            readonly poolId: u32;
            readonly changeRate: PalletNominationPoolsCommissionChangeRate;
        } & Struct;
        readonly isPoolCommissionClaimPermissionUpdated: boolean;
        readonly asPoolCommissionClaimPermissionUpdated: {
            readonly poolId: u32;
            readonly permission: Option<PalletNominationPoolsCommissionClaimPermission>;
        } & Struct;
        readonly isPoolCommissionClaimed: boolean;
        readonly asPoolCommissionClaimed: {
            readonly poolId: u32;
            readonly commission: u128;
        } & Struct;
        readonly isMinBalanceDeficitAdjusted: boolean;
        readonly asMinBalanceDeficitAdjusted: {
            readonly poolId: u32;
            readonly amount: u128;
        } & Struct;
        readonly isMinBalanceExcessAdjusted: boolean;
        readonly asMinBalanceExcessAdjusted: {
            readonly poolId: u32;
            readonly amount: u128;
        } & Struct;
        readonly isMemberClaimPermissionUpdated: boolean;
        readonly asMemberClaimPermissionUpdated: {
            readonly member: AccountId32;
            readonly permission: PalletNominationPoolsClaimPermission;
        } & Struct;
        readonly isMetadataUpdated: boolean;
        readonly asMetadataUpdated: {
            readonly poolId: u32;
            readonly caller: AccountId32;
        } & Struct;
        readonly isPoolNominationMade: boolean;
        readonly asPoolNominationMade: {
            readonly poolId: u32;
            readonly caller: AccountId32;
        } & Struct;
        readonly isPoolNominatorChilled: boolean;
        readonly asPoolNominatorChilled: {
            readonly poolId: u32;
            readonly caller: AccountId32;
        } & Struct;
        readonly isGlobalParamsUpdated: boolean;
        readonly asGlobalParamsUpdated: {
            readonly minJoinBond: u128;
            readonly minCreateBond: u128;
            readonly maxPools: Option<u32>;
            readonly maxMembers: Option<u32>;
            readonly maxMembersPerPool: Option<u32>;
            readonly globalMaxCommission: Option<Perbill>;
        } & Struct;
        readonly type:
            | 'Created'
            | 'Bonded'
            | 'PaidOut'
            | 'Unbonded'
            | 'Withdrawn'
            | 'Destroyed'
            | 'StateChanged'
            | 'MemberRemoved'
            | 'RolesUpdated'
            | 'PoolSlashed'
            | 'UnbondingPoolSlashed'
            | 'PoolCommissionUpdated'
            | 'PoolMaxCommissionUpdated'
            | 'PoolCommissionChangeRateUpdated'
            | 'PoolCommissionClaimPermissionUpdated'
            | 'PoolCommissionClaimed'
            | 'MinBalanceDeficitAdjusted'
            | 'MinBalanceExcessAdjusted'
            | 'MemberClaimPermissionUpdated'
            | 'MetadataUpdated'
            | 'PoolNominationMade'
            | 'PoolNominatorChilled'
            | 'GlobalParamsUpdated';
    }

    /** @name PalletNominationPoolsPoolState (79) */
    interface PalletNominationPoolsPoolState extends Enum {
        readonly isOpen: boolean;
        readonly isBlocked: boolean;
        readonly isDestroying: boolean;
        readonly type: 'Open' | 'Blocked' | 'Destroying';
    }

    /** @name PalletNominationPoolsCommissionChangeRate (82) */
    interface PalletNominationPoolsCommissionChangeRate extends Struct {
        readonly maxIncrease: Perbill;
        readonly minDelay: u32;
    }

    /** @name PalletNominationPoolsCommissionClaimPermission (84) */
    interface PalletNominationPoolsCommissionClaimPermission extends Enum {
        readonly isPermissionless: boolean;
        readonly isAccount: boolean;
        readonly asAccount: AccountId32;
        readonly type: 'Permissionless' | 'Account';
    }

    /** @name PalletNominationPoolsClaimPermission (85) */
    interface PalletNominationPoolsClaimPermission extends Enum {
        readonly isPermissioned: boolean;
        readonly isPermissionlessCompound: boolean;
        readonly isPermissionlessWithdraw: boolean;
        readonly isPermissionlessAll: boolean;
        readonly type: 'Permissioned' | 'PermissionlessCompound' | 'PermissionlessWithdraw' | 'PermissionlessAll';
    }

    /** @name PalletEthereumEvent (87) */
    interface PalletEthereumEvent extends Enum {
        readonly isExecuted: boolean;
        readonly asExecuted: {
            readonly from: H160;
            readonly to: H160;
            readonly transactionHash: H256;
            readonly exitReason: EvmCoreErrorExitReason;
            readonly extraData: Bytes;
        } & Struct;
        readonly type: 'Executed';
    }

    /** @name EvmCoreErrorExitReason (90) */
    interface EvmCoreErrorExitReason extends Enum {
        readonly isSucceed: boolean;
        readonly asSucceed: EvmCoreErrorExitSucceed;
        readonly isError: boolean;
        readonly asError: EvmCoreErrorExitError;
        readonly isRevert: boolean;
        readonly asRevert: EvmCoreErrorExitRevert;
        readonly isFatal: boolean;
        readonly asFatal: EvmCoreErrorExitFatal;
        readonly type: 'Succeed' | 'Error' | 'Revert' | 'Fatal';
    }

    /** @name EvmCoreErrorExitSucceed (91) */
    interface EvmCoreErrorExitSucceed extends Enum {
        readonly isStopped: boolean;
        readonly isReturned: boolean;
        readonly isSuicided: boolean;
        readonly type: 'Stopped' | 'Returned' | 'Suicided';
    }

    /** @name EvmCoreErrorExitError (92) */
    interface EvmCoreErrorExitError extends Enum {
        readonly isStackUnderflow: boolean;
        readonly isStackOverflow: boolean;
        readonly isInvalidJump: boolean;
        readonly isInvalidRange: boolean;
        readonly isDesignatedInvalid: boolean;
        readonly isCallTooDeep: boolean;
        readonly isCreateCollision: boolean;
        readonly isCreateContractLimit: boolean;
        readonly isOutOfOffset: boolean;
        readonly isOutOfGas: boolean;
        readonly isOutOfFund: boolean;
        readonly isPcUnderflow: boolean;
        readonly isCreateEmpty: boolean;
        readonly isOther: boolean;
        readonly asOther: Text;
        readonly isMaxNonce: boolean;
        readonly isInvalidCode: boolean;
        readonly asInvalidCode: u8;
        readonly type:
            | 'StackUnderflow'
            | 'StackOverflow'
            | 'InvalidJump'
            | 'InvalidRange'
            | 'DesignatedInvalid'
            | 'CallTooDeep'
            | 'CreateCollision'
            | 'CreateContractLimit'
            | 'OutOfOffset'
            | 'OutOfGas'
            | 'OutOfFund'
            | 'PcUnderflow'
            | 'CreateEmpty'
            | 'Other'
            | 'MaxNonce'
            | 'InvalidCode';
    }

    /** @name EvmCoreErrorExitRevert (96) */
    interface EvmCoreErrorExitRevert extends Enum {
        readonly isReverted: boolean;
        readonly type: 'Reverted';
    }

    /** @name EvmCoreErrorExitFatal (97) */
    interface EvmCoreErrorExitFatal extends Enum {
        readonly isNotSupported: boolean;
        readonly isUnhandledInterrupt: boolean;
        readonly isCallErrorAsFatal: boolean;
        readonly asCallErrorAsFatal: EvmCoreErrorExitError;
        readonly isOther: boolean;
        readonly asOther: Text;
        readonly type: 'NotSupported' | 'UnhandledInterrupt' | 'CallErrorAsFatal' | 'Other';
    }

    /** @name PalletEvmEvent (98) */
    interface PalletEvmEvent extends Enum {
        readonly isLog: boolean;
        readonly asLog: {
            readonly log: EthereumLog;
        } & Struct;
        readonly isCreated: boolean;
        readonly asCreated: {
            readonly address: H160;
        } & Struct;
        readonly isCreatedFailed: boolean;
        readonly asCreatedFailed: {
            readonly address: H160;
        } & Struct;
        readonly isExecuted: boolean;
        readonly asExecuted: {
            readonly address: H160;
        } & Struct;
        readonly isExecutedFailed: boolean;
        readonly asExecutedFailed: {
            readonly address: H160;
        } & Struct;
        readonly type: 'Log' | 'Created' | 'CreatedFailed' | 'Executed' | 'ExecutedFailed';
    }

    /** @name EthereumLog (99) */
    interface EthereumLog extends Struct {
        readonly address: H160;
        readonly topics: Vec<H256>;
        readonly data: Bytes;
    }

    /** @name PalletBaseFeeEvent (101) */
    interface PalletBaseFeeEvent extends Enum {
        readonly isNewBaseFeePerGas: boolean;
        readonly asNewBaseFeePerGas: {
            readonly fee: U256;
        } & Struct;
        readonly isBaseFeeOverflow: boolean;
        readonly isNewElasticity: boolean;
        readonly asNewElasticity: {
            readonly elasticity: Permill;
        } & Struct;
        readonly type: 'NewBaseFeePerGas' | 'BaseFeeOverflow' | 'NewElasticity';
    }

    /** @name PalletAttestationEvent (105) */
    interface PalletAttestationEvent extends Enum {
        readonly isAttestorRegistered: boolean;
        readonly asAttestorRegistered: ITuple<[u64, AccountId32]>;
        readonly isAttestorUnregistered: boolean;
        readonly asAttestorUnregistered: ITuple<[u64, AccountId32]>;
        readonly isInvulnerableRegistered: boolean;
        readonly asInvulnerableRegistered: ITuple<[u64, AccountId32]>;
        readonly isInvulnerableUnregistered: boolean;
        readonly asInvulnerableUnregistered: ITuple<[u64, AccountId32]>;
        readonly isBlockAttested: boolean;
        readonly asBlockAttested: ITuple<[u64, u64, H256]>;
        readonly isCheckpointReached: boolean;
        readonly asCheckpointReached: ITuple<[u64, AttestorPrimitivesAttestationCheckpoint]>;
        readonly isPendingTargetSampleSizeSet: boolean;
        readonly asPendingTargetSampleSizeSet: ITuple<[u64, u32]>;
        readonly isTargetSampleSizeChanged: boolean;
        readonly asTargetSampleSizeChanged: ITuple<[u64, u32]>;
        readonly isBonded: boolean;
        readonly asBonded: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isUnbonded: boolean;
        readonly asUnbonded: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isWithdrawn: boolean;
        readonly asWithdrawn: {
            readonly stash: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isAttestorActivated: boolean;
        readonly asAttestorActivated: ITuple<[u64, AccountId32, U8aFixed]>;
        readonly isAttestorChilled: boolean;
        readonly asAttestorChilled: ITuple<[u64, AccountId32]>;
        readonly isAttestorsElected: boolean;
        readonly asAttestorsElected: {
            readonly epoch: u64;
            readonly chainKey: u64;
            readonly attestors: Vec<AccountId32>;
        } & Struct;
        readonly isMinBondRequirementUpdated: boolean;
        readonly asMinBondRequirementUpdated: ITuple<[u64, u128]>;
        readonly isAttestationIntervalChanged: boolean;
        readonly asAttestationIntervalChanged: ITuple<[u64, u64]>;
        readonly isPendingAttestationIntervalSet: boolean;
        readonly asPendingAttestationIntervalSet: ITuple<[u64, u64]>;
        readonly isCheckpointsCleared: boolean;
        readonly asCheckpointsCleared: u64;
        readonly isCheckpointIntervalChanged: boolean;
        readonly asCheckpointIntervalChanged: ITuple<[u64, u32]>;
        readonly isMaxCatchupChanged: boolean;
        readonly asMaxCatchupChanged: ITuple<[u64, u32]>;
        readonly isPendingMaxCatchupSet: boolean;
        readonly asPendingMaxCatchupSet: ITuple<[u64, u32]>;
        readonly isClearedStorageForRemovedChain: boolean;
        readonly asClearedStorageForRemovedChain: u64;
        readonly isMaxAttestorsChanged: boolean;
        readonly asMaxAttestorsChanged: ITuple<[u64, u32]>;
        readonly isAttestationChainGenesisBlockNumberSet: boolean;
        readonly asAttestationChainGenesisBlockNumberSet: ITuple<[u64, u64]>;
        readonly isChangedElectionPolicy: boolean;
        readonly asChangedElectionPolicy: ITuple<[u64, PalletAttestationAttestorElectionPolicy]>;
        readonly isAuthorizedAttestorAdded: boolean;
        readonly asAuthorizedAttestorAdded: ITuple<[u64, AccountId32]>;
        readonly isAuthorizedAttestorRemoved: boolean;
        readonly asAuthorizedAttestorRemoved: ITuple<[u64, AccountId32]>;
        readonly isForcedElection: boolean;
        readonly asForcedElection: {
            readonly chainKey: u64;
            readonly epoch: u64;
        } & Struct;
        readonly isForcedUpdatesApplied: boolean;
        readonly isRevertedAttestationChainTo: boolean;
        readonly asRevertedAttestationChainTo: {
            readonly chainKey: u64;
            readonly checkpointHeight: u64;
            readonly checkpointDigest: H256;
        } & Struct;
        readonly isForwardCheckpointPatchApplied: boolean;
        readonly asForwardCheckpointPatchApplied: {
            readonly chainKey: u64;
            readonly wipedSuffix: bool;
            readonly tipBlockNumber: u64;
        } & Struct;
        readonly isAttestorPeerKeyUpdated: boolean;
        readonly asAttestorPeerKeyUpdated: ITuple<[u64, AccountId32, U8aFixed]>;
        readonly isPeerRegistrationRequiredChanged: boolean;
        readonly asPeerRegistrationRequiredChanged: ITuple<[u64, bool]>;
        readonly type:
            | 'AttestorRegistered'
            | 'AttestorUnregistered'
            | 'InvulnerableRegistered'
            | 'InvulnerableUnregistered'
            | 'BlockAttested'
            | 'CheckpointReached'
            | 'PendingTargetSampleSizeSet'
            | 'TargetSampleSizeChanged'
            | 'Bonded'
            | 'Unbonded'
            | 'Withdrawn'
            | 'AttestorActivated'
            | 'AttestorChilled'
            | 'AttestorsElected'
            | 'MinBondRequirementUpdated'
            | 'AttestationIntervalChanged'
            | 'PendingAttestationIntervalSet'
            | 'CheckpointsCleared'
            | 'CheckpointIntervalChanged'
            | 'MaxCatchupChanged'
            | 'PendingMaxCatchupSet'
            | 'ClearedStorageForRemovedChain'
            | 'MaxAttestorsChanged'
            | 'AttestationChainGenesisBlockNumberSet'
            | 'ChangedElectionPolicy'
            | 'AuthorizedAttestorAdded'
            | 'AuthorizedAttestorRemoved'
            | 'ForcedElection'
            | 'ForcedUpdatesApplied'
            | 'RevertedAttestationChainTo'
            | 'ForwardCheckpointPatchApplied'
            | 'AttestorPeerKeyUpdated'
            | 'PeerRegistrationRequiredChanged';
    }

    /** @name AttestorPrimitivesAttestationCheckpoint (106) */
    interface AttestorPrimitivesAttestationCheckpoint extends Struct {
        readonly blockNumber: u64;
        readonly digest: H256;
    }

    /** @name PalletAttestationAttestorElectionPolicy (109) */
    interface PalletAttestationAttestorElectionPolicy extends Enum {
        readonly isOpenToAny: boolean;
        readonly isAuthorizedOnly: boolean;
        readonly isDeniedToAll: boolean;
        readonly type: 'OpenToAny' | 'AuthorizedOnly' | 'DeniedToAll';
    }

    /** @name PalletSupportedChainsEvent (110) */
    interface PalletSupportedChainsEvent extends Enum {
        readonly isChainRegistered: boolean;
        readonly asChainRegistered: {
            readonly chainKey: u64;
            readonly chainId: u64;
            readonly chainName: Bytes;
            readonly chainEncoding: AttestorPrimitivesChainEncodingVersion;
            readonly maturityStrategy: Text;
        } & Struct;
        readonly isChainRemoved: boolean;
        readonly asChainRemoved: {
            readonly chainKey: u64;
            readonly chainId: u64;
            readonly chainName: Bytes;
            readonly chainEncoding: AttestorPrimitivesChainEncodingVersion;
            readonly maturityStrategy: Text;
        } & Struct;
        readonly isMaturityStrategySet: boolean;
        readonly asMaturityStrategySet: {
            readonly chainKey: u64;
            readonly chainId: u64;
            readonly maturityStrategy: Text;
        } & Struct;
        readonly isChainNameSet: boolean;
        readonly asChainNameSet: {
            readonly chainKey: u64;
            readonly chainId: u64;
            readonly oldChainName: Bytes;
            readonly chainName: Bytes;
        } & Struct;
        readonly type: 'ChainRegistered' | 'ChainRemoved' | 'MaturityStrategySet' | 'ChainNameSet';
    }

    /** @name AttestorPrimitivesChainEncodingVersion (111) */
    interface AttestorPrimitivesChainEncodingVersion extends Enum {
        readonly isV1: boolean;
        readonly type: 'V1';
    }

    /** @name PalletRandomnessEvent (112) */
    interface PalletRandomnessEvent extends Enum {
        readonly isStoreRandomnessForEpoch: boolean;
        readonly asStoreRandomnessForEpoch: {
            readonly epochIndex: u64;
            readonly randomness: U8aFixed;
        } & Struct;
        readonly type: 'StoreRandomnessForEpoch';
    }

    /** @name PalletMembershipEvent (113) */
    interface PalletMembershipEvent extends Enum {
        readonly isMemberAdded: boolean;
        readonly isMemberRemoved: boolean;
        readonly isMembersSwapped: boolean;
        readonly isMembersReset: boolean;
        readonly isKeyChanged: boolean;
        readonly isDummy: boolean;
        readonly type: 'MemberAdded' | 'MemberRemoved' | 'MembersSwapped' | 'MembersReset' | 'KeyChanged' | 'Dummy';
    }

    /** @name PalletMigrationsEvent (114) */
    interface PalletMigrationsEvent extends Enum {
        readonly isUpgradeStarted: boolean;
        readonly asUpgradeStarted: {
            readonly migrations: u32;
        } & Struct;
        readonly isUpgradeCompleted: boolean;
        readonly isUpgradeFailed: boolean;
        readonly isMigrationSkipped: boolean;
        readonly asMigrationSkipped: {
            readonly index: u32;
        } & Struct;
        readonly isMigrationAdvanced: boolean;
        readonly asMigrationAdvanced: {
            readonly index: u32;
            readonly took: u32;
        } & Struct;
        readonly isMigrationCompleted: boolean;
        readonly asMigrationCompleted: {
            readonly index: u32;
            readonly took: u32;
        } & Struct;
        readonly isMigrationFailed: boolean;
        readonly asMigrationFailed: {
            readonly index: u32;
            readonly took: u32;
        } & Struct;
        readonly isHistoricCleared: boolean;
        readonly asHistoricCleared: {
            readonly nextCursor: Option<Bytes>;
        } & Struct;
        readonly type:
            | 'UpgradeStarted'
            | 'UpgradeCompleted'
            | 'UpgradeFailed'
            | 'MigrationSkipped'
            | 'MigrationAdvanced'
            | 'MigrationCompleted'
            | 'MigrationFailed'
            | 'HistoricCleared';
    }

    /** @name PalletMultisigEvent (116) */
    interface PalletMultisigEvent extends Enum {
        readonly isNewMultisig: boolean;
        readonly asNewMultisig: {
            readonly approving: AccountId32;
            readonly multisig: AccountId32;
            readonly callHash: U8aFixed;
        } & Struct;
        readonly isMultisigApproval: boolean;
        readonly asMultisigApproval: {
            readonly approving: AccountId32;
            readonly timepoint: PalletMultisigTimepoint;
            readonly multisig: AccountId32;
            readonly callHash: U8aFixed;
        } & Struct;
        readonly isMultisigExecuted: boolean;
        readonly asMultisigExecuted: {
            readonly approving: AccountId32;
            readonly timepoint: PalletMultisigTimepoint;
            readonly multisig: AccountId32;
            readonly callHash: U8aFixed;
            readonly result: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly isMultisigCancelled: boolean;
        readonly asMultisigCancelled: {
            readonly cancelling: AccountId32;
            readonly timepoint: PalletMultisigTimepoint;
            readonly multisig: AccountId32;
            readonly callHash: U8aFixed;
        } & Struct;
        readonly isDepositPoked: boolean;
        readonly asDepositPoked: {
            readonly who: AccountId32;
            readonly callHash: U8aFixed;
            readonly oldDeposit: u128;
            readonly newDeposit: u128;
        } & Struct;
        readonly type: 'NewMultisig' | 'MultisigApproval' | 'MultisigExecuted' | 'MultisigCancelled' | 'DepositPoked';
    }

    /** @name PalletMultisigTimepoint (117) */
    interface PalletMultisigTimepoint extends Struct {
        readonly height: u32;
        readonly index: u32;
    }

    /** @name PalletSafeModeEvent (118) */
    interface PalletSafeModeEvent extends Enum {
        readonly isEntered: boolean;
        readonly asEntered: {
            readonly until: u32;
        } & Struct;
        readonly isExtended: boolean;
        readonly asExtended: {
            readonly until: u32;
        } & Struct;
        readonly isExited: boolean;
        readonly asExited: {
            readonly reason: PalletSafeModeExitReason;
        } & Struct;
        readonly isDepositPlaced: boolean;
        readonly asDepositPlaced: {
            readonly account: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isDepositReleased: boolean;
        readonly asDepositReleased: {
            readonly account: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isDepositSlashed: boolean;
        readonly asDepositSlashed: {
            readonly account: AccountId32;
            readonly amount: u128;
        } & Struct;
        readonly isCannotDeposit: boolean;
        readonly isCannotRelease: boolean;
        readonly type:
            | 'Entered'
            | 'Extended'
            | 'Exited'
            | 'DepositPlaced'
            | 'DepositReleased'
            | 'DepositSlashed'
            | 'CannotDeposit'
            | 'CannotRelease';
    }

    /** @name PalletSafeModeExitReason (119) */
    interface PalletSafeModeExitReason extends Enum {
        readonly isTimeout: boolean;
        readonly isForce: boolean;
        readonly type: 'Timeout' | 'Force';
    }

    /** @name PalletTxPauseEvent (120) */
    interface PalletTxPauseEvent extends Enum {
        readonly isCallPaused: boolean;
        readonly asCallPaused: {
            readonly fullName: ITuple<[Bytes, Bytes]>;
        } & Struct;
        readonly isCallUnpaused: boolean;
        readonly asCallUnpaused: {
            readonly fullName: ITuple<[Bytes, Bytes]>;
        } & Struct;
        readonly type: 'CallPaused' | 'CallUnpaused';
    }

    /** @name PalletPreimageEvent (124) */
    interface PalletPreimageEvent extends Enum {
        readonly isNoted: boolean;
        readonly asNoted: {
            readonly hash_: H256;
        } & Struct;
        readonly isRequested: boolean;
        readonly asRequested: {
            readonly hash_: H256;
        } & Struct;
        readonly isCleared: boolean;
        readonly asCleared: {
            readonly hash_: H256;
        } & Struct;
        readonly type: 'Noted' | 'Requested' | 'Cleared';
    }

    /** @name PalletSchedulerEvent (125) */
    interface PalletSchedulerEvent extends Enum {
        readonly isScheduled: boolean;
        readonly asScheduled: {
            readonly when: u32;
            readonly index: u32;
        } & Struct;
        readonly isCanceled: boolean;
        readonly asCanceled: {
            readonly when: u32;
            readonly index: u32;
        } & Struct;
        readonly isDispatched: boolean;
        readonly asDispatched: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
            readonly result: Result<Null, SpRuntimeDispatchError>;
        } & Struct;
        readonly isRetrySet: boolean;
        readonly asRetrySet: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
            readonly period: u32;
            readonly retries: u8;
        } & Struct;
        readonly isRetryCancelled: boolean;
        readonly asRetryCancelled: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
        } & Struct;
        readonly isCallUnavailable: boolean;
        readonly asCallUnavailable: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
        } & Struct;
        readonly isPeriodicFailed: boolean;
        readonly asPeriodicFailed: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
        } & Struct;
        readonly isRetryFailed: boolean;
        readonly asRetryFailed: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
        } & Struct;
        readonly isPermanentlyOverweight: boolean;
        readonly asPermanentlyOverweight: {
            readonly task: ITuple<[u32, u32]>;
            readonly id: Option<U8aFixed>;
        } & Struct;
        readonly isAgendaIncomplete: boolean;
        readonly asAgendaIncomplete: {
            readonly when: u32;
        } & Struct;
        readonly type:
            | 'Scheduled'
            | 'Canceled'
            | 'Dispatched'
            | 'RetrySet'
            | 'RetryCancelled'
            | 'CallUnavailable'
            | 'PeriodicFailed'
            | 'RetryFailed'
            | 'PermanentlyOverweight'
            | 'AgendaIncomplete';
    }

    /** @name FrameSystemPhase (128) */
    interface FrameSystemPhase extends Enum {
        readonly isApplyExtrinsic: boolean;
        readonly asApplyExtrinsic: u32;
        readonly isFinalization: boolean;
        readonly isInitialization: boolean;
        readonly type: 'ApplyExtrinsic' | 'Finalization' | 'Initialization';
    }

    /** @name FrameSystemLastRuntimeUpgradeInfo (130) */
    interface FrameSystemLastRuntimeUpgradeInfo extends Struct {
        readonly specVersion: Compact<u32>;
        readonly specName: Text;
    }

    /** @name FrameSystemCodeUpgradeAuthorization (132) */
    interface FrameSystemCodeUpgradeAuthorization extends Struct {
        readonly codeHash: H256;
        readonly checkVersion: bool;
    }

    /** @name FrameSystemCall (133) */
    interface FrameSystemCall extends Enum {
        readonly isRemark: boolean;
        readonly asRemark: {
            readonly remark: Bytes;
        } & Struct;
        readonly isSetHeapPages: boolean;
        readonly asSetHeapPages: {
            readonly pages: u64;
        } & Struct;
        readonly isSetCode: boolean;
        readonly asSetCode: {
            readonly code: Bytes;
        } & Struct;
        readonly isSetCodeWithoutChecks: boolean;
        readonly asSetCodeWithoutChecks: {
            readonly code: Bytes;
        } & Struct;
        readonly isSetStorage: boolean;
        readonly asSetStorage: {
            readonly items: Vec<ITuple<[Bytes, Bytes]>>;
        } & Struct;
        readonly isKillStorage: boolean;
        readonly asKillStorage: {
            readonly keys_: Vec<Bytes>;
        } & Struct;
        readonly isKillPrefix: boolean;
        readonly asKillPrefix: {
            readonly prefix: Bytes;
            readonly subkeys: u32;
        } & Struct;
        readonly isRemarkWithEvent: boolean;
        readonly asRemarkWithEvent: {
            readonly remark: Bytes;
        } & Struct;
        readonly isAuthorizeUpgrade: boolean;
        readonly asAuthorizeUpgrade: {
            readonly codeHash: H256;
        } & Struct;
        readonly isAuthorizeUpgradeWithoutChecks: boolean;
        readonly asAuthorizeUpgradeWithoutChecks: {
            readonly codeHash: H256;
        } & Struct;
        readonly isApplyAuthorizedUpgrade: boolean;
        readonly asApplyAuthorizedUpgrade: {
            readonly code: Bytes;
        } & Struct;
        readonly type:
            | 'Remark'
            | 'SetHeapPages'
            | 'SetCode'
            | 'SetCodeWithoutChecks'
            | 'SetStorage'
            | 'KillStorage'
            | 'KillPrefix'
            | 'RemarkWithEvent'
            | 'AuthorizeUpgrade'
            | 'AuthorizeUpgradeWithoutChecks'
            | 'ApplyAuthorizedUpgrade';
    }

    /** @name FrameSystemLimitsBlockWeights (137) */
    interface FrameSystemLimitsBlockWeights extends Struct {
        readonly baseBlock: SpWeightsWeightV2Weight;
        readonly maxBlock: SpWeightsWeightV2Weight;
        readonly perClass: FrameSupportDispatchPerDispatchClassWeightsPerClass;
    }

    /** @name FrameSupportDispatchPerDispatchClassWeightsPerClass (138) */
    interface FrameSupportDispatchPerDispatchClassWeightsPerClass extends Struct {
        readonly normal: FrameSystemLimitsWeightsPerClass;
        readonly operational: FrameSystemLimitsWeightsPerClass;
        readonly mandatory: FrameSystemLimitsWeightsPerClass;
    }

    /** @name FrameSystemLimitsWeightsPerClass (139) */
    interface FrameSystemLimitsWeightsPerClass extends Struct {
        readonly baseExtrinsic: SpWeightsWeightV2Weight;
        readonly maxExtrinsic: Option<SpWeightsWeightV2Weight>;
        readonly maxTotal: Option<SpWeightsWeightV2Weight>;
        readonly reserved: Option<SpWeightsWeightV2Weight>;
    }

    /** @name FrameSystemLimitsBlockLength (141) */
    interface FrameSystemLimitsBlockLength extends Struct {
        readonly max: FrameSupportDispatchPerDispatchClassU32;
    }

    /** @name FrameSupportDispatchPerDispatchClassU32 (142) */
    interface FrameSupportDispatchPerDispatchClassU32 extends Struct {
        readonly normal: u32;
        readonly operational: u32;
        readonly mandatory: u32;
    }

    /** @name SpWeightsRuntimeDbWeight (143) */
    interface SpWeightsRuntimeDbWeight extends Struct {
        readonly read: u64;
        readonly write: u64;
    }

    /** @name SpVersionRuntimeVersion (144) */
    interface SpVersionRuntimeVersion extends Struct {
        readonly specName: Text;
        readonly implName: Text;
        readonly authoringVersion: u32;
        readonly specVersion: u32;
        readonly implVersion: u32;
        readonly apis: Vec<ITuple<[U8aFixed, u32]>>;
        readonly transactionVersion: u32;
        readonly systemVersion: u8;
    }

    /** @name FrameSystemError (149) */
    interface FrameSystemError extends Enum {
        readonly isInvalidSpecName: boolean;
        readonly isSpecVersionNeedsToIncrease: boolean;
        readonly isFailedToExtractRuntimeVersion: boolean;
        readonly isNonDefaultComposite: boolean;
        readonly isNonZeroRefCount: boolean;
        readonly isCallFiltered: boolean;
        readonly isMultiBlockMigrationsOngoing: boolean;
        readonly isNothingAuthorized: boolean;
        readonly isUnauthorized: boolean;
        readonly type:
            | 'InvalidSpecName'
            | 'SpecVersionNeedsToIncrease'
            | 'FailedToExtractRuntimeVersion'
            | 'NonDefaultComposite'
            | 'NonZeroRefCount'
            | 'CallFiltered'
            | 'MultiBlockMigrationsOngoing'
            | 'NothingAuthorized'
            | 'Unauthorized';
    }

    /** @name SpConsensusBabeAppPublic (152) */
    interface SpConsensusBabeAppPublic extends U8aFixed {}

    /** @name SpConsensusBabeDigestsNextConfigDescriptor (155) */
    interface SpConsensusBabeDigestsNextConfigDescriptor extends Enum {
        readonly isV1: boolean;
        readonly asV1: {
            readonly c: ITuple<[u64, u64]>;
            readonly allowedSlots: SpConsensusBabeAllowedSlots;
        } & Struct;
        readonly type: 'V1';
    }

    /** @name SpConsensusBabeAllowedSlots (157) */
    interface SpConsensusBabeAllowedSlots extends Enum {
        readonly isPrimarySlots: boolean;
        readonly isPrimaryAndSecondaryPlainSlots: boolean;
        readonly isPrimaryAndSecondaryVRFSlots: boolean;
        readonly type: 'PrimarySlots' | 'PrimaryAndSecondaryPlainSlots' | 'PrimaryAndSecondaryVRFSlots';
    }

    /** @name SpConsensusBabeDigestsPreDigest (161) */
    interface SpConsensusBabeDigestsPreDigest extends Enum {
        readonly isPrimary: boolean;
        readonly asPrimary: SpConsensusBabeDigestsPrimaryPreDigest;
        readonly isSecondaryPlain: boolean;
        readonly asSecondaryPlain: SpConsensusBabeDigestsSecondaryPlainPreDigest;
        readonly isSecondaryVRF: boolean;
        readonly asSecondaryVRF: SpConsensusBabeDigestsSecondaryVRFPreDigest;
        readonly type: 'Primary' | 'SecondaryPlain' | 'SecondaryVRF';
    }

    /** @name SpConsensusBabeDigestsPrimaryPreDigest (162) */
    interface SpConsensusBabeDigestsPrimaryPreDigest extends Struct {
        readonly authorityIndex: u32;
        readonly slot: u64;
        readonly vrfSignature: SpCoreSr25519VrfVrfSignature;
    }

    /** @name SpCoreSr25519VrfVrfSignature (163) */
    interface SpCoreSr25519VrfVrfSignature extends Struct {
        readonly preOutput: U8aFixed;
        readonly proof: U8aFixed;
    }

    /** @name SpConsensusBabeDigestsSecondaryPlainPreDigest (165) */
    interface SpConsensusBabeDigestsSecondaryPlainPreDigest extends Struct {
        readonly authorityIndex: u32;
        readonly slot: u64;
    }

    /** @name SpConsensusBabeDigestsSecondaryVRFPreDigest (166) */
    interface SpConsensusBabeDigestsSecondaryVRFPreDigest extends Struct {
        readonly authorityIndex: u32;
        readonly slot: u64;
        readonly vrfSignature: SpCoreSr25519VrfVrfSignature;
    }

    /** @name SpConsensusBabeBabeEpochConfiguration (167) */
    interface SpConsensusBabeBabeEpochConfiguration extends Struct {
        readonly c: ITuple<[u64, u64]>;
        readonly allowedSlots: SpConsensusBabeAllowedSlots;
    }

    /** @name PalletBabeCall (171) */
    interface PalletBabeCall extends Enum {
        readonly isReportEquivocation: boolean;
        readonly asReportEquivocation: {
            readonly equivocationProof: SpConsensusSlotsEquivocationProof;
            readonly keyOwnerProof: SpSessionMembershipProof;
        } & Struct;
        readonly isReportEquivocationUnsigned: boolean;
        readonly asReportEquivocationUnsigned: {
            readonly equivocationProof: SpConsensusSlotsEquivocationProof;
            readonly keyOwnerProof: SpSessionMembershipProof;
        } & Struct;
        readonly isPlanConfigChange: boolean;
        readonly asPlanConfigChange: {
            readonly config: SpConsensusBabeDigestsNextConfigDescriptor;
        } & Struct;
        readonly type: 'ReportEquivocation' | 'ReportEquivocationUnsigned' | 'PlanConfigChange';
    }

    /** @name SpConsensusSlotsEquivocationProof (172) */
    interface SpConsensusSlotsEquivocationProof extends Struct {
        readonly offender: SpConsensusBabeAppPublic;
        readonly slot: u64;
        readonly firstHeader: SpRuntimeHeader;
        readonly secondHeader: SpRuntimeHeader;
    }

    /** @name SpRuntimeHeader (173) */
    interface SpRuntimeHeader extends Struct {
        readonly parentHash: H256;
        readonly number: Compact<u32>;
        readonly stateRoot: H256;
        readonly extrinsicsRoot: H256;
        readonly digest: SpRuntimeDigest;
    }

    /** @name SpSessionMembershipProof (174) */
    interface SpSessionMembershipProof extends Struct {
        readonly session: u32;
        readonly trieNodes: Vec<Bytes>;
        readonly validatorCount: u32;
    }

    /** @name PalletBabeError (175) */
    interface PalletBabeError extends Enum {
        readonly isInvalidEquivocationProof: boolean;
        readonly isInvalidKeyOwnershipProof: boolean;
        readonly isDuplicateOffenceReport: boolean;
        readonly isInvalidConfiguration: boolean;
        readonly type:
            'InvalidEquivocationProof' | 'InvalidKeyOwnershipProof' | 'DuplicateOffenceReport' | 'InvalidConfiguration';
    }

    /** @name PalletTimestampCall (176) */
    interface PalletTimestampCall extends Enum {
        readonly isSet: boolean;
        readonly asSet: {
            readonly now: Compact<u64>;
        } & Struct;
        readonly type: 'Set';
    }

    /** @name PalletBalancesBalanceLock (178) */
    interface PalletBalancesBalanceLock extends Struct {
        readonly id: U8aFixed;
        readonly amount: u128;
        readonly reasons: PalletBalancesReasons;
    }

    /** @name PalletBalancesReasons (179) */
    interface PalletBalancesReasons extends Enum {
        readonly isFee: boolean;
        readonly isMisc: boolean;
        readonly isAll: boolean;
        readonly type: 'Fee' | 'Misc' | 'All';
    }

    /** @name PalletBalancesReserveData (182) */
    interface PalletBalancesReserveData extends Struct {
        readonly id: U8aFixed;
        readonly amount: u128;
    }

    /** @name FrameSupportTokensMiscIdAmountRuntimeHoldReason (185) */
    interface FrameSupportTokensMiscIdAmountRuntimeHoldReason extends Struct {
        readonly id: Creditcoin3RuntimeRuntimeHoldReason;
        readonly amount: u128;
    }

    /** @name FrameSupportTokensMiscIdAmountRuntimeFreezeReason (188) */
    interface FrameSupportTokensMiscIdAmountRuntimeFreezeReason extends Struct {
        readonly id: Creditcoin3RuntimeRuntimeFreezeReason;
        readonly amount: u128;
    }

    /** @name Creditcoin3RuntimeRuntimeFreezeReason (189) */
    interface Creditcoin3RuntimeRuntimeFreezeReason extends Enum {
        readonly isNominationPools: boolean;
        readonly asNominationPools: PalletNominationPoolsFreezeReason;
        readonly type: 'NominationPools';
    }

    /** @name PalletNominationPoolsFreezeReason (190) */
    interface PalletNominationPoolsFreezeReason extends Enum {
        readonly isPoolMinBalance: boolean;
        readonly type: 'PoolMinBalance';
    }

    /** @name PalletBalancesCall (192) */
    interface PalletBalancesCall extends Enum {
        readonly isTransferAllowDeath: boolean;
        readonly asTransferAllowDeath: {
            readonly dest: MultiAddress;
            readonly value: Compact<u128>;
        } & Struct;
        readonly isForceTransfer: boolean;
        readonly asForceTransfer: {
            readonly source: MultiAddress;
            readonly dest: MultiAddress;
            readonly value: Compact<u128>;
        } & Struct;
        readonly isTransferKeepAlive: boolean;
        readonly asTransferKeepAlive: {
            readonly dest: MultiAddress;
            readonly value: Compact<u128>;
        } & Struct;
        readonly isTransferAll: boolean;
        readonly asTransferAll: {
            readonly dest: MultiAddress;
            readonly keepAlive: bool;
        } & Struct;
        readonly isForceUnreserve: boolean;
        readonly asForceUnreserve: {
            readonly who: MultiAddress;
            readonly amount: u128;
        } & Struct;
        readonly isUpgradeAccounts: boolean;
        readonly asUpgradeAccounts: {
            readonly who: Vec<AccountId32>;
        } & Struct;
        readonly isForceSetBalance: boolean;
        readonly asForceSetBalance: {
            readonly who: MultiAddress;
            readonly newFree: Compact<u128>;
        } & Struct;
        readonly isForceAdjustTotalIssuance: boolean;
        readonly asForceAdjustTotalIssuance: {
            readonly direction: PalletBalancesAdjustmentDirection;
            readonly delta: Compact<u128>;
        } & Struct;
        readonly isBurn: boolean;
        readonly asBurn: {
            readonly value: Compact<u128>;
            readonly keepAlive: bool;
        } & Struct;
        readonly type:
            | 'TransferAllowDeath'
            | 'ForceTransfer'
            | 'TransferKeepAlive'
            | 'TransferAll'
            | 'ForceUnreserve'
            | 'UpgradeAccounts'
            | 'ForceSetBalance'
            | 'ForceAdjustTotalIssuance'
            | 'Burn';
    }

    /** @name PalletBalancesAdjustmentDirection (194) */
    interface PalletBalancesAdjustmentDirection extends Enum {
        readonly isIncrease: boolean;
        readonly isDecrease: boolean;
        readonly type: 'Increase' | 'Decrease';
    }

    /** @name PalletBalancesError (195) */
    interface PalletBalancesError extends Enum {
        readonly isVestingBalance: boolean;
        readonly isLiquidityRestrictions: boolean;
        readonly isInsufficientBalance: boolean;
        readonly isExistentialDeposit: boolean;
        readonly isExpendability: boolean;
        readonly isExistingVestingSchedule: boolean;
        readonly isDeadAccount: boolean;
        readonly isTooManyReserves: boolean;
        readonly isTooManyHolds: boolean;
        readonly isTooManyFreezes: boolean;
        readonly isIssuanceDeactivated: boolean;
        readonly isDeltaZero: boolean;
        readonly type:
            | 'VestingBalance'
            | 'LiquidityRestrictions'
            | 'InsufficientBalance'
            | 'ExistentialDeposit'
            | 'Expendability'
            | 'ExistingVestingSchedule'
            | 'DeadAccount'
            | 'TooManyReserves'
            | 'TooManyHolds'
            | 'TooManyFreezes'
            | 'IssuanceDeactivated'
            | 'DeltaZero';
    }

    /** @name PalletStakingStakingLedger (196) */
    interface PalletStakingStakingLedger extends Struct {
        readonly stash: AccountId32;
        readonly total: Compact<u128>;
        readonly active: Compact<u128>;
        readonly unlocking: Vec<PalletStakingUnlockChunk>;
        readonly legacyClaimedRewards: Vec<u32>;
    }

    /** @name PalletStakingUnlockChunk (198) */
    interface PalletStakingUnlockChunk extends Struct {
        readonly value: Compact<u128>;
        readonly era: Compact<u32>;
    }

    /** @name PalletStakingNominations (201) */
    interface PalletStakingNominations extends Struct {
        readonly targets: Vec<AccountId32>;
        readonly submittedIn: u32;
        readonly suppressed: bool;
    }

    /** @name PalletStakingActiveEraInfo (203) */
    interface PalletStakingActiveEraInfo extends Struct {
        readonly index: u32;
        readonly start: Option<u64>;
    }

    /** @name SpStakingPagedExposureMetadata (206) */
    interface SpStakingPagedExposureMetadata extends Struct {
        readonly total: Compact<u128>;
        readonly own: Compact<u128>;
        readonly nominatorCount: u32;
        readonly pageCount: u32;
    }

    /** @name SpStakingExposurePage (208) */
    interface SpStakingExposurePage extends Struct {
        readonly pageTotal: Compact<u128>;
        readonly others: Vec<SpStakingIndividualExposure>;
    }

    /** @name PalletStakingEraRewardPoints (209) */
    interface PalletStakingEraRewardPoints extends Struct {
        readonly total: u32;
        readonly individual: BTreeMap<AccountId32, u32>;
    }

    /** @name PalletStakingUnappliedSlash (215) */
    interface PalletStakingUnappliedSlash extends Struct {
        readonly validator: AccountId32;
        readonly own: u128;
        readonly others: Vec<ITuple<[AccountId32, u128]>>;
        readonly reporters: Vec<AccountId32>;
        readonly payout: u128;
    }

    /** @name PalletStakingSlashingSlashingSpans (219) */
    interface PalletStakingSlashingSlashingSpans extends Struct {
        readonly spanIndex: u32;
        readonly lastStart: u32;
        readonly lastNonzeroSlash: u32;
        readonly prior: Vec<u32>;
    }

    /** @name PalletStakingSlashingSpanRecord (220) */
    interface PalletStakingSlashingSpanRecord extends Struct {
        readonly slashed: u128;
        readonly paidOut: u128;
    }

    /** @name PalletStakingPalletCall (221) */
    interface PalletStakingPalletCall extends Enum {
        readonly isBond: boolean;
        readonly asBond: {
            readonly value: Compact<u128>;
            readonly payee: PalletStakingRewardDestination;
        } & Struct;
        readonly isBondExtra: boolean;
        readonly asBondExtra: {
            readonly maxAdditional: Compact<u128>;
        } & Struct;
        readonly isUnbond: boolean;
        readonly asUnbond: {
            readonly value: Compact<u128>;
        } & Struct;
        readonly isWithdrawUnbonded: boolean;
        readonly asWithdrawUnbonded: {
            readonly numSlashingSpans: u32;
        } & Struct;
        readonly isValidate: boolean;
        readonly asValidate: {
            readonly prefs: PalletStakingValidatorPrefs;
        } & Struct;
        readonly isNominate: boolean;
        readonly asNominate: {
            readonly targets: Vec<MultiAddress>;
        } & Struct;
        readonly isChill: boolean;
        readonly isSetPayee: boolean;
        readonly asSetPayee: {
            readonly payee: PalletStakingRewardDestination;
        } & Struct;
        readonly isSetController: boolean;
        readonly isSetValidatorCount: boolean;
        readonly asSetValidatorCount: {
            readonly new_: Compact<u32>;
        } & Struct;
        readonly isIncreaseValidatorCount: boolean;
        readonly asIncreaseValidatorCount: {
            readonly additional: Compact<u32>;
        } & Struct;
        readonly isScaleValidatorCount: boolean;
        readonly asScaleValidatorCount: {
            readonly factor: Percent;
        } & Struct;
        readonly isForceNoEras: boolean;
        readonly isForceNewEra: boolean;
        readonly isSetInvulnerables: boolean;
        readonly asSetInvulnerables: {
            readonly invulnerables: Vec<AccountId32>;
        } & Struct;
        readonly isForceUnstake: boolean;
        readonly asForceUnstake: {
            readonly stash: AccountId32;
            readonly numSlashingSpans: u32;
        } & Struct;
        readonly isForceNewEraAlways: boolean;
        readonly isCancelDeferredSlash: boolean;
        readonly asCancelDeferredSlash: {
            readonly era: u32;
            readonly slashIndices: Vec<u32>;
        } & Struct;
        readonly isPayoutStakers: boolean;
        readonly asPayoutStakers: {
            readonly validatorStash: AccountId32;
            readonly era: u32;
        } & Struct;
        readonly isRebond: boolean;
        readonly asRebond: {
            readonly value: Compact<u128>;
        } & Struct;
        readonly isReapStash: boolean;
        readonly asReapStash: {
            readonly stash: AccountId32;
            readonly numSlashingSpans: u32;
        } & Struct;
        readonly isKick: boolean;
        readonly asKick: {
            readonly who: Vec<MultiAddress>;
        } & Struct;
        readonly isSetStakingConfigs: boolean;
        readonly asSetStakingConfigs: {
            readonly minNominatorBond: PalletStakingPalletConfigOpU128;
            readonly minValidatorBond: PalletStakingPalletConfigOpU128;
            readonly maxNominatorCount: PalletStakingPalletConfigOpU32;
            readonly maxValidatorCount: PalletStakingPalletConfigOpU32;
            readonly chillThreshold: PalletStakingPalletConfigOpPercent;
            readonly minCommission: PalletStakingPalletConfigOpPerbill;
            readonly maxStakedRewards: PalletStakingPalletConfigOpPercent;
        } & Struct;
        readonly isChillOther: boolean;
        readonly asChillOther: {
            readonly stash: AccountId32;
        } & Struct;
        readonly isForceApplyMinCommission: boolean;
        readonly asForceApplyMinCommission: {
            readonly validatorStash: AccountId32;
        } & Struct;
        readonly isSetMinCommission: boolean;
        readonly asSetMinCommission: {
            readonly new_: Perbill;
        } & Struct;
        readonly isPayoutStakersByPage: boolean;
        readonly asPayoutStakersByPage: {
            readonly validatorStash: AccountId32;
            readonly era: u32;
            readonly page: u32;
        } & Struct;
        readonly isUpdatePayee: boolean;
        readonly asUpdatePayee: {
            readonly controller: AccountId32;
        } & Struct;
        readonly isDeprecateControllerBatch: boolean;
        readonly asDeprecateControllerBatch: {
            readonly controllers: Vec<AccountId32>;
        } & Struct;
        readonly isRestoreLedger: boolean;
        readonly asRestoreLedger: {
            readonly stash: AccountId32;
            readonly maybeController: Option<AccountId32>;
            readonly maybeTotal: Option<u128>;
            readonly maybeUnlocking: Option<Vec<PalletStakingUnlockChunk>>;
        } & Struct;
        readonly isMigrateCurrency: boolean;
        readonly asMigrateCurrency: {
            readonly stash: AccountId32;
        } & Struct;
        readonly isManualSlash: boolean;
        readonly asManualSlash: {
            readonly validatorStash: AccountId32;
            readonly era: u32;
            readonly slashFraction: Perbill;
        } & Struct;
        readonly type:
            | 'Bond'
            | 'BondExtra'
            | 'Unbond'
            | 'WithdrawUnbonded'
            | 'Validate'
            | 'Nominate'
            | 'Chill'
            | 'SetPayee'
            | 'SetController'
            | 'SetValidatorCount'
            | 'IncreaseValidatorCount'
            | 'ScaleValidatorCount'
            | 'ForceNoEras'
            | 'ForceNewEra'
            | 'SetInvulnerables'
            | 'ForceUnstake'
            | 'ForceNewEraAlways'
            | 'CancelDeferredSlash'
            | 'PayoutStakers'
            | 'Rebond'
            | 'ReapStash'
            | 'Kick'
            | 'SetStakingConfigs'
            | 'ChillOther'
            | 'ForceApplyMinCommission'
            | 'SetMinCommission'
            | 'PayoutStakersByPage'
            | 'UpdatePayee'
            | 'DeprecateControllerBatch'
            | 'RestoreLedger'
            | 'MigrateCurrency'
            | 'ManualSlash';
    }

    /** @name PalletStakingPalletConfigOpU128 (223) */
    interface PalletStakingPalletConfigOpU128 extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: u128;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletStakingPalletConfigOpU32 (224) */
    interface PalletStakingPalletConfigOpU32 extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: u32;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletStakingPalletConfigOpPercent (225) */
    interface PalletStakingPalletConfigOpPercent extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: Percent;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletStakingPalletConfigOpPerbill (226) */
    interface PalletStakingPalletConfigOpPerbill extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: Perbill;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletStakingPalletError (230) */
    interface PalletStakingPalletError extends Enum {
        readonly isNotController: boolean;
        readonly isNotStash: boolean;
        readonly isAlreadyBonded: boolean;
        readonly isAlreadyPaired: boolean;
        readonly isEmptyTargets: boolean;
        readonly isDuplicateIndex: boolean;
        readonly isInvalidSlashIndex: boolean;
        readonly isInsufficientBond: boolean;
        readonly isNoMoreChunks: boolean;
        readonly isNoUnlockChunk: boolean;
        readonly isFundedTarget: boolean;
        readonly isInvalidEraToReward: boolean;
        readonly isInvalidNumberOfNominations: boolean;
        readonly isNotSortedAndUnique: boolean;
        readonly isAlreadyClaimed: boolean;
        readonly isInvalidPage: boolean;
        readonly isIncorrectHistoryDepth: boolean;
        readonly isIncorrectSlashingSpans: boolean;
        readonly isBadState: boolean;
        readonly isTooManyTargets: boolean;
        readonly isBadTarget: boolean;
        readonly isCannotChillOther: boolean;
        readonly isTooManyNominators: boolean;
        readonly isTooManyValidators: boolean;
        readonly isCommissionTooLow: boolean;
        readonly isBoundNotMet: boolean;
        readonly isControllerDeprecated: boolean;
        readonly isCannotRestoreLedger: boolean;
        readonly isRewardDestinationRestricted: boolean;
        readonly isNotEnoughFunds: boolean;
        readonly isVirtualStakerNotAllowed: boolean;
        readonly isCannotReapStash: boolean;
        readonly isAlreadyMigrated: boolean;
        readonly isRestricted: boolean;
        readonly type:
            | 'NotController'
            | 'NotStash'
            | 'AlreadyBonded'
            | 'AlreadyPaired'
            | 'EmptyTargets'
            | 'DuplicateIndex'
            | 'InvalidSlashIndex'
            | 'InsufficientBond'
            | 'NoMoreChunks'
            | 'NoUnlockChunk'
            | 'FundedTarget'
            | 'InvalidEraToReward'
            | 'InvalidNumberOfNominations'
            | 'NotSortedAndUnique'
            | 'AlreadyClaimed'
            | 'InvalidPage'
            | 'IncorrectHistoryDepth'
            | 'IncorrectSlashingSpans'
            | 'BadState'
            | 'TooManyTargets'
            | 'BadTarget'
            | 'CannotChillOther'
            | 'TooManyNominators'
            | 'TooManyValidators'
            | 'CommissionTooLow'
            | 'BoundNotMet'
            | 'ControllerDeprecated'
            | 'CannotRestoreLedger'
            | 'RewardDestinationRestricted'
            | 'NotEnoughFunds'
            | 'VirtualStakerNotAllowed'
            | 'CannotReapStash'
            | 'AlreadyMigrated'
            | 'Restricted';
    }

    /** @name SpStakingOffenceOffenceDetails (231) */
    interface SpStakingOffenceOffenceDetails extends Struct {
        readonly offender: ITuple<[AccountId32, SpStakingExposure]>;
        readonly reporters: Vec<AccountId32>;
    }

    /** @name Creditcoin3RuntimeOpaqueSessionKeys (235) */
    interface Creditcoin3RuntimeOpaqueSessionKeys extends Struct {
        readonly grandpa: SpConsensusGrandpaAppPublic;
        readonly babe: SpConsensusBabeAppPublic;
        readonly imOnline: PalletImOnlineSr25519AppSr25519Public;
    }

    /** @name SpCoreCryptoKeyTypeId (240) */
    interface SpCoreCryptoKeyTypeId extends U8aFixed {}

    /** @name PalletSessionCall (241) */
    interface PalletSessionCall extends Enum {
        readonly isSetKeys: boolean;
        readonly asSetKeys: {
            readonly keys_: Creditcoin3RuntimeOpaqueSessionKeys;
            readonly proof: Bytes;
        } & Struct;
        readonly isPurgeKeys: boolean;
        readonly type: 'SetKeys' | 'PurgeKeys';
    }

    /** @name PalletSessionError (242) */
    interface PalletSessionError extends Enum {
        readonly isInvalidProof: boolean;
        readonly isNoAssociatedValidatorId: boolean;
        readonly isDuplicatedKey: boolean;
        readonly isNoKeys: boolean;
        readonly isNoAccount: boolean;
        readonly type: 'InvalidProof' | 'NoAssociatedValidatorId' | 'DuplicatedKey' | 'NoKeys' | 'NoAccount';
    }

    /** @name PalletGrandpaStoredState (243) */
    interface PalletGrandpaStoredState extends Enum {
        readonly isLive: boolean;
        readonly isPendingPause: boolean;
        readonly asPendingPause: {
            readonly scheduledAt: u32;
            readonly delay: u32;
        } & Struct;
        readonly isPaused: boolean;
        readonly isPendingResume: boolean;
        readonly asPendingResume: {
            readonly scheduledAt: u32;
            readonly delay: u32;
        } & Struct;
        readonly type: 'Live' | 'PendingPause' | 'Paused' | 'PendingResume';
    }

    /** @name PalletGrandpaStoredPendingChange (244) */
    interface PalletGrandpaStoredPendingChange extends Struct {
        readonly scheduledAt: u32;
        readonly delay: u32;
        readonly nextAuthorities: Vec<ITuple<[SpConsensusGrandpaAppPublic, u64]>>;
        readonly forced: Option<u32>;
    }

    /** @name PalletGrandpaCall (246) */
    interface PalletGrandpaCall extends Enum {
        readonly isReportEquivocation: boolean;
        readonly asReportEquivocation: {
            readonly equivocationProof: SpConsensusGrandpaEquivocationProof;
            readonly keyOwnerProof: SpSessionMembershipProof;
        } & Struct;
        readonly isReportEquivocationUnsigned: boolean;
        readonly asReportEquivocationUnsigned: {
            readonly equivocationProof: SpConsensusGrandpaEquivocationProof;
            readonly keyOwnerProof: SpSessionMembershipProof;
        } & Struct;
        readonly isNoteStalled: boolean;
        readonly asNoteStalled: {
            readonly delay: u32;
            readonly bestFinalizedBlockNumber: u32;
        } & Struct;
        readonly type: 'ReportEquivocation' | 'ReportEquivocationUnsigned' | 'NoteStalled';
    }

    /** @name SpConsensusGrandpaEquivocationProof (247) */
    interface SpConsensusGrandpaEquivocationProof extends Struct {
        readonly setId: u64;
        readonly equivocation: SpConsensusGrandpaEquivocation;
    }

    /** @name SpConsensusGrandpaEquivocation (248) */
    interface SpConsensusGrandpaEquivocation extends Enum {
        readonly isPrevote: boolean;
        readonly asPrevote: FinalityGrandpaEquivocationPrevote;
        readonly isPrecommit: boolean;
        readonly asPrecommit: FinalityGrandpaEquivocationPrecommit;
        readonly type: 'Prevote' | 'Precommit';
    }

    /** @name FinalityGrandpaEquivocationPrevote (249) */
    interface FinalityGrandpaEquivocationPrevote extends Struct {
        readonly roundNumber: u64;
        readonly identity: SpConsensusGrandpaAppPublic;
        readonly first: ITuple<[FinalityGrandpaPrevote, SpConsensusGrandpaAppSignature]>;
        readonly second: ITuple<[FinalityGrandpaPrevote, SpConsensusGrandpaAppSignature]>;
    }

    /** @name FinalityGrandpaPrevote (250) */
    interface FinalityGrandpaPrevote extends Struct {
        readonly targetHash: H256;
        readonly targetNumber: u32;
    }

    /** @name SpConsensusGrandpaAppSignature (251) */
    interface SpConsensusGrandpaAppSignature extends U8aFixed {}

    /** @name FinalityGrandpaEquivocationPrecommit (253) */
    interface FinalityGrandpaEquivocationPrecommit extends Struct {
        readonly roundNumber: u64;
        readonly identity: SpConsensusGrandpaAppPublic;
        readonly first: ITuple<[FinalityGrandpaPrecommit, SpConsensusGrandpaAppSignature]>;
        readonly second: ITuple<[FinalityGrandpaPrecommit, SpConsensusGrandpaAppSignature]>;
    }

    /** @name FinalityGrandpaPrecommit (254) */
    interface FinalityGrandpaPrecommit extends Struct {
        readonly targetHash: H256;
        readonly targetNumber: u32;
    }

    /** @name PalletGrandpaError (256) */
    interface PalletGrandpaError extends Enum {
        readonly isPauseFailed: boolean;
        readonly isResumeFailed: boolean;
        readonly isChangePending: boolean;
        readonly isTooSoon: boolean;
        readonly isInvalidKeyOwnershipProof: boolean;
        readonly isInvalidEquivocationProof: boolean;
        readonly isDuplicateOffenceReport: boolean;
        readonly type:
            | 'PauseFailed'
            | 'ResumeFailed'
            | 'ChangePending'
            | 'TooSoon'
            | 'InvalidKeyOwnershipProof'
            | 'InvalidEquivocationProof'
            | 'DuplicateOffenceReport';
    }

    /** @name PalletImOnlineCall (259) */
    interface PalletImOnlineCall extends Enum {
        readonly isHeartbeat: boolean;
        readonly asHeartbeat: {
            readonly heartbeat: PalletImOnlineHeartbeat;
            readonly signature: PalletImOnlineSr25519AppSr25519Signature;
        } & Struct;
        readonly type: 'Heartbeat';
    }

    /** @name PalletImOnlineHeartbeat (260) */
    interface PalletImOnlineHeartbeat extends Struct {
        readonly blockNumber: u32;
        readonly sessionIndex: u32;
        readonly authorityIndex: u32;
        readonly validatorsLen: u32;
    }

    /** @name PalletImOnlineSr25519AppSr25519Signature (261) */
    interface PalletImOnlineSr25519AppSr25519Signature extends U8aFixed {}

    /** @name PalletImOnlineError (262) */
    interface PalletImOnlineError extends Enum {
        readonly isInvalidKey: boolean;
        readonly isDuplicatedHeartbeat: boolean;
        readonly type: 'InvalidKey' | 'DuplicatedHeartbeat';
    }

    /** @name PalletBagsListListNode (263) */
    interface PalletBagsListListNode extends Struct {
        readonly id: AccountId32;
        readonly prev: Option<AccountId32>;
        readonly next: Option<AccountId32>;
        readonly bagUpper: u64;
        readonly score: u64;
    }

    /** @name PalletBagsListListBag (264) */
    interface PalletBagsListListBag extends Struct {
        readonly head: Option<AccountId32>;
        readonly tail: Option<AccountId32>;
    }

    /** @name PalletBagsListCall (265) */
    interface PalletBagsListCall extends Enum {
        readonly isRebag: boolean;
        readonly asRebag: {
            readonly dislocated: MultiAddress;
        } & Struct;
        readonly isPutInFrontOf: boolean;
        readonly asPutInFrontOf: {
            readonly lighter: MultiAddress;
        } & Struct;
        readonly isPutInFrontOfOther: boolean;
        readonly asPutInFrontOfOther: {
            readonly heavier: MultiAddress;
            readonly lighter: MultiAddress;
        } & Struct;
        readonly type: 'Rebag' | 'PutInFrontOf' | 'PutInFrontOfOther';
    }

    /** @name PalletBagsListError (267) */
    interface PalletBagsListError extends Enum {
        readonly isList: boolean;
        readonly asList: PalletBagsListListListError;
        readonly isLocked: boolean;
        readonly type: 'List' | 'Locked';
    }

    /** @name PalletBagsListListListError (268) */
    interface PalletBagsListListListError extends Enum {
        readonly isDuplicate: boolean;
        readonly isNotHeavier: boolean;
        readonly isNotInSameBag: boolean;
        readonly isNodeNotFound: boolean;
        readonly isLocked: boolean;
        readonly type: 'Duplicate' | 'NotHeavier' | 'NotInSameBag' | 'NodeNotFound' | 'Locked';
    }

    /** @name PalletTransactionPaymentReleases (271) */
    interface PalletTransactionPaymentReleases extends Enum {
        readonly isV1Ancient: boolean;
        readonly isV2: boolean;
        readonly type: 'V1Ancient' | 'V2';
    }

    /** @name FrameSupportStorageNoDrop (272) */
    interface FrameSupportStorageNoDrop extends FrameSupportTokensFungibleImbalance {}

    /** @name FrameSupportTokensFungibleImbalance (273) */
    interface FrameSupportTokensFungibleImbalance extends Struct {
        readonly amount: u128;
    }

    /** @name PalletSudoCall (274) */
    interface PalletSudoCall extends Enum {
        readonly isSudo: boolean;
        readonly asSudo: {
            readonly call: Call;
        } & Struct;
        readonly isSudoUncheckedWeight: boolean;
        readonly asSudoUncheckedWeight: {
            readonly call: Call;
            readonly weight: SpWeightsWeightV2Weight;
        } & Struct;
        readonly isSetKey: boolean;
        readonly asSetKey: {
            readonly new_: MultiAddress;
        } & Struct;
        readonly isSudoAs: boolean;
        readonly asSudoAs: {
            readonly who: MultiAddress;
            readonly call: Call;
        } & Struct;
        readonly isRemoveKey: boolean;
        readonly type: 'Sudo' | 'SudoUncheckedWeight' | 'SetKey' | 'SudoAs' | 'RemoveKey';
    }

    /** @name PalletUtilityCall (276) */
    interface PalletUtilityCall extends Enum {
        readonly isBatch: boolean;
        readonly asBatch: {
            readonly calls: Vec<Call>;
        } & Struct;
        readonly isAsDerivative: boolean;
        readonly asAsDerivative: {
            readonly index: u16;
            readonly call: Call;
        } & Struct;
        readonly isBatchAll: boolean;
        readonly asBatchAll: {
            readonly calls: Vec<Call>;
        } & Struct;
        readonly isDispatchAs: boolean;
        readonly asDispatchAs: {
            readonly asOrigin: Creditcoin3RuntimeOriginCaller;
            readonly call: Call;
        } & Struct;
        readonly isForceBatch: boolean;
        readonly asForceBatch: {
            readonly calls: Vec<Call>;
        } & Struct;
        readonly isWithWeight: boolean;
        readonly asWithWeight: {
            readonly call: Call;
            readonly weight: SpWeightsWeightV2Weight;
        } & Struct;
        readonly isIfElse: boolean;
        readonly asIfElse: {
            readonly main: Call;
            readonly fallback: Call;
        } & Struct;
        readonly isDispatchAsFallible: boolean;
        readonly asDispatchAsFallible: {
            readonly asOrigin: Creditcoin3RuntimeOriginCaller;
            readonly call: Call;
        } & Struct;
        readonly type:
            | 'Batch'
            | 'AsDerivative'
            | 'BatchAll'
            | 'DispatchAs'
            | 'ForceBatch'
            | 'WithWeight'
            | 'IfElse'
            | 'DispatchAsFallible';
    }

    /** @name Creditcoin3RuntimeOriginCaller (278) */
    interface Creditcoin3RuntimeOriginCaller extends Enum {
        readonly isSystem: boolean;
        readonly asSystem: FrameSupportDispatchRawOrigin;
        readonly isEthereum: boolean;
        readonly asEthereum: PalletEthereumRawOrigin;
        readonly type: 'System' | 'Ethereum';
    }

    /** @name FrameSupportDispatchRawOrigin (279) */
    interface FrameSupportDispatchRawOrigin extends Enum {
        readonly isRoot: boolean;
        readonly isSigned: boolean;
        readonly asSigned: AccountId32;
        readonly isNone: boolean;
        readonly isAuthorized: boolean;
        readonly type: 'Root' | 'Signed' | 'None' | 'Authorized';
    }

    /** @name PalletEthereumRawOrigin (280) */
    interface PalletEthereumRawOrigin extends Enum {
        readonly isEthereumTransaction: boolean;
        readonly asEthereumTransaction: H160;
        readonly type: 'EthereumTransaction';
    }

    /** @name PalletProxyCall (281) */
    interface PalletProxyCall extends Enum {
        readonly isProxy: boolean;
        readonly asProxy: {
            readonly real: MultiAddress;
            readonly forceProxyType: Option<Creditcoin3RuntimeProxyFilter>;
            readonly call: Call;
        } & Struct;
        readonly isAddProxy: boolean;
        readonly asAddProxy: {
            readonly delegate: MultiAddress;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly delay: u32;
        } & Struct;
        readonly isRemoveProxy: boolean;
        readonly asRemoveProxy: {
            readonly delegate: MultiAddress;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly delay: u32;
        } & Struct;
        readonly isRemoveProxies: boolean;
        readonly isCreatePure: boolean;
        readonly asCreatePure: {
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly delay: u32;
            readonly index: u16;
        } & Struct;
        readonly isKillPure: boolean;
        readonly asKillPure: {
            readonly spawner: MultiAddress;
            readonly proxyType: Creditcoin3RuntimeProxyFilter;
            readonly index: u16;
            readonly height: Compact<u32>;
            readonly extIndex: Compact<u32>;
        } & Struct;
        readonly isAnnounce: boolean;
        readonly asAnnounce: {
            readonly real: MultiAddress;
            readonly callHash: H256;
        } & Struct;
        readonly isRemoveAnnouncement: boolean;
        readonly asRemoveAnnouncement: {
            readonly real: MultiAddress;
            readonly callHash: H256;
        } & Struct;
        readonly isRejectAnnouncement: boolean;
        readonly asRejectAnnouncement: {
            readonly delegate: MultiAddress;
            readonly callHash: H256;
        } & Struct;
        readonly isProxyAnnounced: boolean;
        readonly asProxyAnnounced: {
            readonly delegate: MultiAddress;
            readonly real: MultiAddress;
            readonly forceProxyType: Option<Creditcoin3RuntimeProxyFilter>;
            readonly call: Call;
        } & Struct;
        readonly isPokeDeposit: boolean;
        readonly type:
            | 'Proxy'
            | 'AddProxy'
            | 'RemoveProxy'
            | 'RemoveProxies'
            | 'CreatePure'
            | 'KillPure'
            | 'Announce'
            | 'RemoveAnnouncement'
            | 'RejectAnnouncement'
            | 'ProxyAnnounced'
            | 'PokeDeposit';
    }

    /** @name PalletIdentityCall (283) */
    interface PalletIdentityCall extends Enum {
        readonly isAddRegistrar: boolean;
        readonly asAddRegistrar: {
            readonly account: MultiAddress;
        } & Struct;
        readonly isSetIdentity: boolean;
        readonly asSetIdentity: {
            readonly info: PalletIdentityLegacyIdentityInfo;
        } & Struct;
        readonly isSetSubs: boolean;
        readonly asSetSubs: {
            readonly subs: Vec<ITuple<[AccountId32, Data]>>;
        } & Struct;
        readonly isClearIdentity: boolean;
        readonly isRequestJudgement: boolean;
        readonly asRequestJudgement: {
            readonly regIndex: Compact<u32>;
            readonly maxFee: Compact<u128>;
        } & Struct;
        readonly isCancelRequest: boolean;
        readonly asCancelRequest: {
            readonly regIndex: u32;
        } & Struct;
        readonly isSetFee: boolean;
        readonly asSetFee: {
            readonly index: Compact<u32>;
            readonly fee: Compact<u128>;
        } & Struct;
        readonly isSetAccountId: boolean;
        readonly asSetAccountId: {
            readonly index: Compact<u32>;
            readonly new_: MultiAddress;
        } & Struct;
        readonly isSetFields: boolean;
        readonly asSetFields: {
            readonly index: Compact<u32>;
            readonly fields: u64;
        } & Struct;
        readonly isProvideJudgement: boolean;
        readonly asProvideJudgement: {
            readonly regIndex: Compact<u32>;
            readonly target: MultiAddress;
            readonly judgement: PalletIdentityJudgement;
            readonly identity: H256;
        } & Struct;
        readonly isKillIdentity: boolean;
        readonly asKillIdentity: {
            readonly target: MultiAddress;
        } & Struct;
        readonly isAddSub: boolean;
        readonly asAddSub: {
            readonly sub: MultiAddress;
            readonly data: Data;
        } & Struct;
        readonly isRenameSub: boolean;
        readonly asRenameSub: {
            readonly sub: MultiAddress;
            readonly data: Data;
        } & Struct;
        readonly isRemoveSub: boolean;
        readonly asRemoveSub: {
            readonly sub: MultiAddress;
        } & Struct;
        readonly isQuitSub: boolean;
        readonly isAddUsernameAuthority: boolean;
        readonly asAddUsernameAuthority: {
            readonly authority: MultiAddress;
            readonly suffix: Bytes;
            readonly allocation: u32;
        } & Struct;
        readonly isRemoveUsernameAuthority: boolean;
        readonly asRemoveUsernameAuthority: {
            readonly suffix: Bytes;
            readonly authority: MultiAddress;
        } & Struct;
        readonly isSetUsernameFor: boolean;
        readonly asSetUsernameFor: {
            readonly who: MultiAddress;
            readonly username: Bytes;
            readonly signature: Option<SpRuntimeMultiSignature>;
            readonly useAllocation: bool;
        } & Struct;
        readonly isAcceptUsername: boolean;
        readonly asAcceptUsername: {
            readonly username: Bytes;
        } & Struct;
        readonly isRemoveExpiredApproval: boolean;
        readonly asRemoveExpiredApproval: {
            readonly username: Bytes;
        } & Struct;
        readonly isSetPrimaryUsername: boolean;
        readonly asSetPrimaryUsername: {
            readonly username: Bytes;
        } & Struct;
        readonly isUnbindUsername: boolean;
        readonly asUnbindUsername: {
            readonly username: Bytes;
        } & Struct;
        readonly isRemoveUsername: boolean;
        readonly asRemoveUsername: {
            readonly username: Bytes;
        } & Struct;
        readonly isKillUsername: boolean;
        readonly asKillUsername: {
            readonly username: Bytes;
        } & Struct;
        readonly type:
            | 'AddRegistrar'
            | 'SetIdentity'
            | 'SetSubs'
            | 'ClearIdentity'
            | 'RequestJudgement'
            | 'CancelRequest'
            | 'SetFee'
            | 'SetAccountId'
            | 'SetFields'
            | 'ProvideJudgement'
            | 'KillIdentity'
            | 'AddSub'
            | 'RenameSub'
            | 'RemoveSub'
            | 'QuitSub'
            | 'AddUsernameAuthority'
            | 'RemoveUsernameAuthority'
            | 'SetUsernameFor'
            | 'AcceptUsername'
            | 'RemoveExpiredApproval'
            | 'SetPrimaryUsername'
            | 'UnbindUsername'
            | 'RemoveUsername'
            | 'KillUsername';
    }

    /** @name PalletIdentityLegacyIdentityInfo (284) */
    interface PalletIdentityLegacyIdentityInfo extends Struct {
        readonly additional: Vec<ITuple<[Data, Data]>>;
        readonly display: Data;
        readonly legal: Data;
        readonly web: Data;
        readonly riot: Data;
        readonly email: Data;
        readonly pgpFingerprint: Option<U8aFixed>;
        readonly image: Data;
        readonly twitter: Data;
    }

    /** @name PalletIdentityJudgement (320) */
    interface PalletIdentityJudgement extends Enum {
        readonly isUnknown: boolean;
        readonly isFeePaid: boolean;
        readonly asFeePaid: u128;
        readonly isReasonable: boolean;
        readonly isKnownGood: boolean;
        readonly isOutOfDate: boolean;
        readonly isLowQuality: boolean;
        readonly isErroneous: boolean;
        readonly type: 'Unknown' | 'FeePaid' | 'Reasonable' | 'KnownGood' | 'OutOfDate' | 'LowQuality' | 'Erroneous';
    }

    /** @name SpRuntimeMultiSignature (322) */
    interface SpRuntimeMultiSignature extends Enum {
        readonly isEd25519: boolean;
        readonly asEd25519: U8aFixed;
        readonly isSr25519: boolean;
        readonly asSr25519: U8aFixed;
        readonly isEcdsa: boolean;
        readonly asEcdsa: U8aFixed;
        readonly isEth: boolean;
        readonly asEth: U8aFixed;
        readonly type: 'Ed25519' | 'Sr25519' | 'Ecdsa' | 'Eth';
    }

    /** @name PalletFastUnstakeCall (324) */
    interface PalletFastUnstakeCall extends Enum {
        readonly isRegisterFastUnstake: boolean;
        readonly isDeregister: boolean;
        readonly isControl: boolean;
        readonly asControl: {
            readonly erasToCheck: u32;
        } & Struct;
        readonly type: 'RegisterFastUnstake' | 'Deregister' | 'Control';
    }

    /** @name PalletNominationPoolsCall (325) */
    interface PalletNominationPoolsCall extends Enum {
        readonly isJoin: boolean;
        readonly asJoin: {
            readonly amount: Compact<u128>;
            readonly poolId: u32;
        } & Struct;
        readonly isBondExtra: boolean;
        readonly asBondExtra: {
            readonly extra: PalletNominationPoolsBondExtra;
        } & Struct;
        readonly isClaimPayout: boolean;
        readonly isUnbond: boolean;
        readonly asUnbond: {
            readonly memberAccount: MultiAddress;
            readonly unbondingPoints: Compact<u128>;
        } & Struct;
        readonly isPoolWithdrawUnbonded: boolean;
        readonly asPoolWithdrawUnbonded: {
            readonly poolId: u32;
            readonly numSlashingSpans: u32;
        } & Struct;
        readonly isWithdrawUnbonded: boolean;
        readonly asWithdrawUnbonded: {
            readonly memberAccount: MultiAddress;
            readonly numSlashingSpans: u32;
        } & Struct;
        readonly isCreate: boolean;
        readonly asCreate: {
            readonly amount: Compact<u128>;
            readonly root: MultiAddress;
            readonly nominator: MultiAddress;
            readonly bouncer: MultiAddress;
        } & Struct;
        readonly isCreateWithPoolId: boolean;
        readonly asCreateWithPoolId: {
            readonly amount: Compact<u128>;
            readonly root: MultiAddress;
            readonly nominator: MultiAddress;
            readonly bouncer: MultiAddress;
            readonly poolId: u32;
        } & Struct;
        readonly isNominate: boolean;
        readonly asNominate: {
            readonly poolId: u32;
            readonly validators: Vec<AccountId32>;
        } & Struct;
        readonly isSetState: boolean;
        readonly asSetState: {
            readonly poolId: u32;
            readonly state: PalletNominationPoolsPoolState;
        } & Struct;
        readonly isSetMetadata: boolean;
        readonly asSetMetadata: {
            readonly poolId: u32;
            readonly metadata: Bytes;
        } & Struct;
        readonly isSetConfigs: boolean;
        readonly asSetConfigs: {
            readonly minJoinBond: PalletNominationPoolsConfigOpU128;
            readonly minCreateBond: PalletNominationPoolsConfigOpU128;
            readonly maxPools: PalletNominationPoolsConfigOpU32;
            readonly maxMembers: PalletNominationPoolsConfigOpU32;
            readonly maxMembersPerPool: PalletNominationPoolsConfigOpU32;
            readonly globalMaxCommission: PalletNominationPoolsConfigOpPerbill;
        } & Struct;
        readonly isUpdateRoles: boolean;
        readonly asUpdateRoles: {
            readonly poolId: u32;
            readonly newRoot: PalletNominationPoolsConfigOpAccountId32;
            readonly newNominator: PalletNominationPoolsConfigOpAccountId32;
            readonly newBouncer: PalletNominationPoolsConfigOpAccountId32;
        } & Struct;
        readonly isChill: boolean;
        readonly asChill: {
            readonly poolId: u32;
        } & Struct;
        readonly isBondExtraOther: boolean;
        readonly asBondExtraOther: {
            readonly member: MultiAddress;
            readonly extra: PalletNominationPoolsBondExtra;
        } & Struct;
        readonly isSetClaimPermission: boolean;
        readonly asSetClaimPermission: {
            readonly permission: PalletNominationPoolsClaimPermission;
        } & Struct;
        readonly isClaimPayoutOther: boolean;
        readonly asClaimPayoutOther: {
            readonly other: AccountId32;
        } & Struct;
        readonly isSetCommission: boolean;
        readonly asSetCommission: {
            readonly poolId: u32;
            readonly newCommission: Option<ITuple<[Perbill, AccountId32]>>;
        } & Struct;
        readonly isSetCommissionMax: boolean;
        readonly asSetCommissionMax: {
            readonly poolId: u32;
            readonly maxCommission: Perbill;
        } & Struct;
        readonly isSetCommissionChangeRate: boolean;
        readonly asSetCommissionChangeRate: {
            readonly poolId: u32;
            readonly changeRate: PalletNominationPoolsCommissionChangeRate;
        } & Struct;
        readonly isClaimCommission: boolean;
        readonly asClaimCommission: {
            readonly poolId: u32;
        } & Struct;
        readonly isAdjustPoolDeposit: boolean;
        readonly asAdjustPoolDeposit: {
            readonly poolId: u32;
        } & Struct;
        readonly isSetCommissionClaimPermission: boolean;
        readonly asSetCommissionClaimPermission: {
            readonly poolId: u32;
            readonly permission: Option<PalletNominationPoolsCommissionClaimPermission>;
        } & Struct;
        readonly isApplySlash: boolean;
        readonly asApplySlash: {
            readonly memberAccount: MultiAddress;
        } & Struct;
        readonly isMigrateDelegation: boolean;
        readonly asMigrateDelegation: {
            readonly memberAccount: MultiAddress;
        } & Struct;
        readonly isMigratePoolToDelegateStake: boolean;
        readonly asMigratePoolToDelegateStake: {
            readonly poolId: u32;
        } & Struct;
        readonly type:
            | 'Join'
            | 'BondExtra'
            | 'ClaimPayout'
            | 'Unbond'
            | 'PoolWithdrawUnbonded'
            | 'WithdrawUnbonded'
            | 'Create'
            | 'CreateWithPoolId'
            | 'Nominate'
            | 'SetState'
            | 'SetMetadata'
            | 'SetConfigs'
            | 'UpdateRoles'
            | 'Chill'
            | 'BondExtraOther'
            | 'SetClaimPermission'
            | 'ClaimPayoutOther'
            | 'SetCommission'
            | 'SetCommissionMax'
            | 'SetCommissionChangeRate'
            | 'ClaimCommission'
            | 'AdjustPoolDeposit'
            | 'SetCommissionClaimPermission'
            | 'ApplySlash'
            | 'MigrateDelegation'
            | 'MigratePoolToDelegateStake';
    }

    /** @name PalletNominationPoolsBondExtra (326) */
    interface PalletNominationPoolsBondExtra extends Enum {
        readonly isFreeBalance: boolean;
        readonly asFreeBalance: u128;
        readonly isRewards: boolean;
        readonly type: 'FreeBalance' | 'Rewards';
    }

    /** @name PalletNominationPoolsConfigOpU128 (327) */
    interface PalletNominationPoolsConfigOpU128 extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: u128;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletNominationPoolsConfigOpU32 (328) */
    interface PalletNominationPoolsConfigOpU32 extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: u32;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletNominationPoolsConfigOpPerbill (329) */
    interface PalletNominationPoolsConfigOpPerbill extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: Perbill;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletNominationPoolsConfigOpAccountId32 (330) */
    interface PalletNominationPoolsConfigOpAccountId32 extends Enum {
        readonly isNoop: boolean;
        readonly isSet: boolean;
        readonly asSet: AccountId32;
        readonly isRemove: boolean;
        readonly type: 'Noop' | 'Set' | 'Remove';
    }

    /** @name PalletEthereumCall (331) */
    interface PalletEthereumCall extends Enum {
        readonly isTransact: boolean;
        readonly asTransact: {
            readonly transaction: EthereumTransactionTransactionV3;
        } & Struct;
        readonly type: 'Transact';
    }

    /** @name EthereumTransactionTransactionV3 (332) */
    interface EthereumTransactionTransactionV3 extends Enum {
        readonly isLegacy: boolean;
        readonly asLegacy: EthereumTransactionLegacyLegacyTransaction;
        readonly isEip2930: boolean;
        readonly asEip2930: EthereumTransactionEip2930Eip2930Transaction;
        readonly isEip1559: boolean;
        readonly asEip1559: EthereumTransactionEip1559Eip1559Transaction;
        readonly isEip7702: boolean;
        readonly asEip7702: EthereumTransactionEip7702Eip7702Transaction;
        readonly type: 'Legacy' | 'Eip2930' | 'Eip1559' | 'Eip7702';
    }

    /** @name EthereumTransactionLegacyLegacyTransaction (333) */
    interface EthereumTransactionLegacyLegacyTransaction extends Struct {
        readonly nonce: U256;
        readonly gasPrice: U256;
        readonly gasLimit: U256;
        readonly action: EthereumTransactionLegacyTransactionAction;
        readonly value: U256;
        readonly input: Bytes;
        readonly signature: EthereumTransactionLegacyTransactionSignature;
    }

    /** @name EthereumTransactionLegacyTransactionAction (334) */
    interface EthereumTransactionLegacyTransactionAction extends Enum {
        readonly isCall: boolean;
        readonly asCall: H160;
        readonly isCreate: boolean;
        readonly type: 'Call' | 'Create';
    }

    /** @name EthereumTransactionLegacyTransactionSignature (335) */
    interface EthereumTransactionLegacyTransactionSignature extends Struct {
        readonly v: u64;
        readonly r: H256;
        readonly s: H256;
    }

    /** @name EthereumTransactionEip2930Eip2930Transaction (337) */
    interface EthereumTransactionEip2930Eip2930Transaction extends Struct {
        readonly chainId: u64;
        readonly nonce: U256;
        readonly gasPrice: U256;
        readonly gasLimit: U256;
        readonly action: EthereumTransactionLegacyTransactionAction;
        readonly value: U256;
        readonly input: Bytes;
        readonly accessList: Vec<EthereumTransactionEip2930AccessListItem>;
        readonly signature: EthereumTransactionEip2930TransactionSignature;
    }

    /** @name EthereumTransactionEip2930AccessListItem (339) */
    interface EthereumTransactionEip2930AccessListItem extends Struct {
        readonly address: H160;
        readonly storageKeys: Vec<H256>;
    }

    /** @name EthereumTransactionEip2930TransactionSignature (340) */
    interface EthereumTransactionEip2930TransactionSignature extends Struct {
        readonly oddYParity: bool;
        readonly r: H256;
        readonly s: H256;
    }

    /** @name EthereumTransactionEip1559Eip1559Transaction (341) */
    interface EthereumTransactionEip1559Eip1559Transaction extends Struct {
        readonly chainId: u64;
        readonly nonce: U256;
        readonly maxPriorityFeePerGas: U256;
        readonly maxFeePerGas: U256;
        readonly gasLimit: U256;
        readonly action: EthereumTransactionLegacyTransactionAction;
        readonly value: U256;
        readonly input: Bytes;
        readonly accessList: Vec<EthereumTransactionEip2930AccessListItem>;
        readonly signature: EthereumTransactionEip2930TransactionSignature;
    }

    /** @name EthereumTransactionEip7702Eip7702Transaction (342) */
    interface EthereumTransactionEip7702Eip7702Transaction extends Struct {
        readonly chainId: u64;
        readonly nonce: U256;
        readonly maxPriorityFeePerGas: U256;
        readonly maxFeePerGas: U256;
        readonly gasLimit: U256;
        readonly destination: EthereumTransactionLegacyTransactionAction;
        readonly value: U256;
        readonly data: Bytes;
        readonly accessList: Vec<EthereumTransactionEip2930AccessListItem>;
        readonly authorizationList: Vec<EthereumTransactionEip7702AuthorizationListItem>;
        readonly signature: EthereumTransactionEip2930TransactionSignature;
    }

    /** @name EthereumTransactionEip7702AuthorizationListItem (344) */
    interface EthereumTransactionEip7702AuthorizationListItem extends Struct {
        readonly chainId: u64;
        readonly address: H160;
        readonly nonce: U256;
        readonly signature: EthereumTransactionEip2930MalleableTransactionSignature;
    }

    /** @name EthereumTransactionEip2930MalleableTransactionSignature (345) */
    interface EthereumTransactionEip2930MalleableTransactionSignature extends Struct {
        readonly oddYParity: bool;
        readonly r: H256;
        readonly s: H256;
    }

    /** @name PalletEvmCall (346) */
    interface PalletEvmCall extends Enum {
        readonly isWithdraw: boolean;
        readonly asWithdraw: {
            readonly address: H160;
            readonly value: u128;
        } & Struct;
        readonly isCall: boolean;
        readonly asCall: {
            readonly source: H160;
            readonly target: H160;
            readonly input: Bytes;
            readonly value: U256;
            readonly gasLimit: u64;
            readonly maxFeePerGas: U256;
            readonly maxPriorityFeePerGas: Option<U256>;
            readonly nonce: Option<U256>;
            readonly accessList: Vec<ITuple<[H160, Vec<H256>]>>;
            readonly authorizationList: Vec<EthereumTransactionEip7702AuthorizationListItem>;
        } & Struct;
        readonly isCreate: boolean;
        readonly asCreate: {
            readonly source: H160;
            readonly init: Bytes;
            readonly value: U256;
            readonly gasLimit: u64;
            readonly maxFeePerGas: U256;
            readonly maxPriorityFeePerGas: Option<U256>;
            readonly nonce: Option<U256>;
            readonly accessList: Vec<ITuple<[H160, Vec<H256>]>>;
            readonly authorizationList: Vec<EthereumTransactionEip7702AuthorizationListItem>;
        } & Struct;
        readonly isCreate2: boolean;
        readonly asCreate2: {
            readonly source: H160;
            readonly init: Bytes;
            readonly salt: H256;
            readonly value: U256;
            readonly gasLimit: u64;
            readonly maxFeePerGas: U256;
            readonly maxPriorityFeePerGas: Option<U256>;
            readonly nonce: Option<U256>;
            readonly accessList: Vec<ITuple<[H160, Vec<H256>]>>;
            readonly authorizationList: Vec<EthereumTransactionEip7702AuthorizationListItem>;
        } & Struct;
        readonly type: 'Withdraw' | 'Call' | 'Create' | 'Create2';
    }

    /** @name PalletDynamicFeeCall (350) */
    interface PalletDynamicFeeCall extends Enum {
        readonly isNoteMinGasPriceTarget: boolean;
        readonly asNoteMinGasPriceTarget: {
            readonly target: U256;
        } & Struct;
        readonly type: 'NoteMinGasPriceTarget';
    }

    /** @name PalletBaseFeeCall (351) */
    interface PalletBaseFeeCall extends Enum {
        readonly isSetBaseFeePerGas: boolean;
        readonly asSetBaseFeePerGas: {
            readonly fee: U256;
        } & Struct;
        readonly isSetElasticity: boolean;
        readonly asSetElasticity: {
            readonly elasticity: Permill;
        } & Struct;
        readonly type: 'SetBaseFeePerGas' | 'SetElasticity';
    }

    /** @name PalletHotfixSufficientsCall (352) */
    interface PalletHotfixSufficientsCall extends Enum {
        readonly isHotfixIncAccountSufficients: boolean;
        readonly asHotfixIncAccountSufficients: {
            readonly addresses: Vec<H160>;
        } & Struct;
        readonly type: 'HotfixIncAccountSufficients';
    }

    /** @name PalletAttestationCall (354) */
    interface PalletAttestationCall extends Enum {
        readonly isSetChainAttestationInterval: boolean;
        readonly asSetChainAttestationInterval: {
            readonly chainKey: u64;
            readonly chainAttestationInterval: u64;
        } & Struct;
        readonly isSetTargetSampleSize: boolean;
        readonly asSetTargetSampleSize: {
            readonly chainKey: u64;
            readonly newTargetSampleSize: u32;
        } & Struct;
        readonly isRegisterAttestor: boolean;
        readonly asRegisterAttestor: {
            readonly chainKey: u64;
            readonly attestorId: AccountId32;
        } & Struct;
        readonly isUnregisterAttestor: boolean;
        readonly asUnregisterAttestor: {
            readonly chainKey: u64;
            readonly attestorId: AccountId32;
        } & Struct;
        readonly isSetMaxAttestors: boolean;
        readonly asSetMaxAttestors: {
            readonly chainKey: u64;
            readonly newMax: u32;
        } & Struct;
        readonly isRegisterInvulnerable: boolean;
        readonly asRegisterInvulnerable: {
            readonly chainKey: u64;
            readonly attestor: AccountId32;
        } & Struct;
        readonly isUnregisterInvulnerable: boolean;
        readonly asUnregisterInvulnerable: {
            readonly chainKey: u64;
            readonly attestor: AccountId32;
        } & Struct;
        readonly isSetMaxInvulnerables: boolean;
        readonly asSetMaxInvulnerables: {
            readonly chainKey: u64;
            readonly newMax: u32;
        } & Struct;
        readonly isCommitAttestation: boolean;
        readonly asCommitAttestation: {
            readonly attestation: AttestorPrimitivesSignedAttestation;
        } & Struct;
        readonly isSetAttestationsPerCheckpoint: boolean;
        readonly asSetAttestationsPerCheckpoint: {
            readonly chainKey: u64;
            readonly attestationsPerCheckpoint: u32;
        } & Struct;
        readonly isSetMinBondRequirement: boolean;
        readonly asSetMinBondRequirement: {
            readonly chainKey: u64;
            readonly minBondRequirement: u128;
        } & Struct;
        readonly isAttest: boolean;
        readonly asAttest: {
            readonly chainKey: u64;
            readonly blsPublicKey: U8aFixed;
            readonly proofOfPossession: U8aFixed;
        } & Struct;
        readonly isChill: boolean;
        readonly asChill: {
            readonly chainKey: u64;
            readonly attestorId: AccountId32;
        } & Struct;
        readonly isWithdrawUnbonded: boolean;
        readonly isImportCheckpoints: boolean;
        readonly asImportCheckpoints: {
            readonly chainKey: u64;
            readonly checkpoints: Vec<AttestorPrimitivesAttestationCheckpoint>;
        } & Struct;
        readonly isSetAttestationChainGenesisBlockNumber: boolean;
        readonly asSetAttestationChainGenesisBlockNumber: {
            readonly chainKey: u64;
            readonly genesisBlockNumber: u64;
        } & Struct;
        readonly isSetElectionPolicy: boolean;
        readonly asSetElectionPolicy: {
            readonly chainKey: u64;
            readonly newPolicy: PalletAttestationAttestorElectionPolicy;
        } & Struct;
        readonly isAuthorizeAttestor: boolean;
        readonly asAuthorizeAttestor: {
            readonly chainKey: u64;
            readonly attestorId: AccountId32;
        } & Struct;
        readonly isRemoveAuthorizedAttestor: boolean;
        readonly asRemoveAuthorizedAttestor: {
            readonly chainKey: u64;
            readonly attestorId: AccountId32;
        } & Struct;
        readonly isKickActiveAttestor: boolean;
        readonly asKickActiveAttestor: {
            readonly chainKey: u64;
            readonly attestorId: AccountId32;
            readonly unregister: bool;
        } & Struct;
        readonly isSetMaxCatchup: boolean;
        readonly asSetMaxCatchup: {
            readonly chainKey: u64;
            readonly maxCatchup: u32;
        } & Struct;
        readonly isForceApplyUpdates: boolean;
        readonly isRevertTo: boolean;
        readonly asRevertTo: {
            readonly chainKey: u64;
            readonly checkpointHeight: u64;
        } & Struct;
        readonly isForwardPatchCheckpoints: boolean;
        readonly asForwardPatchCheckpoints: {
            readonly chainKey: u64;
            readonly wipeSuffix: bool;
            readonly checkpoints: Vec<AttestorPrimitivesAttestationCheckpoint>;
        } & Struct;
        readonly isForceElection: boolean;
        readonly asForceElection: {
            readonly chainKey: u64;
        } & Struct;
        readonly isSetAttestorPeerKey: boolean;
        readonly asSetAttestorPeerKey: {
            readonly chainKey: u64;
            readonly publicKey: U8aFixed;
            readonly proofOfPossession: U8aFixed;
            readonly expectedPreviousKey: Option<U8aFixed>;
        } & Struct;
        readonly isSetPeerRegistrationRequired: boolean;
        readonly asSetPeerRegistrationRequired: {
            readonly chainKey: u64;
            readonly required: bool;
        } & Struct;
        readonly type:
            | 'SetChainAttestationInterval'
            | 'SetTargetSampleSize'
            | 'RegisterAttestor'
            | 'UnregisterAttestor'
            | 'SetMaxAttestors'
            | 'RegisterInvulnerable'
            | 'UnregisterInvulnerable'
            | 'SetMaxInvulnerables'
            | 'CommitAttestation'
            | 'SetAttestationsPerCheckpoint'
            | 'SetMinBondRequirement'
            | 'Attest'
            | 'Chill'
            | 'WithdrawUnbonded'
            | 'ImportCheckpoints'
            | 'SetAttestationChainGenesisBlockNumber'
            | 'SetElectionPolicy'
            | 'AuthorizeAttestor'
            | 'RemoveAuthorizedAttestor'
            | 'KickActiveAttestor'
            | 'SetMaxCatchup'
            | 'ForceApplyUpdates'
            | 'RevertTo'
            | 'ForwardPatchCheckpoints'
            | 'ForceElection'
            | 'SetAttestorPeerKey'
            | 'SetPeerRegistrationRequired';
    }

    /** @name AttestorPrimitivesSignedAttestation (355) */
    interface AttestorPrimitivesSignedAttestation extends Struct {
        readonly attestation: AttestorPrimitivesAttestationData;
        readonly signature: U8aFixed;
        readonly attestors: Vec<AccountId32>;
        readonly continuityProof: AttestorPrimitivesBlockContinuityProof;
    }

    /** @name AttestorPrimitivesAttestationData (356) */
    interface AttestorPrimitivesAttestationData extends Struct {
        readonly chainKey: u64;
        readonly headerNumber: u64;
        readonly headerHash: H256;
        readonly root: H256;
        readonly prevDigest: Option<H256>;
    }

    /** @name AttestorPrimitivesBlockContinuityProof (359) */
    interface AttestorPrimitivesBlockContinuityProof extends Struct {
        readonly lowerEndpointDigest: H256;
        readonly roots: Vec<H256>;
    }

    /** @name PalletSupportedChainsCall (362) */
    interface PalletSupportedChainsCall extends Enum {
        readonly isRegisterChain: boolean;
        readonly asRegisterChain: {
            readonly chainId: u64;
            readonly chainName: Text;
            readonly targetSampleSize: Option<u32>;
            readonly chainAttestationInterval: Option<u64>;
            readonly attestationCheckpointInterval: Option<u32>;
            readonly maxAttestors: Option<u32>;
            readonly maxInvulnerables: Option<u32>;
            readonly attestationChainGenesisBlockNumber: Option<u64>;
            readonly encoding: AttestorPrimitivesChainEncodingVersion;
            readonly maturityStrategy: Option<Text>;
            readonly electionPolicy: PalletAttestationAttestorElectionPolicy;
        } & Struct;
        readonly isRemoveChain: boolean;
        readonly asRemoveChain: {
            readonly chainKey: u64;
            readonly removeCheckpoints: bool;
        } & Struct;
        readonly isSetMaturityStrategy: boolean;
        readonly asSetMaturityStrategy: {
            readonly chainKey: u64;
            readonly maturityStrategy: Text;
        } & Struct;
        readonly isSetChainName: boolean;
        readonly asSetChainName: {
            readonly chainKey: u64;
            readonly chainName: Text;
        } & Struct;
        readonly type: 'RegisterChain' | 'RemoveChain' | 'SetMaturityStrategy' | 'SetChainName';
    }

    /** @name PalletRandomnessCall (364) */
    type PalletRandomnessCall = Null;

    /** @name PalletMembershipCall (365) */
    interface PalletMembershipCall extends Enum {
        readonly isAddMember: boolean;
        readonly asAddMember: {
            readonly who: MultiAddress;
        } & Struct;
        readonly isRemoveMember: boolean;
        readonly asRemoveMember: {
            readonly who: MultiAddress;
        } & Struct;
        readonly isSwapMember: boolean;
        readonly asSwapMember: {
            readonly remove: MultiAddress;
            readonly add: MultiAddress;
        } & Struct;
        readonly isResetMembers: boolean;
        readonly asResetMembers: {
            readonly members: Vec<AccountId32>;
        } & Struct;
        readonly isChangeKey: boolean;
        readonly asChangeKey: {
            readonly new_: MultiAddress;
        } & Struct;
        readonly isSetPrime: boolean;
        readonly asSetPrime: {
            readonly who: MultiAddress;
        } & Struct;
        readonly isClearPrime: boolean;
        readonly type:
            'AddMember' | 'RemoveMember' | 'SwapMember' | 'ResetMembers' | 'ChangeKey' | 'SetPrime' | 'ClearPrime';
    }

    /** @name PalletMigrationsCall (366) */
    interface PalletMigrationsCall extends Enum {
        readonly isForceSetCursor: boolean;
        readonly asForceSetCursor: {
            readonly cursor: Option<PalletMigrationsMigrationCursor>;
        } & Struct;
        readonly isForceSetActiveCursor: boolean;
        readonly asForceSetActiveCursor: {
            readonly index: u32;
            readonly innerCursor: Option<Bytes>;
            readonly startedAt: Option<u32>;
        } & Struct;
        readonly isForceOnboardMbms: boolean;
        readonly isClearHistoric: boolean;
        readonly asClearHistoric: {
            readonly selector: PalletMigrationsHistoricCleanupSelector;
        } & Struct;
        readonly type: 'ForceSetCursor' | 'ForceSetActiveCursor' | 'ForceOnboardMbms' | 'ClearHistoric';
    }

    /** @name PalletMigrationsMigrationCursor (368) */
    interface PalletMigrationsMigrationCursor extends Enum {
        readonly isActive: boolean;
        readonly asActive: PalletMigrationsActiveCursor;
        readonly isStuck: boolean;
        readonly type: 'Active' | 'Stuck';
    }

    /** @name PalletMigrationsActiveCursor (370) */
    interface PalletMigrationsActiveCursor extends Struct {
        readonly index: u32;
        readonly innerCursor: Option<Bytes>;
        readonly startedAt: u32;
    }

    /** @name PalletMigrationsHistoricCleanupSelector (372) */
    interface PalletMigrationsHistoricCleanupSelector extends Enum {
        readonly isSpecific: boolean;
        readonly asSpecific: Vec<Bytes>;
        readonly isWildcard: boolean;
        readonly asWildcard: {
            readonly limit: Option<u32>;
            readonly previousCursor: Option<Bytes>;
        } & Struct;
        readonly type: 'Specific' | 'Wildcard';
    }

    /** @name PalletMultisigCall (374) */
    interface PalletMultisigCall extends Enum {
        readonly isAsMultiThreshold1: boolean;
        readonly asAsMultiThreshold1: {
            readonly otherSignatories: Vec<AccountId32>;
            readonly call: Call;
        } & Struct;
        readonly isAsMulti: boolean;
        readonly asAsMulti: {
            readonly threshold: u16;
            readonly otherSignatories: Vec<AccountId32>;
            readonly maybeTimepoint: Option<PalletMultisigTimepoint>;
            readonly call: Call;
            readonly maxWeight: SpWeightsWeightV2Weight;
        } & Struct;
        readonly isApproveAsMulti: boolean;
        readonly asApproveAsMulti: {
            readonly threshold: u16;
            readonly otherSignatories: Vec<AccountId32>;
            readonly maybeTimepoint: Option<PalletMultisigTimepoint>;
            readonly callHash: U8aFixed;
            readonly maxWeight: SpWeightsWeightV2Weight;
        } & Struct;
        readonly isCancelAsMulti: boolean;
        readonly asCancelAsMulti: {
            readonly threshold: u16;
            readonly otherSignatories: Vec<AccountId32>;
            readonly timepoint: PalletMultisigTimepoint;
            readonly callHash: U8aFixed;
        } & Struct;
        readonly isPokeDeposit: boolean;
        readonly asPokeDeposit: {
            readonly threshold: u16;
            readonly otherSignatories: Vec<AccountId32>;
            readonly callHash: U8aFixed;
        } & Struct;
        readonly type: 'AsMultiThreshold1' | 'AsMulti' | 'ApproveAsMulti' | 'CancelAsMulti' | 'PokeDeposit';
    }

    /** @name PalletSafeModeCall (376) */
    interface PalletSafeModeCall extends Enum {
        readonly isEnter: boolean;
        readonly isForceEnter: boolean;
        readonly isExtend: boolean;
        readonly isForceExtend: boolean;
        readonly isForceExit: boolean;
        readonly isForceSlashDeposit: boolean;
        readonly asForceSlashDeposit: {
            readonly account: AccountId32;
            readonly block: u32;
        } & Struct;
        readonly isReleaseDeposit: boolean;
        readonly asReleaseDeposit: {
            readonly account: AccountId32;
            readonly block: u32;
        } & Struct;
        readonly isForceReleaseDeposit: boolean;
        readonly asForceReleaseDeposit: {
            readonly account: AccountId32;
            readonly block: u32;
        } & Struct;
        readonly type:
            | 'Enter'
            | 'ForceEnter'
            | 'Extend'
            | 'ForceExtend'
            | 'ForceExit'
            | 'ForceSlashDeposit'
            | 'ReleaseDeposit'
            | 'ForceReleaseDeposit';
    }

    /** @name PalletTxPauseCall (377) */
    interface PalletTxPauseCall extends Enum {
        readonly isPause: boolean;
        readonly asPause: {
            readonly fullName: ITuple<[Bytes, Bytes]>;
        } & Struct;
        readonly isUnpause: boolean;
        readonly asUnpause: {
            readonly ident: ITuple<[Bytes, Bytes]>;
        } & Struct;
        readonly type: 'Pause' | 'Unpause';
    }

    /** @name PalletPreimageCall (379) */
    interface PalletPreimageCall extends Enum {
        readonly isNotePreimage: boolean;
        readonly asNotePreimage: {
            readonly bytes: Bytes;
        } & Struct;
        readonly isUnnotePreimage: boolean;
        readonly asUnnotePreimage: {
            readonly hash_: H256;
        } & Struct;
        readonly isRequestPreimage: boolean;
        readonly asRequestPreimage: {
            readonly hash_: H256;
        } & Struct;
        readonly isUnrequestPreimage: boolean;
        readonly asUnrequestPreimage: {
            readonly hash_: H256;
        } & Struct;
        readonly isEnsureUpdated: boolean;
        readonly asEnsureUpdated: {
            readonly hashes: Vec<H256>;
        } & Struct;
        readonly type: 'NotePreimage' | 'UnnotePreimage' | 'RequestPreimage' | 'UnrequestPreimage' | 'EnsureUpdated';
    }

    /** @name PalletSchedulerCall (380) */
    interface PalletSchedulerCall extends Enum {
        readonly isSchedule: boolean;
        readonly asSchedule: {
            readonly when: u32;
            readonly maybePeriodic: Option<ITuple<[u32, u32]>>;
            readonly priority: u8;
            readonly call: Call;
        } & Struct;
        readonly isCancel: boolean;
        readonly asCancel: {
            readonly when: u32;
            readonly index: u32;
        } & Struct;
        readonly isScheduleNamed: boolean;
        readonly asScheduleNamed: {
            readonly id: U8aFixed;
            readonly when: u32;
            readonly maybePeriodic: Option<ITuple<[u32, u32]>>;
            readonly priority: u8;
            readonly call: Call;
        } & Struct;
        readonly isCancelNamed: boolean;
        readonly asCancelNamed: {
            readonly id: U8aFixed;
        } & Struct;
        readonly isScheduleAfter: boolean;
        readonly asScheduleAfter: {
            readonly after: u32;
            readonly maybePeriodic: Option<ITuple<[u32, u32]>>;
            readonly priority: u8;
            readonly call: Call;
        } & Struct;
        readonly isScheduleNamedAfter: boolean;
        readonly asScheduleNamedAfter: {
            readonly id: U8aFixed;
            readonly after: u32;
            readonly maybePeriodic: Option<ITuple<[u32, u32]>>;
            readonly priority: u8;
            readonly call: Call;
        } & Struct;
        readonly isSetRetry: boolean;
        readonly asSetRetry: {
            readonly task: ITuple<[u32, u32]>;
            readonly retries: u8;
            readonly period: u32;
        } & Struct;
        readonly isSetRetryNamed: boolean;
        readonly asSetRetryNamed: {
            readonly id: U8aFixed;
            readonly retries: u8;
            readonly period: u32;
        } & Struct;
        readonly isCancelRetry: boolean;
        readonly asCancelRetry: {
            readonly task: ITuple<[u32, u32]>;
        } & Struct;
        readonly isCancelRetryNamed: boolean;
        readonly asCancelRetryNamed: {
            readonly id: U8aFixed;
        } & Struct;
        readonly type:
            | 'Schedule'
            | 'Cancel'
            | 'ScheduleNamed'
            | 'CancelNamed'
            | 'ScheduleAfter'
            | 'ScheduleNamedAfter'
            | 'SetRetry'
            | 'SetRetryNamed'
            | 'CancelRetry'
            | 'CancelRetryNamed';
    }

    /** @name PalletSudoError (382) */
    interface PalletSudoError extends Enum {
        readonly isRequireSudo: boolean;
        readonly type: 'RequireSudo';
    }

    /** @name PalletUtilityError (383) */
    interface PalletUtilityError extends Enum {
        readonly isTooManyCalls: boolean;
        readonly type: 'TooManyCalls';
    }

    /** @name PalletProxyProxyDefinition (386) */
    interface PalletProxyProxyDefinition extends Struct {
        readonly delegate: AccountId32;
        readonly proxyType: Creditcoin3RuntimeProxyFilter;
        readonly delay: u32;
    }

    /** @name PalletProxyAnnouncement (390) */
    interface PalletProxyAnnouncement extends Struct {
        readonly real: AccountId32;
        readonly callHash: H256;
        readonly height: u32;
    }

    /** @name PalletProxyError (392) */
    interface PalletProxyError extends Enum {
        readonly isTooMany: boolean;
        readonly isNotFound: boolean;
        readonly isNotProxy: boolean;
        readonly isUnproxyable: boolean;
        readonly isDuplicate: boolean;
        readonly isNoPermission: boolean;
        readonly isUnannounced: boolean;
        readonly isNoSelfProxy: boolean;
        readonly type:
            | 'TooMany'
            | 'NotFound'
            | 'NotProxy'
            | 'Unproxyable'
            | 'Duplicate'
            | 'NoPermission'
            | 'Unannounced'
            | 'NoSelfProxy';
    }

    /** @name PalletIdentityRegistration (393) */
    interface PalletIdentityRegistration extends Struct {
        readonly judgements: Vec<ITuple<[u32, PalletIdentityJudgement]>>;
        readonly deposit: u128;
        readonly info: PalletIdentityLegacyIdentityInfo;
    }

    /** @name PalletIdentityRegistrarInfo (401) */
    interface PalletIdentityRegistrarInfo extends Struct {
        readonly account: AccountId32;
        readonly fee: u128;
        readonly fields: u64;
    }

    /** @name PalletIdentityAuthorityProperties (404) */
    interface PalletIdentityAuthorityProperties extends Struct {
        readonly accountId: AccountId32;
        readonly allocation: u32;
    }

    /** @name PalletIdentityUsernameInformation (405) */
    interface PalletIdentityUsernameInformation extends Struct {
        readonly owner: AccountId32;
        readonly provider: PalletIdentityProvider;
    }

    /** @name PalletIdentityProvider (406) */
    interface PalletIdentityProvider extends Enum {
        readonly isAllocation: boolean;
        readonly isAuthorityDeposit: boolean;
        readonly asAuthorityDeposit: u128;
        readonly isSystem: boolean;
        readonly type: 'Allocation' | 'AuthorityDeposit' | 'System';
    }

    /** @name PalletIdentityError (408) */
    interface PalletIdentityError extends Enum {
        readonly isTooManySubAccounts: boolean;
        readonly isNotFound: boolean;
        readonly isNotNamed: boolean;
        readonly isEmptyIndex: boolean;
        readonly isFeeChanged: boolean;
        readonly isNoIdentity: boolean;
        readonly isStickyJudgement: boolean;
        readonly isJudgementGiven: boolean;
        readonly isInvalidJudgement: boolean;
        readonly isInvalidIndex: boolean;
        readonly isInvalidTarget: boolean;
        readonly isTooManyRegistrars: boolean;
        readonly isAlreadyClaimed: boolean;
        readonly isNotSub: boolean;
        readonly isNotOwned: boolean;
        readonly isJudgementForDifferentIdentity: boolean;
        readonly isJudgementPaymentFailed: boolean;
        readonly isInvalidSuffix: boolean;
        readonly isNotUsernameAuthority: boolean;
        readonly isNoAllocation: boolean;
        readonly isInvalidSignature: boolean;
        readonly isRequiresSignature: boolean;
        readonly isInvalidUsername: boolean;
        readonly isUsernameTaken: boolean;
        readonly isNoUsername: boolean;
        readonly isNotExpired: boolean;
        readonly isTooEarly: boolean;
        readonly isNotUnbinding: boolean;
        readonly isAlreadyUnbinding: boolean;
        readonly isInsufficientPrivileges: boolean;
        readonly type:
            | 'TooManySubAccounts'
            | 'NotFound'
            | 'NotNamed'
            | 'EmptyIndex'
            | 'FeeChanged'
            | 'NoIdentity'
            | 'StickyJudgement'
            | 'JudgementGiven'
            | 'InvalidJudgement'
            | 'InvalidIndex'
            | 'InvalidTarget'
            | 'TooManyRegistrars'
            | 'AlreadyClaimed'
            | 'NotSub'
            | 'NotOwned'
            | 'JudgementForDifferentIdentity'
            | 'JudgementPaymentFailed'
            | 'InvalidSuffix'
            | 'NotUsernameAuthority'
            | 'NoAllocation'
            | 'InvalidSignature'
            | 'RequiresSignature'
            | 'InvalidUsername'
            | 'UsernameTaken'
            | 'NoUsername'
            | 'NotExpired'
            | 'TooEarly'
            | 'NotUnbinding'
            | 'AlreadyUnbinding'
            | 'InsufficientPrivileges';
    }

    /** @name PalletFastUnstakeUnstakeRequest (409) */
    interface PalletFastUnstakeUnstakeRequest extends Struct {
        readonly stashes: Vec<ITuple<[AccountId32, u128]>>;
        readonly checked: Vec<u32>;
    }

    /** @name PalletFastUnstakeError (412) */
    interface PalletFastUnstakeError extends Enum {
        readonly isNotController: boolean;
        readonly isAlreadyQueued: boolean;
        readonly isNotFullyBonded: boolean;
        readonly isNotQueued: boolean;
        readonly isAlreadyHead: boolean;
        readonly isCallNotAllowed: boolean;
        readonly type:
            'NotController' | 'AlreadyQueued' | 'NotFullyBonded' | 'NotQueued' | 'AlreadyHead' | 'CallNotAllowed';
    }

    /** @name PalletNominationPoolsPoolMember (413) */
    interface PalletNominationPoolsPoolMember extends Struct {
        readonly poolId: u32;
        readonly points: u128;
        readonly lastRecordedRewardCounter: u128;
        readonly unbondingEras: BTreeMap<u32, u128>;
    }

    /** @name PalletNominationPoolsBondedPoolInner (418) */
    interface PalletNominationPoolsBondedPoolInner extends Struct {
        readonly commission: PalletNominationPoolsCommission;
        readonly memberCounter: u32;
        readonly points: u128;
        readonly roles: PalletNominationPoolsPoolRoles;
        readonly state: PalletNominationPoolsPoolState;
    }

    /** @name PalletNominationPoolsCommission (419) */
    interface PalletNominationPoolsCommission extends Struct {
        readonly current: Option<ITuple<[Perbill, AccountId32]>>;
        readonly max: Option<Perbill>;
        readonly changeRate: Option<PalletNominationPoolsCommissionChangeRate>;
        readonly throttleFrom: Option<u32>;
        readonly claimPermission: Option<PalletNominationPoolsCommissionClaimPermission>;
    }

    /** @name PalletNominationPoolsPoolRoles (421) */
    interface PalletNominationPoolsPoolRoles extends Struct {
        readonly depositor: AccountId32;
        readonly root: Option<AccountId32>;
        readonly nominator: Option<AccountId32>;
        readonly bouncer: Option<AccountId32>;
    }

    /** @name PalletNominationPoolsRewardPool (422) */
    interface PalletNominationPoolsRewardPool extends Struct {
        readonly lastRecordedRewardCounter: u128;
        readonly lastRecordedTotalPayouts: u128;
        readonly totalRewardsClaimed: u128;
        readonly totalCommissionPending: u128;
        readonly totalCommissionClaimed: u128;
    }

    /** @name PalletNominationPoolsSubPools (423) */
    interface PalletNominationPoolsSubPools extends Struct {
        readonly noEra: PalletNominationPoolsUnbondPool;
        readonly withEra: BTreeMap<u32, PalletNominationPoolsUnbondPool>;
    }

    /** @name PalletNominationPoolsUnbondPool (424) */
    interface PalletNominationPoolsUnbondPool extends Struct {
        readonly points: u128;
        readonly balance: u128;
    }

    /** @name FrameSupportPalletId (429) */
    interface FrameSupportPalletId extends U8aFixed {}

    /** @name PalletNominationPoolsError (430) */
    interface PalletNominationPoolsError extends Enum {
        readonly isPoolNotFound: boolean;
        readonly isPoolMemberNotFound: boolean;
        readonly isRewardPoolNotFound: boolean;
        readonly isSubPoolsNotFound: boolean;
        readonly isAccountBelongsToOtherPool: boolean;
        readonly isFullyUnbonding: boolean;
        readonly isMaxUnbondingLimit: boolean;
        readonly isCannotWithdrawAny: boolean;
        readonly isMinimumBondNotMet: boolean;
        readonly isOverflowRisk: boolean;
        readonly isNotDestroying: boolean;
        readonly isNotNominator: boolean;
        readonly isNotKickerOrDestroying: boolean;
        readonly isNotOpen: boolean;
        readonly isMaxPools: boolean;
        readonly isMaxPoolMembers: boolean;
        readonly isCanNotChangeState: boolean;
        readonly isDoesNotHavePermission: boolean;
        readonly isMetadataExceedsMaxLen: boolean;
        readonly isDefensive: boolean;
        readonly asDefensive: PalletNominationPoolsDefensiveError;
        readonly isPartialUnbondNotAllowedPermissionlessly: boolean;
        readonly isMaxCommissionRestricted: boolean;
        readonly isCommissionExceedsMaximum: boolean;
        readonly isCommissionExceedsGlobalMaximum: boolean;
        readonly isCommissionChangeThrottled: boolean;
        readonly isCommissionChangeRateNotAllowed: boolean;
        readonly isNoPendingCommission: boolean;
        readonly isNoCommissionCurrentSet: boolean;
        readonly isPoolIdInUse: boolean;
        readonly isInvalidPoolId: boolean;
        readonly isBondExtraRestricted: boolean;
        readonly isNothingToAdjust: boolean;
        readonly isNothingToSlash: boolean;
        readonly isSlashTooLow: boolean;
        readonly isAlreadyMigrated: boolean;
        readonly isNotMigrated: boolean;
        readonly isNotSupported: boolean;
        readonly isRestricted: boolean;
        readonly type:
            | 'PoolNotFound'
            | 'PoolMemberNotFound'
            | 'RewardPoolNotFound'
            | 'SubPoolsNotFound'
            | 'AccountBelongsToOtherPool'
            | 'FullyUnbonding'
            | 'MaxUnbondingLimit'
            | 'CannotWithdrawAny'
            | 'MinimumBondNotMet'
            | 'OverflowRisk'
            | 'NotDestroying'
            | 'NotNominator'
            | 'NotKickerOrDestroying'
            | 'NotOpen'
            | 'MaxPools'
            | 'MaxPoolMembers'
            | 'CanNotChangeState'
            | 'DoesNotHavePermission'
            | 'MetadataExceedsMaxLen'
            | 'Defensive'
            | 'PartialUnbondNotAllowedPermissionlessly'
            | 'MaxCommissionRestricted'
            | 'CommissionExceedsMaximum'
            | 'CommissionExceedsGlobalMaximum'
            | 'CommissionChangeThrottled'
            | 'CommissionChangeRateNotAllowed'
            | 'NoPendingCommission'
            | 'NoCommissionCurrentSet'
            | 'PoolIdInUse'
            | 'InvalidPoolId'
            | 'BondExtraRestricted'
            | 'NothingToAdjust'
            | 'NothingToSlash'
            | 'SlashTooLow'
            | 'AlreadyMigrated'
            | 'NotMigrated'
            | 'NotSupported'
            | 'Restricted';
    }

    /** @name PalletNominationPoolsDefensiveError (431) */
    interface PalletNominationPoolsDefensiveError extends Enum {
        readonly isNotEnoughSpaceInUnbondPool: boolean;
        readonly isPoolNotFound: boolean;
        readonly isRewardPoolNotFound: boolean;
        readonly isSubPoolsNotFound: boolean;
        readonly isBondedStashKilledPrematurely: boolean;
        readonly isDelegationUnsupported: boolean;
        readonly isSlashNotApplied: boolean;
        readonly type:
            | 'NotEnoughSpaceInUnbondPool'
            | 'PoolNotFound'
            | 'RewardPoolNotFound'
            | 'SubPoolsNotFound'
            | 'BondedStashKilledPrematurely'
            | 'DelegationUnsupported'
            | 'SlashNotApplied';
    }

    /** @name FpRpcTransactionStatus (433) */
    interface FpRpcTransactionStatus extends Struct {
        readonly transactionHash: H256;
        readonly transactionIndex: u32;
        readonly from: H160;
        readonly to: Option<H160>;
        readonly contractAddress: Option<H160>;
        readonly logs: Vec<EthereumLog>;
        readonly logsBloom: EthbloomBloom;
    }

    /** @name EthbloomBloom (436) */
    interface EthbloomBloom extends U8aFixed {}

    /** @name EthereumReceiptReceiptV4 (438) */
    interface EthereumReceiptReceiptV4 extends Enum {
        readonly isLegacy: boolean;
        readonly asLegacy: EthereumReceiptEip658ReceiptData;
        readonly isEip2930: boolean;
        readonly asEip2930: EthereumReceiptEip658ReceiptData;
        readonly isEip1559: boolean;
        readonly asEip1559: EthereumReceiptEip658ReceiptData;
        readonly isEip7702: boolean;
        readonly asEip7702: EthereumReceiptEip658ReceiptData;
        readonly type: 'Legacy' | 'Eip2930' | 'Eip1559' | 'Eip7702';
    }

    /** @name EthereumReceiptEip658ReceiptData (439) */
    interface EthereumReceiptEip658ReceiptData extends Struct {
        readonly statusCode: u8;
        readonly usedGas: U256;
        readonly logsBloom: EthbloomBloom;
        readonly logs: Vec<EthereumLog>;
    }

    /** @name EthereumBlock (440) */
    interface EthereumBlock extends Struct {
        readonly header: EthereumHeader;
        readonly transactions: Vec<EthereumTransactionTransactionV3>;
        readonly ommers: Vec<EthereumHeader>;
    }

    /** @name EthereumHeader (441) */
    interface EthereumHeader extends Struct {
        readonly parentHash: H256;
        readonly ommersHash: H256;
        readonly beneficiary: H160;
        readonly stateRoot: H256;
        readonly transactionsRoot: H256;
        readonly receiptsRoot: H256;
        readonly logsBloom: EthbloomBloom;
        readonly difficulty: U256;
        readonly number: U256;
        readonly gasLimit: U256;
        readonly gasUsed: U256;
        readonly timestamp: u64;
        readonly extraData: Bytes;
        readonly mixHash: H256;
        readonly nonce: EthereumTypesHashH64;
    }

    /** @name EthereumTypesHashH64 (442) */
    interface EthereumTypesHashH64 extends U8aFixed {}

    /** @name PalletEthereumError (447) */
    interface PalletEthereumError extends Enum {
        readonly isInvalidSignature: boolean;
        readonly isPreLogExists: boolean;
        readonly type: 'InvalidSignature' | 'PreLogExists';
    }

    /** @name PalletEvmCodeMetadata (448) */
    interface PalletEvmCodeMetadata extends Struct {
        readonly size_: u64;
        readonly hash_: H256;
    }

    /** @name PalletEvmError (450) */
    interface PalletEvmError extends Enum {
        readonly isBalanceLow: boolean;
        readonly isFeeOverflow: boolean;
        readonly isPaymentOverflow: boolean;
        readonly isWithdrawFailed: boolean;
        readonly isGasPriceTooLow: boolean;
        readonly isInvalidNonce: boolean;
        readonly isGasLimitTooLow: boolean;
        readonly isGasLimitTooHigh: boolean;
        readonly isInvalidChainId: boolean;
        readonly isInvalidSignature: boolean;
        readonly isReentrancy: boolean;
        readonly isTransactionMustComeFromEOA: boolean;
        readonly isUndefined: boolean;
        readonly isCreateOriginNotAllowed: boolean;
        readonly isAuthorizationListTooLarge: boolean;
        readonly type:
            | 'BalanceLow'
            | 'FeeOverflow'
            | 'PaymentOverflow'
            | 'WithdrawFailed'
            | 'GasPriceTooLow'
            | 'InvalidNonce'
            | 'GasLimitTooLow'
            | 'GasLimitTooHigh'
            | 'InvalidChainId'
            | 'InvalidSignature'
            | 'Reentrancy'
            | 'TransactionMustComeFromEOA'
            | 'Undefined'
            | 'CreateOriginNotAllowed'
            | 'AuthorizationListTooLarge';
    }

    /** @name PalletHotfixSufficientsError (451) */
    interface PalletHotfixSufficientsError extends Enum {
        readonly isMaxAddressCountExceeded: boolean;
        readonly type: 'MaxAddressCountExceeded';
    }

    /** @name AttestorPrimitivesAttestor (453) */
    interface AttestorPrimitivesAttestor extends Struct {
        readonly blsPublicKey: Option<U8aFixed>;
        readonly status: AttestorPrimitivesAttestorStatus;
        readonly stash: AccountId32;
    }

    /** @name AttestorPrimitivesAttestorStatus (455) */
    interface AttestorPrimitivesAttestorStatus extends Enum {
        readonly isActive: boolean;
        readonly isIdle: boolean;
        readonly isWaiting: boolean;
        readonly isLeaving: boolean;
        readonly type: 'Active' | 'Idle' | 'Waiting' | 'Leaving';
    }

    /** @name PalletAttestationRetiredAttestorBlsKeyEntry (457) */
    interface PalletAttestationRetiredAttestorBlsKeyEntry extends Struct {
        readonly blsPublicKey: U8aFixed;
        readonly purgeAtEra: u32;
        readonly stash: AccountId32;
    }

    /** @name PalletAttestationLedgerAttestorLedger (463) */
    interface PalletAttestationLedgerAttestorLedger extends Struct {
        readonly stash: AccountId32;
        readonly totalStaked: Compact<u128>;
        readonly active: Compact<u128>;
        readonly unlocking: Vec<PalletAttestationLedgerUnlockChunk>;
    }

    /** @name PalletAttestationLedgerUnlockChunk (465) */
    interface PalletAttestationLedgerUnlockChunk extends Struct {
        readonly value: Compact<u128>;
        readonly era: Compact<u32>;
    }

    /** @name PalletAttestationClearOrRevertRemovedChainCleanupPhase (467) */
    interface PalletAttestationClearOrRevertRemovedChainCleanupPhase extends Enum {
        readonly isChillAttestors: boolean;
        readonly asChillAttestors: Option<Bytes>;
        readonly isRetiredKeys: boolean;
        readonly isBlsKeyOwners: boolean;
        readonly isInvulnerables: boolean;
        readonly isPeerKeys: boolean;
        readonly isPeerKeyOwners: boolean;
        readonly isKickedAttestors: boolean;
        readonly type:
            | 'ChillAttestors'
            | 'RetiredKeys'
            | 'BlsKeyOwners'
            | 'Invulnerables'
            | 'PeerKeys'
            | 'PeerKeyOwners'
            | 'KickedAttestors';
    }

    /** @name PalletAttestationClearOrRevertCheckpointPruningState (468) */
    interface PalletAttestationClearOrRevertCheckpointPruningState extends Struct {
        readonly stopHeight: u64;
        readonly nextPivot: u64;
    }

    /** @name PalletAttestationError (469) */
    interface PalletAttestationError extends Enum {
        readonly isAlreadyAttestor: boolean;
        readonly isAttestorListFull: boolean;
        readonly isAddressNotAttestor: boolean;
        readonly isInvulnerableListFull: boolean;
        readonly isMaxInvulnerablesCannotBeChanged: boolean;
        readonly isAddressIsNotInvulnerable: boolean;
        readonly isInvalidAttestation: boolean;
        readonly isNoPreviousDigest: boolean;
        readonly isAttestationExists: boolean;
        readonly isChainNotSupported: boolean;
        readonly isInvalidBlsPublicKey: boolean;
        readonly isInvalidBlsSignature: boolean;
        readonly isInvalidProofOfPossession: boolean;
        readonly isCheckpointCreationError: boolean;
        readonly isLastCheckpointEmpty: boolean;
        readonly isCheckpointWidthIsZero: boolean;
        readonly isCheckpointingQueueDrained: boolean;
        readonly isAttestationNotFound: boolean;
        readonly isCheckpointTargetNotFound: boolean;
        readonly isInvalidAttestorAccount: boolean;
        readonly isInsufficientBalance: boolean;
        readonly isNotStash: boolean;
        readonly isNoMoreChunks: boolean;
        readonly isNotYourAttestor: boolean;
        readonly isAlreadyBonded: boolean;
        readonly isAttestorNotIdle: boolean;
        readonly isNoSupportedChains: boolean;
        readonly isInvalidAttestationInterval: boolean;
        readonly isInvalidAttestationsPerCheckpoint: boolean;
        readonly isInvalidMaxCatchup: boolean;
        readonly isInvalidTargetSampleSize: boolean;
        readonly isInvalidMaxAttestors: boolean;
        readonly isTooManyAttestors: boolean;
        readonly isAttestationFoundWhileImporting: boolean;
        readonly isInvalidAttestationBlockNumber: boolean;
        readonly isInvalidAttestorFound: boolean;
        readonly isAttestorNotActive: boolean;
        readonly isAttestorWithInvalidPublicKey: boolean;
        readonly isMajorityNotReached: boolean;
        readonly isBlsKeyAlreadyRegistered: boolean;
        readonly isInsufficientUniqueSigners: boolean;
        readonly isRetiredAttestorPendingFull: boolean;
        readonly isAttestorAlreadyAuthorized: boolean;
        readonly isNotPreAuthorizedToRegister: boolean;
        readonly isControllerRetiredByAnotherStash: boolean;
        readonly isAttestorNotAuthorized: boolean;
        readonly isNoFinalizedAttestation: boolean;
        readonly isAttestationsAlreadyExist: boolean;
        readonly isEmptyContinuityProof: boolean;
        readonly isInvalidAttestationContinuityProof: boolean;
        readonly isInvalidAttestationContinuityProofTail: boolean;
        readonly isInvalidAttestationContinuityProofHead: boolean;
        readonly isInvalidAttestationContinuityProofBlock: boolean;
        readonly isInvalidAttestationContinuityProofBlockGenesis: boolean;
        readonly isInvalidAttestationPrevDigest: boolean;
        readonly isTooManyAttestations: boolean;
        readonly isNoSuchCheckpoint: boolean;
        readonly isLastCheckpointNotSet: boolean;
        readonly isTriedToRevertDuringOngoingReversion: boolean;
        readonly isAttestorAlreadyIdle: boolean;
        readonly isAttestorChillAlreadyScheduled: boolean;
        readonly isCheckpointMaintenanceInProgress: boolean;
        readonly isEmptyCheckpointPatch: boolean;
        readonly isCheckpointSuffixWipeTooLarge: boolean;
        readonly isTooManyAttestationsForForwardPatchClear: boolean;
        readonly isOversizedContinuityProof: boolean;
        readonly isAttestationCleanupInProgress: boolean;
        readonly isTooManyAttestationsInBlock: boolean;
        readonly isInvalidMaxInvulnerables: boolean;
        readonly isInvalidPeerKeyProof: boolean;
        readonly isPeerKeyAlreadyRegistered: boolean;
        readonly isPeerKeyNotRegistered: boolean;
        readonly isPeerKeyRegistrationChanged: boolean;
        readonly isAttestorKicked: boolean;
        readonly type:
            | 'AlreadyAttestor'
            | 'AttestorListFull'
            | 'AddressNotAttestor'
            | 'InvulnerableListFull'
            | 'MaxInvulnerablesCannotBeChanged'
            | 'AddressIsNotInvulnerable'
            | 'InvalidAttestation'
            | 'NoPreviousDigest'
            | 'AttestationExists'
            | 'ChainNotSupported'
            | 'InvalidBlsPublicKey'
            | 'InvalidBlsSignature'
            | 'InvalidProofOfPossession'
            | 'CheckpointCreationError'
            | 'LastCheckpointEmpty'
            | 'CheckpointWidthIsZero'
            | 'CheckpointingQueueDrained'
            | 'AttestationNotFound'
            | 'CheckpointTargetNotFound'
            | 'InvalidAttestorAccount'
            | 'InsufficientBalance'
            | 'NotStash'
            | 'NoMoreChunks'
            | 'NotYourAttestor'
            | 'AlreadyBonded'
            | 'AttestorNotIdle'
            | 'NoSupportedChains'
            | 'InvalidAttestationInterval'
            | 'InvalidAttestationsPerCheckpoint'
            | 'InvalidMaxCatchup'
            | 'InvalidTargetSampleSize'
            | 'InvalidMaxAttestors'
            | 'TooManyAttestors'
            | 'AttestationFoundWhileImporting'
            | 'InvalidAttestationBlockNumber'
            | 'InvalidAttestorFound'
            | 'AttestorNotActive'
            | 'AttestorWithInvalidPublicKey'
            | 'MajorityNotReached'
            | 'BlsKeyAlreadyRegistered'
            | 'InsufficientUniqueSigners'
            | 'RetiredAttestorPendingFull'
            | 'AttestorAlreadyAuthorized'
            | 'NotPreAuthorizedToRegister'
            | 'ControllerRetiredByAnotherStash'
            | 'AttestorNotAuthorized'
            | 'NoFinalizedAttestation'
            | 'AttestationsAlreadyExist'
            | 'EmptyContinuityProof'
            | 'InvalidAttestationContinuityProof'
            | 'InvalidAttestationContinuityProofTail'
            | 'InvalidAttestationContinuityProofHead'
            | 'InvalidAttestationContinuityProofBlock'
            | 'InvalidAttestationContinuityProofBlockGenesis'
            | 'InvalidAttestationPrevDigest'
            | 'TooManyAttestations'
            | 'NoSuchCheckpoint'
            | 'LastCheckpointNotSet'
            | 'TriedToRevertDuringOngoingReversion'
            | 'AttestorAlreadyIdle'
            | 'AttestorChillAlreadyScheduled'
            | 'CheckpointMaintenanceInProgress'
            | 'EmptyCheckpointPatch'
            | 'CheckpointSuffixWipeTooLarge'
            | 'TooManyAttestationsForForwardPatchClear'
            | 'OversizedContinuityProof'
            | 'AttestationCleanupInProgress'
            | 'TooManyAttestationsInBlock'
            | 'InvalidMaxInvulnerables'
            | 'InvalidPeerKeyProof'
            | 'PeerKeyAlreadyRegistered'
            | 'PeerKeyNotRegistered'
            | 'PeerKeyRegistrationChanged'
            | 'AttestorKicked';
    }

    /** @name SupportedChainsPrimitivesSupportedChain (470) */
    interface SupportedChainsPrimitivesSupportedChain extends Struct {
        readonly chainId: u64;
        readonly chainName: Bytes;
        readonly chainEncoding: AttestorPrimitivesChainEncodingVersion;
        readonly maturityStrategy: Text;
    }

    /** @name PalletSupportedChainsError (472) */
    interface PalletSupportedChainsError extends Enum {
        readonly isChainAlreadyRegistered: boolean;
        readonly isChainNotSupported: boolean;
        readonly isArithmetic: boolean;
        readonly isInvalidMaturityStrategy: boolean;
        readonly isMaturityStrategyUnchanged: boolean;
        readonly isChainNameUnchanged: boolean;
        readonly isTooManyChains: boolean;
        readonly type:
            | 'ChainAlreadyRegistered'
            | 'ChainNotSupported'
            | 'Arithmetic'
            | 'InvalidMaturityStrategy'
            | 'MaturityStrategyUnchanged'
            | 'ChainNameUnchanged'
            | 'TooManyChains';
    }

    /** @name PalletRandomnessError (476) */
    type PalletRandomnessError = Null;

    /** @name PalletMembershipError (478) */
    interface PalletMembershipError extends Enum {
        readonly isAlreadyMember: boolean;
        readonly isNotMember: boolean;
        readonly isTooManyMembers: boolean;
        readonly type: 'AlreadyMember' | 'NotMember' | 'TooManyMembers';
    }

    /** @name PalletMigrationsError (479) */
    interface PalletMigrationsError extends Enum {
        readonly isOngoing: boolean;
        readonly type: 'Ongoing';
    }

    /** @name PalletMultisigMultisig (481) */
    interface PalletMultisigMultisig extends Struct {
        readonly when: PalletMultisigTimepoint;
        readonly deposit: u128;
        readonly depositor: AccountId32;
        readonly approvals: Vec<AccountId32>;
    }

    /** @name PalletMultisigError (483) */
    interface PalletMultisigError extends Enum {
        readonly isMinimumThreshold: boolean;
        readonly isAlreadyApproved: boolean;
        readonly isNoApprovalsNeeded: boolean;
        readonly isTooFewSignatories: boolean;
        readonly isTooManySignatories: boolean;
        readonly isSignatoriesOutOfOrder: boolean;
        readonly isSenderInSignatories: boolean;
        readonly isNotFound: boolean;
        readonly isNotOwner: boolean;
        readonly isNoTimepoint: boolean;
        readonly isWrongTimepoint: boolean;
        readonly isUnexpectedTimepoint: boolean;
        readonly isMaxWeightTooLow: boolean;
        readonly isAlreadyStored: boolean;
        readonly type:
            | 'MinimumThreshold'
            | 'AlreadyApproved'
            | 'NoApprovalsNeeded'
            | 'TooFewSignatories'
            | 'TooManySignatories'
            | 'SignatoriesOutOfOrder'
            | 'SenderInSignatories'
            | 'NotFound'
            | 'NotOwner'
            | 'NoTimepoint'
            | 'WrongTimepoint'
            | 'UnexpectedTimepoint'
            | 'MaxWeightTooLow'
            | 'AlreadyStored';
    }

    /** @name PalletSafeModeError (484) */
    interface PalletSafeModeError extends Enum {
        readonly isEntered: boolean;
        readonly isExited: boolean;
        readonly isNotConfigured: boolean;
        readonly isNoDeposit: boolean;
        readonly isAlreadyDeposited: boolean;
        readonly isCannotReleaseYet: boolean;
        readonly isCurrencyError: boolean;
        readonly type:
            | 'Entered'
            | 'Exited'
            | 'NotConfigured'
            | 'NoDeposit'
            | 'AlreadyDeposited'
            | 'CannotReleaseYet'
            | 'CurrencyError';
    }

    /** @name PalletTxPauseError (485) */
    interface PalletTxPauseError extends Enum {
        readonly isIsPaused: boolean;
        readonly isIsUnpaused: boolean;
        readonly isUnpausable: boolean;
        readonly isNotFound: boolean;
        readonly type: 'IsPaused' | 'IsUnpaused' | 'Unpausable' | 'NotFound';
    }

    /** @name PalletPreimageOldRequestStatus (488) */
    interface PalletPreimageOldRequestStatus extends Enum {
        readonly isUnrequested: boolean;
        readonly asUnrequested: {
            readonly deposit: ITuple<[AccountId32, u128]>;
            readonly len: u32;
        } & Struct;
        readonly isRequested: boolean;
        readonly asRequested: {
            readonly deposit: Option<ITuple<[AccountId32, u128]>>;
            readonly count: u32;
            readonly len: Option<u32>;
        } & Struct;
        readonly type: 'Unrequested' | 'Requested';
    }

    /** @name PalletPreimageRequestStatus (490) */
    interface PalletPreimageRequestStatus extends Enum {
        readonly isUnrequested: boolean;
        readonly asUnrequested: {
            readonly ticket: ITuple<[AccountId32, u128]>;
            readonly len: u32;
        } & Struct;
        readonly isRequested: boolean;
        readonly asRequested: {
            readonly maybeTicket: Option<ITuple<[AccountId32, u128]>>;
            readonly count: u32;
            readonly maybeLen: Option<u32>;
        } & Struct;
        readonly type: 'Unrequested' | 'Requested';
    }

    /** @name PalletPreimageError (495) */
    interface PalletPreimageError extends Enum {
        readonly isTooBig: boolean;
        readonly isAlreadyNoted: boolean;
        readonly isNotAuthorized: boolean;
        readonly isNotNoted: boolean;
        readonly isRequested: boolean;
        readonly isNotRequested: boolean;
        readonly isTooMany: boolean;
        readonly isTooFew: boolean;
        readonly type:
            | 'TooBig'
            | 'AlreadyNoted'
            | 'NotAuthorized'
            | 'NotNoted'
            | 'Requested'
            | 'NotRequested'
            | 'TooMany'
            | 'TooFew';
    }

    /** @name PalletSchedulerScheduled (498) */
    interface PalletSchedulerScheduled extends Struct {
        readonly maybeId: Option<U8aFixed>;
        readonly priority: u8;
        readonly call: FrameSupportPreimagesBounded;
        readonly maybePeriodic: Option<ITuple<[u32, u32]>>;
        readonly origin: Creditcoin3RuntimeOriginCaller;
    }

    /** @name FrameSupportPreimagesBounded (499) */
    interface FrameSupportPreimagesBounded extends Enum {
        readonly isLegacy: boolean;
        readonly asLegacy: {
            readonly hash_: H256;
        } & Struct;
        readonly isInline: boolean;
        readonly asInline: Bytes;
        readonly isLookup: boolean;
        readonly asLookup: {
            readonly hash_: H256;
            readonly len: u32;
        } & Struct;
        readonly type: 'Legacy' | 'Inline' | 'Lookup';
    }

    /** @name SpRuntimeBlakeTwo256 (500) */
    type SpRuntimeBlakeTwo256 = Null;

    /** @name PalletSchedulerRetryConfig (503) */
    interface PalletSchedulerRetryConfig extends Struct {
        readonly totalRetries: u8;
        readonly remaining: u8;
        readonly period: u32;
    }

    /** @name PalletSchedulerError (504) */
    interface PalletSchedulerError extends Enum {
        readonly isFailedToSchedule: boolean;
        readonly isNotFound: boolean;
        readonly isTargetBlockNumberInPast: boolean;
        readonly isRescheduleNoChange: boolean;
        readonly isNamed: boolean;
        readonly type: 'FailedToSchedule' | 'NotFound' | 'TargetBlockNumberInPast' | 'RescheduleNoChange' | 'Named';
    }

    /** @name Creditcoin3RuntimeCheckSender (507) */
    type Creditcoin3RuntimeCheckSender = Null;

    /** @name FrameSystemExtensionsCheckSpecVersion (508) */
    type FrameSystemExtensionsCheckSpecVersion = Null;

    /** @name FrameSystemExtensionsCheckTxVersion (509) */
    type FrameSystemExtensionsCheckTxVersion = Null;

    /** @name FrameSystemExtensionsCheckGenesis (510) */
    type FrameSystemExtensionsCheckGenesis = Null;

    /** @name FrameSystemExtensionsCheckNonce (513) */
    interface FrameSystemExtensionsCheckNonce extends Compact<u32> {}

    /** @name FrameSystemExtensionsCheckWeight (514) */
    type FrameSystemExtensionsCheckWeight = Null;

    /** @name PalletTransactionPaymentChargeTransactionPayment (515) */
    interface PalletTransactionPaymentChargeTransactionPayment extends Compact<u128> {}

    /** @name FrameMetadataHashExtensionCheckMetadataHash (516) */
    interface FrameMetadataHashExtensionCheckMetadataHash extends Struct {
        readonly mode: FrameMetadataHashExtensionMode;
    }

    /** @name FrameMetadataHashExtensionMode (517) */
    interface FrameMetadataHashExtensionMode extends Enum {
        readonly isDisabled: boolean;
        readonly isEnabled: boolean;
        readonly type: 'Disabled' | 'Enabled';
    }

    /** @name PalletAttestationExtensionsPrevalidateAttestationCommit (518) */
    type PalletAttestationExtensionsPrevalidateAttestationCommit = Null;

    /** @name FrameSystemExtensionsWeightReclaim (519) */
    type FrameSystemExtensionsWeightReclaim = Null;

    /** @name Creditcoin3RuntimeRuntime (521) */
    type Creditcoin3RuntimeRuntime = Null;
} // declare module
