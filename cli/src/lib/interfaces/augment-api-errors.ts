// Auto-generated via `yarn polkadot-types-from-chain`, do not edit
/* eslint-disable */

// import type lookup before we augment - in some environments
// this is required to allow for ambient/previous definitions
import '@polkadot/api-base/types/errors';

import type { ApiTypes, AugmentedError } from '@polkadot/api-base/types';

export type __AugmentedError<ApiType extends ApiTypes> = AugmentedError<ApiType>;

declare module '@polkadot/api-base/types/errors' {
    interface AugmentedErrors<ApiType extends ApiTypes> {
        attestation: {
            /**
             * The call the urnegister_invulnerable failed because the address is not invulnerable
             **/
            AddressIsNotInvulnerable: AugmentedError<ApiType>;
            /**
             * the address supplied is not currently registered as an attestor
             **/
            AddressNotAttestor: AugmentedError<ApiType>;
            /**
             * The AccountId supplied has already been registered
             **/
            AlreadyAttestor: AugmentedError<ApiType>;
            AlreadyBonded: AugmentedError<ApiType>;
            /**
             * A `revert_to`/removal cleanup (attestation cursor or checkpoint pruning) is still
             * draining for this chain; commits are rejected so cleanup can't collaterally delete a
             * new attestation or checkpoint.
             **/
            AttestationCleanupInProgress: AugmentedError<ApiType>;
            AttestationExists: AugmentedError<ApiType>;
            AttestationFoundWhileImporting: AugmentedError<ApiType>;
            AttestationNotFound: AugmentedError<ApiType>;
            AttestationsAlreadyExist: AugmentedError<ApiType>;
            AttestorAlreadyAuthorized: AugmentedError<ApiType>;
            /**
             * Attestor is already idle and cannot chill again.
             **/
            AttestorAlreadyIdle: AugmentedError<ApiType>;
            /**
             * A voluntary chill is already scheduled for this attestor.
             **/
            AttestorChillAlreadyScheduled: AugmentedError<ApiType>;
            /**
             * The controller was kicked by an operator and cannot register or attest again until its
             * cooldown ends.
             **/
            AttestorKicked: AugmentedError<ApiType>;
            /**
             * The attestor list is at the max size allowed by the current configuration
             **/
            AttestorListFull: AugmentedError<ApiType>;
            AttestorNotActive: AugmentedError<ApiType>;
            AttestorNotAuthorized: AugmentedError<ApiType>;
            AttestorNotIdle: AugmentedError<ApiType>;
            AttestorWithInvalidPublicKey: AugmentedError<ApiType>;
            /**
             * The BLS public key supplied is already registered to another attestor controller
             * on this chain (active or retired). BLS keys must be unique per chain so the
             * aggregation quorum reflects independent signers.
             **/
            BlsKeyAlreadyRegistered: AugmentedError<ApiType>;
            /**
             * The chain is not supported
             **/
            ChainNotSupported: AugmentedError<ApiType>;
            CheckpointCreationError: AugmentedError<ApiType>;
            CheckpointingQueueDrained: AugmentedError<ApiType>;
            /**
             * Checkpoint pruning, checkpoint clearing, or bucket clearing is already in progress for this chain.
             **/
            CheckpointMaintenanceInProgress: AugmentedError<ApiType>;
            /**
             * No longer returned: the suffix above the patch tip is drained across blocks. Kept so
             * later variants keep their SCALE index.
             **/
            CheckpointSuffixWipeTooLarge: AugmentedError<ApiType>;
            CheckpointTargetNotFound: AugmentedError<ApiType>;
            CheckpointWidthIsZero: AugmentedError<ApiType>;
            /**
             * `register_attestor` targeted a controller account whose retired BLS-key protection is
             * still live and owned by a different stash. Clearing it would prematurely release that
             * stash's BLS-key claim, so the registration is rejected.
             **/
            ControllerRetiredByAnotherStash: AugmentedError<ApiType>;
            /**
             * Operator forward patch contained no checkpoints.
             **/
            EmptyCheckpointPatch: AugmentedError<ApiType>;
            EmptyContinuityProof: AugmentedError<ApiType>;
            /**
             * The EVM address is already registered to a different attestor on this chain.
             **/
            EvmAddressAlreadyRegistered: AugmentedError<ApiType>;
            InsufficientBalance: AugmentedError<ApiType>;
            /**
             * The attestation lists enough distinct controller accounts but they map to fewer
             * distinct BLS public keys than the threshold. Without this check a single BLS
             * signer could satisfy the threshold by being aliased under multiple controller
             * accounts.
             **/
            InsufficientUniqueSigners: AugmentedError<ApiType>;
            /**
             * The call to attest_block failed, the block's cryptographic committments were invalid
             **/
            InvalidAttestation: AugmentedError<ApiType>;
            InvalidAttestationBlockNumber: AugmentedError<ApiType>;
            InvalidAttestationContinuityProof: AugmentedError<ApiType>;
            InvalidAttestationContinuityProofBlock: AugmentedError<ApiType>;
            InvalidAttestationContinuityProofBlockGenesis: AugmentedError<ApiType>;
            InvalidAttestationContinuityProofHead: AugmentedError<ApiType>;
            InvalidAttestationContinuityProofTail: AugmentedError<ApiType>;
            /**
             * Tried to set attestation interval to zero, or above `MaxChainAttestationInterval`.
             **/
            InvalidAttestationInterval: AugmentedError<ApiType>;
            InvalidAttestationPrevDigest: AugmentedError<ApiType>;
            /**
             * Tried to set attestations per checkpoint to zero, or above the runtime-level
             * `MaxAttestationCheckpointInterval` ceiling. That ceiling keeps the interval-driven
             * part of `commit_attestation`'s dispatch weight within the `Normal` block budget.
             **/
            InvalidAttestationsPerCheckpoint: AugmentedError<ApiType>;
            InvalidAttestorAccount: AugmentedError<ApiType>;
            InvalidAttestorFound: AugmentedError<ApiType>;
            InvalidBlsPublicKey: AugmentedError<ApiType>;
            InvalidBlsSignature: AugmentedError<ApiType>;
            /**
             * The submitted EVM proof-of-possession did not recover to the claimed address over the
             * domain-separated registration digest (bad signature, wrong key, or wrong binding).
             **/
            InvalidEvmProofOfPossession: AugmentedError<ApiType>;
            /**
             * Tried to set per-chain `MaxAttestors` above the runtime-level `MaxAttestationNodes`
             * ceiling, to zero, or below the chain's registered or active attestor count. The
             * ceiling is what `commit_attestation`'s benchmarked weight bound is measured against,
             * so a per-chain value above it would undercharge weight.
             **/
            InvalidMaxAttestors: AugmentedError<ApiType>;
            /**
             * Tried to set `MaxCatchup` to zero, below the attestation interval, or above the
             * runtime-level `MaxCatchupCeiling`.
             **/
            InvalidMaxCatchup: AugmentedError<ApiType>;
            /**
             * Tried to set per-chain `MaxInvulnerables` to zero or above the runtime-level
             * `MaxAttestationNodes` ceiling. Mirrors [`Error::InvalidMaxAttestors`].
             **/
            InvalidMaxInvulnerables: AugmentedError<ApiType>;
            InvalidPeerKeyProof: AugmentedError<ApiType>;
            InvalidProofOfPossession: AugmentedError<ApiType>;
            InvalidTargetSampleSize: AugmentedError<ApiType>;
            /**
             * The invulnerable list is full
             **/
            InvulnerableListFull: AugmentedError<ApiType>;
            LastCheckpointEmpty: AugmentedError<ApiType>;
            LastCheckpointNotSet: AugmentedError<ApiType>;
            MajorityNotReached: AugmentedError<ApiType>;
            /**
             * The call to set_max_invulnerables, most likely because the current list is longer than the new requested maximum
             **/
            MaxInvulnerablesCannotBeChanged: AugmentedError<ApiType>;
            NoFinalizedAttestation: AugmentedError<ApiType>;
            NoMoreChunks: AugmentedError<ApiType>;
            NoPreviousDigest: AugmentedError<ApiType>;
            NoSuchCheckpoint: AugmentedError<ApiType>;
            NoSupportedChains: AugmentedError<ApiType>;
            /**
             * `register_attestor` was called under `AuthorizedOnly` without a prior `authorize_attestor`
             * for this attestor controller account.
             **/
            NotPreAuthorizedToRegister: AugmentedError<ApiType>;
            NotStash: AugmentedError<ApiType>;
            NotYourAttestor: AugmentedError<ApiType>;
            OversizedContinuityProof: AugmentedError<ApiType>;
            PeerKeyAlreadyRegistered: AugmentedError<ApiType>;
            PeerKeyNotRegistered: AugmentedError<ApiType>;
            PeerKeyRegistrationChanged: AugmentedError<ApiType>;
            /**
             * Too many retired attestor key entries are queued for this stash
             **/
            RetiredAttestorPendingFull: AugmentedError<ApiType>;
            /**
             * No longer constructed — `do_revert_to` now defers leftover rows to a cursor instead
             * of failing. Kept so this doesn't shift the SCALE index of variants below it.
             **/
            TooManyAttestations: AugmentedError<ApiType>;
            /**
             * No longer returned: leftover attestations are drained across blocks. Kept so later
             * variants keep their SCALE index.
             **/
            TooManyAttestationsForForwardPatchClear: AugmentedError<ApiType>;
            /**
             * The chain already received [`Config::MaxAttestationsPerBlock`] attestations this block.
             **/
            TooManyAttestationsInBlock: AugmentedError<ApiType>;
            /**
             * A `commit_attestation` payload carried more attestor accounts than the per-chain
             * `MaxAttestors` ceiling. The attestor list is iterated and stored, and dispatch weight
             * is bounded by `MaxAttestors`, so an over-long list is both a weight under-accounting
             * and a storage-bloat vector. Rejected before any expensive BLS work.
             **/
            TooManyAttestors: AugmentedError<ApiType>;
            TriedToRevertDuringOngoingReversion: AugmentedError<ApiType>;
            /**
             * The claimed EVM address is the zero address.
             **/
            ZeroEvmAddress: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        babe: {
            /**
             * A given equivocation report is valid but already previously reported.
             **/
            DuplicateOffenceReport: AugmentedError<ApiType>;
            /**
             * Submitted configuration is invalid.
             **/
            InvalidConfiguration: AugmentedError<ApiType>;
            /**
             * An equivocation proof provided as part of an equivocation report is invalid.
             **/
            InvalidEquivocationProof: AugmentedError<ApiType>;
            /**
             * A key ownership proof provided as part of an equivocation report is invalid.
             **/
            InvalidKeyOwnershipProof: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        balances: {
            /**
             * Beneficiary account must pre-exist.
             **/
            DeadAccount: AugmentedError<ApiType>;
            /**
             * The delta cannot be zero.
             **/
            DeltaZero: AugmentedError<ApiType>;
            /**
             * Value too low to create account due to existential deposit.
             **/
            ExistentialDeposit: AugmentedError<ApiType>;
            /**
             * A vesting schedule already exists for this account.
             **/
            ExistingVestingSchedule: AugmentedError<ApiType>;
            /**
             * Transfer/payment would kill account.
             **/
            Expendability: AugmentedError<ApiType>;
            /**
             * Balance too low to send value.
             **/
            InsufficientBalance: AugmentedError<ApiType>;
            /**
             * The issuance cannot be modified since it is already deactivated.
             **/
            IssuanceDeactivated: AugmentedError<ApiType>;
            /**
             * Account liquidity restrictions prevent withdrawal.
             **/
            LiquidityRestrictions: AugmentedError<ApiType>;
            /**
             * Number of freezes exceed `MaxFreezes`.
             **/
            TooManyFreezes: AugmentedError<ApiType>;
            /**
             * Number of holds exceed `VariantCountOf<T::RuntimeHoldReason>`.
             **/
            TooManyHolds: AugmentedError<ApiType>;
            /**
             * Number of named reserves exceed `MaxReserves`.
             **/
            TooManyReserves: AugmentedError<ApiType>;
            /**
             * Vesting balance too high to send value.
             **/
            VestingBalance: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        ethereum: {
            /**
             * Signature is invalid.
             **/
            InvalidSignature: AugmentedError<ApiType>;
            /**
             * Pre-log is present, therefore transact is not allowed.
             **/
            PreLogExists: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        evm: {
            /**
             * The EIP-7702 authorization list exceeds the maximum number of entries.
             **/
            AuthorizationListTooLarge: AugmentedError<ApiType>;
            /**
             * Not enough balance to perform action
             **/
            BalanceLow: AugmentedError<ApiType>;
            /**
             * Address not allowed to deploy contracts either via CREATE or CALL(CREATE).
             **/
            CreateOriginNotAllowed: AugmentedError<ApiType>;
            /**
             * Calculating total fee overflowed
             **/
            FeeOverflow: AugmentedError<ApiType>;
            /**
             * Gas limit is too high.
             **/
            GasLimitTooHigh: AugmentedError<ApiType>;
            /**
             * Gas limit is too low.
             **/
            GasLimitTooLow: AugmentedError<ApiType>;
            /**
             * Gas price is too low.
             **/
            GasPriceTooLow: AugmentedError<ApiType>;
            /**
             * The chain id is invalid.
             **/
            InvalidChainId: AugmentedError<ApiType>;
            /**
             * Nonce is invalid
             **/
            InvalidNonce: AugmentedError<ApiType>;
            /**
             * the signature is invalid.
             **/
            InvalidSignature: AugmentedError<ApiType>;
            /**
             * Calculating total payment overflowed
             **/
            PaymentOverflow: AugmentedError<ApiType>;
            /**
             * EVM reentrancy
             **/
            Reentrancy: AugmentedError<ApiType>;
            /**
             * EIP-3607,
             **/
            TransactionMustComeFromEOA: AugmentedError<ApiType>;
            /**
             * Undefined error.
             **/
            Undefined: AugmentedError<ApiType>;
            /**
             * Withdraw fee failed
             **/
            WithdrawFailed: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        fastUnstake: {
            /**
             * The provided un-staker is already in Head, and cannot deregister.
             **/
            AlreadyHead: AugmentedError<ApiType>;
            /**
             * The bonded account has already been queued.
             **/
            AlreadyQueued: AugmentedError<ApiType>;
            /**
             * The call is not allowed at this point because the pallet is not active.
             **/
            CallNotAllowed: AugmentedError<ApiType>;
            /**
             * The provided Controller account was not found.
             *
             * This means that the given account is not bonded.
             **/
            NotController: AugmentedError<ApiType>;
            /**
             * The bonded account has active unlocking chunks.
             **/
            NotFullyBonded: AugmentedError<ApiType>;
            /**
             * The provided un-staker is not in the `Queue`.
             **/
            NotQueued: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        grandpa: {
            /**
             * Attempt to signal GRANDPA change with one already pending.
             **/
            ChangePending: AugmentedError<ApiType>;
            /**
             * A given equivocation report is valid but already previously reported.
             **/
            DuplicateOffenceReport: AugmentedError<ApiType>;
            /**
             * An equivocation proof provided as part of an equivocation report is invalid.
             **/
            InvalidEquivocationProof: AugmentedError<ApiType>;
            /**
             * A key ownership proof provided as part of an equivocation report is invalid.
             **/
            InvalidKeyOwnershipProof: AugmentedError<ApiType>;
            /**
             * Attempt to signal GRANDPA pause when the authority set isn't live
             * (either paused or already pending pause).
             **/
            PauseFailed: AugmentedError<ApiType>;
            /**
             * Attempt to signal GRANDPA resume when the authority set isn't paused
             * (either live or already pending resume).
             **/
            ResumeFailed: AugmentedError<ApiType>;
            /**
             * Cannot signal forced change so soon after last.
             **/
            TooSoon: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        hotfixSufficients: {
            /**
             * Maximum address count exceeded
             **/
            MaxAddressCountExceeded: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        identity: {
            /**
             * Account ID is already named.
             **/
            AlreadyClaimed: AugmentedError<ApiType>;
            /**
             * The username cannot be unbound because it is already unbinding.
             **/
            AlreadyUnbinding: AugmentedError<ApiType>;
            /**
             * Empty index.
             **/
            EmptyIndex: AugmentedError<ApiType>;
            /**
             * Fee is changed.
             **/
            FeeChanged: AugmentedError<ApiType>;
            /**
             * The action cannot be performed because of insufficient privileges (e.g. authority
             * trying to unbind a username provided by the system).
             **/
            InsufficientPrivileges: AugmentedError<ApiType>;
            /**
             * The index is invalid.
             **/
            InvalidIndex: AugmentedError<ApiType>;
            /**
             * Invalid judgement.
             **/
            InvalidJudgement: AugmentedError<ApiType>;
            /**
             * The signature on a username was not valid.
             **/
            InvalidSignature: AugmentedError<ApiType>;
            /**
             * The provided suffix is too long.
             **/
            InvalidSuffix: AugmentedError<ApiType>;
            /**
             * The target is invalid.
             **/
            InvalidTarget: AugmentedError<ApiType>;
            /**
             * The username does not meet the requirements.
             **/
            InvalidUsername: AugmentedError<ApiType>;
            /**
             * The provided judgement was for a different identity.
             **/
            JudgementForDifferentIdentity: AugmentedError<ApiType>;
            /**
             * Judgement given.
             **/
            JudgementGiven: AugmentedError<ApiType>;
            /**
             * Error that occurs when there is an issue paying for judgement.
             **/
            JudgementPaymentFailed: AugmentedError<ApiType>;
            /**
             * The authority cannot allocate any more usernames.
             **/
            NoAllocation: AugmentedError<ApiType>;
            /**
             * No identity found.
             **/
            NoIdentity: AugmentedError<ApiType>;
            /**
             * The username cannot be forcefully removed because it can still be accepted.
             **/
            NotExpired: AugmentedError<ApiType>;
            /**
             * Account isn't found.
             **/
            NotFound: AugmentedError<ApiType>;
            /**
             * Account isn't named.
             **/
            NotNamed: AugmentedError<ApiType>;
            /**
             * Sub-account isn't owned by sender.
             **/
            NotOwned: AugmentedError<ApiType>;
            /**
             * Sender is not a sub-account.
             **/
            NotSub: AugmentedError<ApiType>;
            /**
             * The username cannot be removed because it is not unbinding.
             **/
            NotUnbinding: AugmentedError<ApiType>;
            /**
             * The sender does not have permission to issue a username.
             **/
            NotUsernameAuthority: AugmentedError<ApiType>;
            /**
             * The requested username does not exist.
             **/
            NoUsername: AugmentedError<ApiType>;
            /**
             * Setting this username requires a signature, but none was provided.
             **/
            RequiresSignature: AugmentedError<ApiType>;
            /**
             * Sticky judgement.
             **/
            StickyJudgement: AugmentedError<ApiType>;
            /**
             * The username cannot be removed because it's still in the grace period.
             **/
            TooEarly: AugmentedError<ApiType>;
            /**
             * Maximum amount of registrars reached. Cannot add any more.
             **/
            TooManyRegistrars: AugmentedError<ApiType>;
            /**
             * Too many subs-accounts.
             **/
            TooManySubAccounts: AugmentedError<ApiType>;
            /**
             * The username is already taken.
             **/
            UsernameTaken: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        imOnline: {
            /**
             * Duplicated heartbeat.
             **/
            DuplicatedHeartbeat: AugmentedError<ApiType>;
            /**
             * Non existent public key.
             **/
            InvalidKey: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        maintenanceOperators: {
            /**
             * Already a member.
             **/
            AlreadyMember: AugmentedError<ApiType>;
            /**
             * Not a member.
             **/
            NotMember: AugmentedError<ApiType>;
            /**
             * Too many members.
             **/
            TooManyMembers: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        multiBlockMigrations: {
            /**
             * The operation cannot complete since some MBMs are ongoing.
             **/
            Ongoing: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        multisig: {
            /**
             * Call is already approved by this signatory.
             **/
            AlreadyApproved: AugmentedError<ApiType>;
            /**
             * The data to be stored is already stored.
             **/
            AlreadyStored: AugmentedError<ApiType>;
            /**
             * The maximum weight information provided was too low.
             **/
            MaxWeightTooLow: AugmentedError<ApiType>;
            /**
             * Threshold must be 2 or greater.
             **/
            MinimumThreshold: AugmentedError<ApiType>;
            /**
             * Call doesn't need any (more) approvals.
             **/
            NoApprovalsNeeded: AugmentedError<ApiType>;
            /**
             * Multisig operation not found in storage.
             **/
            NotFound: AugmentedError<ApiType>;
            /**
             * No timepoint was given, yet the multisig operation is already underway.
             **/
            NoTimepoint: AugmentedError<ApiType>;
            /**
             * Only the account that originally created the multisig is able to cancel it or update
             * its deposits.
             **/
            NotOwner: AugmentedError<ApiType>;
            /**
             * The sender was contained in the other signatories; it shouldn't be.
             **/
            SenderInSignatories: AugmentedError<ApiType>;
            /**
             * The signatories were provided out of order; they should be ordered.
             **/
            SignatoriesOutOfOrder: AugmentedError<ApiType>;
            /**
             * There are too few signatories in the list.
             **/
            TooFewSignatories: AugmentedError<ApiType>;
            /**
             * There are too many signatories in the list.
             **/
            TooManySignatories: AugmentedError<ApiType>;
            /**
             * A timepoint was given, yet no multisig operation is underway.
             **/
            UnexpectedTimepoint: AugmentedError<ApiType>;
            /**
             * A different timepoint was given to the multisig operation that is underway.
             **/
            WrongTimepoint: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        nominationPools: {
            /**
             * An account is already delegating in another pool. An account may only belong to one
             * pool at a time.
             **/
            AccountBelongsToOtherPool: AugmentedError<ApiType>;
            /**
             * The pool or member delegation has already migrated to delegate stake.
             **/
            AlreadyMigrated: AugmentedError<ApiType>;
            /**
             * Bonding extra is restricted to the exact pending reward amount.
             **/
            BondExtraRestricted: AugmentedError<ApiType>;
            /**
             * The pools state cannot be changed.
             **/
            CanNotChangeState: AugmentedError<ApiType>;
            /**
             * None of the funds can be withdrawn yet because the bonding duration has not passed.
             **/
            CannotWithdrawAny: AugmentedError<ApiType>;
            /**
             * The submitted changes to commission change rate are not allowed.
             **/
            CommissionChangeRateNotAllowed: AugmentedError<ApiType>;
            /**
             * Not enough blocks have surpassed since the last commission update.
             **/
            CommissionChangeThrottled: AugmentedError<ApiType>;
            /**
             * The supplied commission exceeds global maximum commission.
             **/
            CommissionExceedsGlobalMaximum: AugmentedError<ApiType>;
            /**
             * The supplied commission exceeds the max allowed commission.
             **/
            CommissionExceedsMaximum: AugmentedError<ApiType>;
            /**
             * Some error occurred that should never happen. This should be reported to the
             * maintainers.
             **/
            Defensive: AugmentedError<ApiType>;
            /**
             * The caller does not have adequate permissions.
             **/
            DoesNotHavePermission: AugmentedError<ApiType>;
            /**
             * The member is fully unbonded (and thus cannot access the bonded and reward pool
             * anymore to, for example, collect rewards).
             **/
            FullyUnbonding: AugmentedError<ApiType>;
            /**
             * Pool id provided is not correct/usable.
             **/
            InvalidPoolId: AugmentedError<ApiType>;
            /**
             * The pool's max commission cannot be set higher than the existing value.
             **/
            MaxCommissionRestricted: AugmentedError<ApiType>;
            /**
             * Too many members in the pool or system.
             **/
            MaxPoolMembers: AugmentedError<ApiType>;
            /**
             * The system is maxed out on pools.
             **/
            MaxPools: AugmentedError<ApiType>;
            /**
             * The member cannot unbond further chunks due to reaching the limit.
             **/
            MaxUnbondingLimit: AugmentedError<ApiType>;
            /**
             * Metadata exceeds [`Config::MaxMetadataLen`]
             **/
            MetadataExceedsMaxLen: AugmentedError<ApiType>;
            /**
             * The amount does not meet the minimum bond to either join or create a pool.
             *
             * The depositor can never unbond to a value less than `Pallet::depositor_min_bond`. The
             * caller does not have nominating permissions for the pool. Members can never unbond to a
             * value below `MinJoinBond`.
             **/
            MinimumBondNotMet: AugmentedError<ApiType>;
            /**
             * No commission current has been set.
             **/
            NoCommissionCurrentSet: AugmentedError<ApiType>;
            /**
             * There is no pending commission to claim.
             **/
            NoPendingCommission: AugmentedError<ApiType>;
            /**
             * A pool must be in [`PoolState::Destroying`] in order for the depositor to unbond or for
             * other members to be permissionlessly unbonded.
             **/
            NotDestroying: AugmentedError<ApiType>;
            /**
             * No imbalance in the ED deposit for the pool.
             **/
            NothingToAdjust: AugmentedError<ApiType>;
            /**
             * No slash pending that can be applied to the member.
             **/
            NothingToSlash: AugmentedError<ApiType>;
            /**
             * Either a) the caller cannot make a valid kick or b) the pool is not destroying.
             **/
            NotKickerOrDestroying: AugmentedError<ApiType>;
            /**
             * The pool or member delegation has not migrated yet to delegate stake.
             **/
            NotMigrated: AugmentedError<ApiType>;
            /**
             * The caller does not have nominating permissions for the pool.
             **/
            NotNominator: AugmentedError<ApiType>;
            /**
             * The pool is not open to join
             **/
            NotOpen: AugmentedError<ApiType>;
            /**
             * This call is not allowed in the current state of the pallet.
             **/
            NotSupported: AugmentedError<ApiType>;
            /**
             * The transaction could not be executed due to overflow risk for the pool.
             **/
            OverflowRisk: AugmentedError<ApiType>;
            /**
             * Partial unbonding now allowed permissionlessly.
             **/
            PartialUnbondNotAllowedPermissionlessly: AugmentedError<ApiType>;
            /**
             * Pool id currently in use.
             **/
            PoolIdInUse: AugmentedError<ApiType>;
            /**
             * An account is not a member.
             **/
            PoolMemberNotFound: AugmentedError<ApiType>;
            /**
             * A (bonded) pool id does not exist.
             **/
            PoolNotFound: AugmentedError<ApiType>;
            /**
             * Account is restricted from participation in pools. This may happen if the account is
             * staking in another way already.
             **/
            Restricted: AugmentedError<ApiType>;
            /**
             * A reward pool does not exist. In all cases this is a system logic error.
             **/
            RewardPoolNotFound: AugmentedError<ApiType>;
            /**
             * The slash amount is too low to be applied.
             **/
            SlashTooLow: AugmentedError<ApiType>;
            /**
             * A sub pool does not exist.
             **/
            SubPoolsNotFound: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        operators: {
            /**
             * Already a member.
             **/
            AlreadyMember: AugmentedError<ApiType>;
            /**
             * Not a member.
             **/
            NotMember: AugmentedError<ApiType>;
            /**
             * Too many members.
             **/
            TooManyMembers: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        proxy: {
            /**
             * Account is already a proxy.
             **/
            Duplicate: AugmentedError<ApiType>;
            /**
             * Call may not be made by proxy because it may escalate its privileges.
             **/
            NoPermission: AugmentedError<ApiType>;
            /**
             * Cannot add self as proxy.
             **/
            NoSelfProxy: AugmentedError<ApiType>;
            /**
             * Proxy registration not found.
             **/
            NotFound: AugmentedError<ApiType>;
            /**
             * Sender is not a proxy of the account to be proxied.
             **/
            NotProxy: AugmentedError<ApiType>;
            /**
             * There are too many proxies registered or too many announcements pending.
             **/
            TooMany: AugmentedError<ApiType>;
            /**
             * Announcement, if made at all, was made too recently.
             **/
            Unannounced: AugmentedError<ApiType>;
            /**
             * A call which is incompatible with the proxy type's filter was attempted.
             **/
            Unproxyable: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        randomness: {
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        safeMode: {
            /**
             * The account already has a deposit reserved and can therefore not enter or extend again.
             **/
            AlreadyDeposited: AugmentedError<ApiType>;
            /**
             * This deposit cannot be released yet.
             **/
            CannotReleaseYet: AugmentedError<ApiType>;
            /**
             * An error from the underlying `Currency`.
             **/
            CurrencyError: AugmentedError<ApiType>;
            /**
             * The safe-mode is (already or still) entered.
             **/
            Entered: AugmentedError<ApiType>;
            /**
             * The safe-mode is (already or still) exited.
             **/
            Exited: AugmentedError<ApiType>;
            /**
             * There is no balance reserved.
             **/
            NoDeposit: AugmentedError<ApiType>;
            /**
             * This functionality of the pallet is disabled by the configuration.
             **/
            NotConfigured: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        session: {
            /**
             * Registered duplicate key.
             **/
            DuplicatedKey: AugmentedError<ApiType>;
            /**
             * Invalid ownership proof.
             **/
            InvalidProof: AugmentedError<ApiType>;
            /**
             * Key setting account is not live, so it's impossible to associate keys.
             **/
            NoAccount: AugmentedError<ApiType>;
            /**
             * No associated validator ID for account.
             **/
            NoAssociatedValidatorId: AugmentedError<ApiType>;
            /**
             * No keys are associated with this account.
             **/
            NoKeys: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        staking: {
            /**
             * Stash is already bonded.
             **/
            AlreadyBonded: AugmentedError<ApiType>;
            /**
             * Rewards for this era have already been claimed for this validator.
             **/
            AlreadyClaimed: AugmentedError<ApiType>;
            /**
             * The stake of this account is already migrated to `Fungible` holds.
             **/
            AlreadyMigrated: AugmentedError<ApiType>;
            /**
             * Controller is already paired.
             **/
            AlreadyPaired: AugmentedError<ApiType>;
            /**
             * Internal state has become somehow corrupted and the operation cannot continue.
             **/
            BadState: AugmentedError<ApiType>;
            /**
             * A nomination target was supplied that was blocked or otherwise not a validator.
             **/
            BadTarget: AugmentedError<ApiType>;
            /**
             * Some bound is not met.
             **/
            BoundNotMet: AugmentedError<ApiType>;
            /**
             * The user has enough bond and thus cannot be chilled forcefully by an external person.
             **/
            CannotChillOther: AugmentedError<ApiType>;
            /**
             * Stash could not be reaped as other pallet might depend on it.
             **/
            CannotReapStash: AugmentedError<ApiType>;
            /**
             * Cannot reset a ledger.
             **/
            CannotRestoreLedger: AugmentedError<ApiType>;
            /**
             * Commission is too low. Must be at least `MinCommission`.
             **/
            CommissionTooLow: AugmentedError<ApiType>;
            /**
             * Used when attempting to use deprecated controller account logic.
             **/
            ControllerDeprecated: AugmentedError<ApiType>;
            /**
             * Duplicate index.
             **/
            DuplicateIndex: AugmentedError<ApiType>;
            /**
             * Targets cannot be empty.
             **/
            EmptyTargets: AugmentedError<ApiType>;
            /**
             * Attempting to target a stash that still has funds.
             **/
            FundedTarget: AugmentedError<ApiType>;
            /**
             * Incorrect previous history depth input provided.
             **/
            IncorrectHistoryDepth: AugmentedError<ApiType>;
            /**
             * Incorrect number of slashing spans provided.
             **/
            IncorrectSlashingSpans: AugmentedError<ApiType>;
            /**
             * Cannot have a validator or nominator role, with value less than the minimum defined by
             * governance (see `MinValidatorBond` and `MinNominatorBond`). If unbonding is the
             * intention, `chill` first to remove one's role as validator/nominator.
             **/
            InsufficientBond: AugmentedError<ApiType>;
            /**
             * Invalid era to reward.
             **/
            InvalidEraToReward: AugmentedError<ApiType>;
            /**
             * Invalid number of nominations.
             **/
            InvalidNumberOfNominations: AugmentedError<ApiType>;
            /**
             * No nominators exist on this page.
             **/
            InvalidPage: AugmentedError<ApiType>;
            /**
             * Slash record index out of bounds.
             **/
            InvalidSlashIndex: AugmentedError<ApiType>;
            /**
             * Can not schedule more unlock chunks.
             **/
            NoMoreChunks: AugmentedError<ApiType>;
            /**
             * Not a controller account.
             **/
            NotController: AugmentedError<ApiType>;
            /**
             * Not enough funds available to withdraw.
             **/
            NotEnoughFunds: AugmentedError<ApiType>;
            /**
             * Items are not sorted and unique.
             **/
            NotSortedAndUnique: AugmentedError<ApiType>;
            /**
             * Not a stash account.
             **/
            NotStash: AugmentedError<ApiType>;
            /**
             * Can not rebond without unlocking chunks.
             **/
            NoUnlockChunk: AugmentedError<ApiType>;
            /**
             * Account is restricted from participation in staking. This may happen if the account is
             * staking in another way already, such as via pool.
             **/
            Restricted: AugmentedError<ApiType>;
            /**
             * Provided reward destination is not allowed.
             **/
            RewardDestinationRestricted: AugmentedError<ApiType>;
            /**
             * There are too many nominators in the system. Governance needs to adjust the staking
             * settings to keep things safe for the runtime.
             **/
            TooManyNominators: AugmentedError<ApiType>;
            /**
             * Too many nomination targets supplied.
             **/
            TooManyTargets: AugmentedError<ApiType>;
            /**
             * There are too many validator candidates in the system. Governance needs to adjust the
             * staking settings to keep things safe for the runtime.
             **/
            TooManyValidators: AugmentedError<ApiType>;
            /**
             * Operation not allowed for virtual stakers.
             **/
            VirtualStakerNotAllowed: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        sudo: {
            /**
             * Sender must be the Sudo account.
             **/
            RequireSudo: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        supportedChains: {
            /**
             * Math overflow/underflow
             **/
            Arithmetic: AugmentedError<ApiType>;
            /**
             * The chain is already registered
             **/
            ChainAlreadyRegistered: AugmentedError<ApiType>;
            /**
             * The chain already carries the requested name. Rejected rather than applied as a
             * no-op so that every `ChainNameSet` event stands for a real change.
             **/
            ChainNameUnchanged: AugmentedError<ApiType>;
            /**
             * The chain is not supported
             **/
            ChainNotSupported: AugmentedError<ApiType>;
            /**
             * Maturity strategy doesn't match one in the expected set
             **/
            InvalidMaturityStrategy: AugmentedError<ApiType>;
            /**
             * The chain already uses the requested maturity strategy. Rejected rather than applied
             * as a no-op so that every `MaturityStrategySet` event stands for a real change: the
             * event is the operator-facing record that a restart of the chain's attestors and
             * archivers is due, and a no-op write would call for a restart that is not needed.
             **/
            MaturityStrategyUnchanged: AugmentedError<ApiType>;
            /**
             * [`Config::MaxSupportedChains`] chains are already registered. Remove one before
             * registering another.
             **/
            TooManyChains: AugmentedError<ApiType>;
            /**
             * Another chain is, or once was, bound to this write-ability chain key. Keys are unique
             * across chains, since attestor EVM keys are shared across chains, and a binding outlives
             * a re-key or `remove_chain`.
             **/
            WriteAbilityChainKeyInUse: AugmentedError<ApiType>;
            /**
             * The chain's write-ability chain key cannot change while message attestation is enabled
             * for it. Disable attestation first (re-submit the current key with `false`), then change
             * the key.
             **/
            WriteAbilityChainKeyLocked: AugmentedError<ApiType>;
            /**
             * The key is another chain's default key (24 leading zero bytes). A chain without a
             * config runs on `bytes32(chain_key)`, so only that chain may be given such a key.
             **/
            WriteAbilityChainKeyReserved: AugmentedError<ApiType>;
            /**
             * The Outbox discovery-registry address is the zero address. A zero registry cannot be
             * resolved by the attestor/relayer (it reads as "not registered"), so setting it via the
             * operator path is rejected to fail loudly instead of silently disabling registry-based
             * resolution for the chain.
             *
             * Appended after `ZeroWriteAbilityChainKey` rather than inserted where it's introduced
             * above: `DispatchError::Module` carries the pallet-error byte by declaration order, so
             * inserting mid-enum would have shifted it and made older metadata / operator tooling
             * misreport a rejected `set_write_ability_config` as this error instead.
             **/
            ZeroOutboxDiscoveryAddress: AugmentedError<ApiType>;
            /**
             * The Outbox Factory address is the zero address. A zero factory cannot be resolved by the
             * attestor/relayer (it reads as "not registered"), so setting it via the operator path is
             * rejected to fail loudly instead of silently disabling write-ability for the chain.
             **/
            ZeroOutboxFactoryAddress: AugmentedError<ApiType>;
            /**
             * The write-ability chain key is all zero bytes. It is bound into every `messageHash`, so a
             * zero key would break cross-chain attestation; rejected to fail loudly at configuration time.
             **/
            ZeroWriteAbilityChainKey: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        system: {
            /**
             * The origin filter prevent the call to be dispatched.
             **/
            CallFiltered: AugmentedError<ApiType>;
            /**
             * Failed to extract the runtime version from the new runtime.
             *
             * Either calling `Core_version` or decoding `RuntimeVersion` failed.
             **/
            FailedToExtractRuntimeVersion: AugmentedError<ApiType>;
            /**
             * The name of specification does not match between the current runtime
             * and the new runtime.
             **/
            InvalidSpecName: AugmentedError<ApiType>;
            /**
             * A multi-block migration is ongoing and prevents the current code from being replaced.
             **/
            MultiBlockMigrationsOngoing: AugmentedError<ApiType>;
            /**
             * Suicide called when the account has non-default composite data.
             **/
            NonDefaultComposite: AugmentedError<ApiType>;
            /**
             * There is a non-zero reference count preventing the account from being purged.
             **/
            NonZeroRefCount: AugmentedError<ApiType>;
            /**
             * No upgrade authorized.
             **/
            NothingAuthorized: AugmentedError<ApiType>;
            /**
             * The specification version is not allowed to decrease between the current runtime
             * and the new runtime.
             **/
            SpecVersionNeedsToIncrease: AugmentedError<ApiType>;
            /**
             * The submitted code is not authorized.
             **/
            Unauthorized: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        txPause: {
            /**
             * The call is paused.
             **/
            IsPaused: AugmentedError<ApiType>;
            /**
             * The call is unpaused.
             **/
            IsUnpaused: AugmentedError<ApiType>;
            NotFound: AugmentedError<ApiType>;
            /**
             * The call is whitelisted and cannot be paused.
             **/
            Unpausable: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        utility: {
            /**
             * Too many calls batched.
             **/
            TooManyCalls: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
        voterList: {
            /**
             * A error in the list interface implementation.
             **/
            List: AugmentedError<ApiType>;
            /**
             * Could not update a node, because the pallet is locked.
             **/
            Locked: AugmentedError<ApiType>;
            /**
             * Generic error
             **/
            [key: string]: AugmentedError<ApiType>;
        };
    } // AugmentedErrors
} // declare module
