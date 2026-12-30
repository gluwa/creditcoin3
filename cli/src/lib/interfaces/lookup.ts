// Auto-generated via `yarn polkadot-types-from-defs`, do not edit
/* eslint-disable */

/* eslint-disable sort-keys */

export default {
    /**
     * Lookup3: frame_system::AccountInfo<Nonce, pallet_balances::types::AccountData<Balance>>
     **/
    FrameSystemAccountInfo: {
        nonce: 'u32',
        consumers: 'u32',
        providers: 'u32',
        sufficients: 'u32',
        data: 'PalletBalancesAccountData',
    },
    /**
     * Lookup5: pallet_balances::types::AccountData<Balance>
     **/
    PalletBalancesAccountData: {
        free: 'u128',
        reserved: 'u128',
        frozen: 'u128',
        flags: 'u128',
    },
    /**
     * Lookup9: frame_support::dispatch::PerDispatchClass<sp_weights::weight_v2::Weight>
     **/
    FrameSupportDispatchPerDispatchClassWeight: {
        normal: 'SpWeightsWeightV2Weight',
        operational: 'SpWeightsWeightV2Weight',
        mandatory: 'SpWeightsWeightV2Weight',
    },
    /**
     * Lookup10: sp_weights::weight_v2::Weight
     **/
    SpWeightsWeightV2Weight: {
        refTime: 'Compact<u64>',
        proofSize: 'Compact<u64>',
    },
    /**
     * Lookup15: sp_runtime::generic::digest::Digest
     **/
    SpRuntimeDigest: {
        logs: 'Vec<SpRuntimeDigestDigestItem>',
    },
    /**
     * Lookup17: sp_runtime::generic::digest::DigestItem
     **/
    SpRuntimeDigestDigestItem: {
        _enum: {
            Other: 'Bytes',
            __Unused1: 'Null',
            __Unused2: 'Null',
            __Unused3: 'Null',
            Consensus: '([u8;4],Bytes)',
            Seal: '([u8;4],Bytes)',
            PreRuntime: '([u8;4],Bytes)',
            __Unused7: 'Null',
            RuntimeEnvironmentUpdated: 'Null',
        },
    },
    /**
     * Lookup20: frame_system::EventRecord<creditcoin3_runtime::RuntimeEvent, primitive_types::H256>
     **/
    FrameSystemEventRecord: {
        phase: 'FrameSystemPhase',
        event: 'Event',
        topics: 'Vec<H256>',
    },
    /**
     * Lookup22: frame_system::pallet::Event<T>
     **/
    FrameSystemEvent: {
        _enum: {
            ExtrinsicSuccess: {
                dispatchInfo: 'FrameSystemDispatchEventInfo',
            },
            ExtrinsicFailed: {
                dispatchError: 'SpRuntimeDispatchError',
                dispatchInfo: 'FrameSystemDispatchEventInfo',
            },
            CodeUpdated: 'Null',
            NewAccount: {
                account: 'AccountId32',
            },
            KilledAccount: {
                account: 'AccountId32',
            },
            Remarked: {
                _alias: {
                    hash_: 'hash',
                },
                sender: 'AccountId32',
                hash_: 'H256',
            },
            UpgradeAuthorized: {
                codeHash: 'H256',
                checkVersion: 'bool',
            },
            RejectedInvalidAuthorizedUpgrade: {
                codeHash: 'H256',
                error: 'SpRuntimeDispatchError',
            },
        },
    },
    /**
     * Lookup23: frame_system::DispatchEventInfo
     **/
    FrameSystemDispatchEventInfo: {
        weight: 'SpWeightsWeightV2Weight',
        class: 'FrameSupportDispatchDispatchClass',
        paysFee: 'FrameSupportDispatchPays',
    },
    /**
     * Lookup24: frame_support::dispatch::DispatchClass
     **/
    FrameSupportDispatchDispatchClass: {
        _enum: ['Normal', 'Operational', 'Mandatory'],
    },
    /**
     * Lookup25: frame_support::dispatch::Pays
     **/
    FrameSupportDispatchPays: {
        _enum: ['Yes', 'No'],
    },
    /**
     * Lookup26: sp_runtime::DispatchError
     **/
    SpRuntimeDispatchError: {
        _enum: {
            Other: 'Null',
            CannotLookup: 'Null',
            BadOrigin: 'Null',
            Module: 'SpRuntimeModuleError',
            ConsumerRemaining: 'Null',
            NoProviders: 'Null',
            TooManyConsumers: 'Null',
            Token: 'SpRuntimeTokenError',
            Arithmetic: 'SpArithmeticArithmeticError',
            Transactional: 'SpRuntimeTransactionalError',
            Exhausted: 'Null',
            Corruption: 'Null',
            Unavailable: 'Null',
            RootNotAllowed: 'Null',
            Trie: 'SpRuntimeProvingTrieTrieError',
        },
    },
    /**
     * Lookup27: sp_runtime::ModuleError
     **/
    SpRuntimeModuleError: {
        index: 'u8',
        error: '[u8;4]',
    },
    /**
     * Lookup28: sp_runtime::TokenError
     **/
    SpRuntimeTokenError: {
        _enum: [
            'FundsUnavailable',
            'OnlyProvider',
            'BelowMinimum',
            'CannotCreate',
            'UnknownAsset',
            'Frozen',
            'Unsupported',
            'CannotCreateHold',
            'NotExpendable',
            'Blocked',
        ],
    },
    /**
     * Lookup29: sp_arithmetic::ArithmeticError
     **/
    SpArithmeticArithmeticError: {
        _enum: ['Underflow', 'Overflow', 'DivisionByZero'],
    },
    /**
     * Lookup30: sp_runtime::TransactionalError
     **/
    SpRuntimeTransactionalError: {
        _enum: ['LimitReached', 'NoLayer'],
    },
    /**
     * Lookup31: sp_runtime::proving_trie::TrieError
     **/
    SpRuntimeProvingTrieTrieError: {
        _enum: [
            'InvalidStateRoot',
            'IncompleteDatabase',
            'ValueAtIncompleteKey',
            'DecoderError',
            'InvalidHash',
            'DuplicateKey',
            'ExtraneousNode',
            'ExtraneousValue',
            'ExtraneousHashReference',
            'InvalidChildReference',
            'ValueMismatch',
            'IncompleteProof',
            'RootMismatch',
            'DecodeError',
        ],
    },
    /**
     * Lookup32: pallet_balances::pallet::Event<T, I>
     **/
    PalletBalancesEvent: {
        _enum: {
            Endowed: {
                account: 'AccountId32',
                freeBalance: 'u128',
            },
            DustLost: {
                account: 'AccountId32',
                amount: 'u128',
            },
            Transfer: {
                from: 'AccountId32',
                to: 'AccountId32',
                amount: 'u128',
            },
            BalanceSet: {
                who: 'AccountId32',
                free: 'u128',
            },
            Reserved: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Unreserved: {
                who: 'AccountId32',
                amount: 'u128',
            },
            ReserveRepatriated: {
                from: 'AccountId32',
                to: 'AccountId32',
                amount: 'u128',
                destinationStatus: 'FrameSupportTokensMiscBalanceStatus',
            },
            Deposit: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Withdraw: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Slashed: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Minted: {
                who: 'AccountId32',
                amount: 'u128',
            },
            MintedCredit: {
                amount: 'u128',
            },
            Burned: {
                who: 'AccountId32',
                amount: 'u128',
            },
            BurnedDebt: {
                amount: 'u128',
            },
            Suspended: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Restored: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Upgraded: {
                who: 'AccountId32',
            },
            Issued: {
                amount: 'u128',
            },
            Rescinded: {
                amount: 'u128',
            },
            Locked: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Unlocked: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Frozen: {
                who: 'AccountId32',
                amount: 'u128',
            },
            Thawed: {
                who: 'AccountId32',
                amount: 'u128',
            },
            TotalIssuanceForced: {
                _alias: {
                    new_: 'new',
                },
                old: 'u128',
                new_: 'u128',
            },
            Held: {
                reason: 'Creditcoin3RuntimeRuntimeHoldReason',
                who: 'AccountId32',
                amount: 'u128',
            },
            BurnedHeld: {
                reason: 'Creditcoin3RuntimeRuntimeHoldReason',
                who: 'AccountId32',
                amount: 'u128',
            },
            TransferOnHold: {
                reason: 'Creditcoin3RuntimeRuntimeHoldReason',
                source: 'AccountId32',
                dest: 'AccountId32',
                amount: 'u128',
            },
            TransferAndHold: {
                reason: 'Creditcoin3RuntimeRuntimeHoldReason',
                source: 'AccountId32',
                dest: 'AccountId32',
                transferred: 'u128',
            },
            Released: {
                reason: 'Creditcoin3RuntimeRuntimeHoldReason',
                who: 'AccountId32',
                amount: 'u128',
            },
            Unexpected: 'PalletBalancesUnexpectedKind',
        },
    },
    /**
     * Lookup33: frame_support::traits::tokens::misc::BalanceStatus
     **/
    FrameSupportTokensMiscBalanceStatus: {
        _enum: ['Free', 'Reserved'],
    },
    /**
     * Lookup34: creditcoin3_runtime::RuntimeHoldReason
     **/
    Creditcoin3RuntimeRuntimeHoldReason: {
        _enum: {
            __Unused0: 'Null',
            __Unused1: 'Null',
            __Unused2: 'Null',
            __Unused3: 'Null',
            __Unused4: 'Null',
            Staking: 'PalletStakingPalletHoldReason',
            __Unused6: 'Null',
            Session: 'PalletSessionHoldReason',
            __Unused8: 'Null',
            __Unused9: 'Null',
            __Unused10: 'Null',
            __Unused11: 'Null',
            __Unused12: 'Null',
            __Unused13: 'Null',
            __Unused14: 'Null',
            __Unused15: 'Null',
            __Unused16: 'Null',
            __Unused17: 'Null',
            __Unused18: 'Null',
            __Unused19: 'Null',
            __Unused20: 'Null',
            __Unused21: 'Null',
            __Unused22: 'Null',
            __Unused23: 'Null',
            __Unused24: 'Null',
            __Unused25: 'Null',
            __Unused26: 'Null',
            __Unused27: 'Null',
            __Unused28: 'Null',
            __Unused29: 'Null',
            __Unused30: 'Null',
            SafeMode: 'PalletSafeModeHoldReason',
            __Unused32: 'Null',
            __Unused33: 'Null',
            Preimage: 'PalletPreimageHoldReason',
        },
    },
    /**
     * Lookup35: pallet_staking::pallet::pallet::HoldReason
     **/
    PalletStakingPalletHoldReason: {
        _enum: ['Staking'],
    },
    /**
     * Lookup36: pallet_session::pallet::HoldReason
     **/
    PalletSessionHoldReason: {
        _enum: ['Keys'],
    },
    /**
     * Lookup37: pallet_safe_mode::pallet::HoldReason
     **/
    PalletSafeModeHoldReason: {
        _enum: ['EnterOrExtend'],
    },
    /**
     * Lookup38: pallet_preimage::pallet::HoldReason
     **/
    PalletPreimageHoldReason: {
        _enum: ['Preimage'],
    },
    /**
     * Lookup39: pallet_balances::pallet::UnexpectedKind
     **/
    PalletBalancesUnexpectedKind: {
        _enum: ['BalanceUpdated', 'FailedToMutateAccount'],
    },
    /**
     * Lookup40: pallet_staking::pallet::pallet::Event<T>
     **/
    PalletStakingPalletEvent: {
        _enum: {
            EraPaid: {
                eraIndex: 'u32',
                validatorPayout: 'u128',
                remainder: 'u128',
            },
            Rewarded: {
                stash: 'AccountId32',
                dest: 'PalletStakingRewardDestination',
                amount: 'u128',
            },
            Slashed: {
                staker: 'AccountId32',
                amount: 'u128',
            },
            SlashReported: {
                validator: 'AccountId32',
                fraction: 'Perbill',
                slashEra: 'u32',
            },
            OldSlashingReportDiscarded: {
                sessionIndex: 'u32',
            },
            StakersElected: 'Null',
            Bonded: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            Unbonded: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            Withdrawn: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            Kicked: {
                nominator: 'AccountId32',
                stash: 'AccountId32',
            },
            StakingElectionFailed: 'Null',
            Chilled: {
                stash: 'AccountId32',
            },
            PayoutStarted: {
                eraIndex: 'u32',
                validatorStash: 'AccountId32',
                page: 'u32',
                next: 'Option<u32>',
            },
            ValidatorPrefsSet: {
                stash: 'AccountId32',
                prefs: 'PalletStakingValidatorPrefs',
            },
            SnapshotVotersSizeExceeded: {
                _alias: {
                    size_: 'size',
                },
                size_: 'u32',
            },
            SnapshotTargetsSizeExceeded: {
                _alias: {
                    size_: 'size',
                },
                size_: 'u32',
            },
            ForceEra: {
                mode: 'PalletStakingForcing',
            },
            ControllerBatchDeprecated: {
                failures: 'u32',
            },
            CurrencyMigrated: {
                stash: 'AccountId32',
                forceWithdraw: 'u128',
            },
        },
    },
    /**
     * Lookup41: pallet_staking::RewardDestination<sp_core::crypto::AccountId32>
     **/
    PalletStakingRewardDestination: {
        _enum: {
            Staked: 'Null',
            Stash: 'Null',
            Controller: 'Null',
            Account: 'AccountId32',
            None: 'Null',
        },
    },
    /**
     * Lookup44: pallet_staking::ValidatorPrefs
     **/
    PalletStakingValidatorPrefs: {
        commission: 'Compact<Perbill>',
        blocked: 'bool',
    },
    /**
     * Lookup46: pallet_staking::Forcing
     **/
    PalletStakingForcing: {
        _enum: ['NotForcing', 'ForceNew', 'ForceNone', 'ForceAlways'],
    },
    /**
     * Lookup47: pallet_offences::pallet::Event
     **/
    PalletOffencesEvent: {
        _enum: {
            Offence: {
                kind: '[u8;16]',
                timeslot: 'Bytes',
            },
        },
    },
    /**
     * Lookup49: pallet_session::pallet::Event<T>
     **/
    PalletSessionEvent: {
        _enum: {
            NewSession: {
                sessionIndex: 'u32',
            },
            NewQueued: 'Null',
            ValidatorDisabled: {
                validator: 'AccountId32',
            },
            ValidatorReenabled: {
                validator: 'AccountId32',
            },
        },
    },
    /**
     * Lookup50: pallet_grandpa::pallet::Event
     **/
    PalletGrandpaEvent: {
        _enum: {
            NewAuthorities: {
                authoritySet: 'Vec<(SpConsensusGrandpaAppPublic,u64)>',
            },
            Paused: 'Null',
            Resumed: 'Null',
        },
    },
    /**
     * Lookup53: sp_consensus_grandpa::app::Public
     **/
    SpConsensusGrandpaAppPublic: '[u8;32]',
    /**
     * Lookup54: pallet_im_online::pallet::Event<T>
     **/
    PalletImOnlineEvent: {
        _enum: {
            HeartbeatReceived: {
                authorityId: 'PalletImOnlineSr25519AppSr25519Public',
            },
            AllGood: 'Null',
            SomeOffline: {
                offline: 'Vec<(AccountId32,SpStakingExposure)>',
            },
        },
    },
    /**
     * Lookup55: pallet_im_online::sr25519::app_sr25519::Public
     **/
    PalletImOnlineSr25519AppSr25519Public: '[u8;32]',
    /**
     * Lookup58: sp_staking::Exposure<sp_core::crypto::AccountId32, Balance>
     **/
    SpStakingExposure: {
        total: 'Compact<u128>',
        own: 'Compact<u128>',
        others: 'Vec<SpStakingIndividualExposure>',
    },
    /**
     * Lookup61: sp_staking::IndividualExposure<sp_core::crypto::AccountId32, Balance>
     **/
    SpStakingIndividualExposure: {
        who: 'AccountId32',
        value: 'Compact<u128>',
    },
    /**
     * Lookup62: pallet_bags_list::pallet::Event<T, I>
     **/
    PalletBagsListEvent: {
        _enum: {
            Rebagged: {
                who: 'AccountId32',
                from: 'u64',
                to: 'u64',
            },
            ScoreUpdated: {
                who: 'AccountId32',
                newScore: 'u64',
            },
        },
    },
    /**
     * Lookup63: pallet_session::historical::pallet::Event<T>
     **/
    PalletSessionHistoricalPalletEvent: {
        _enum: {
            RootStored: {
                index: 'u32',
            },
            RootsPruned: {
                upTo: 'u32',
            },
        },
    },
    /**
     * Lookup64: pallet_transaction_payment::pallet::Event<T>
     **/
    PalletTransactionPaymentEvent: {
        _enum: {
            TransactionFeePaid: {
                who: 'AccountId32',
                actualFee: 'u128',
                tip: 'u128',
            },
        },
    },
    /**
     * Lookup65: pallet_sudo::pallet::Event<T>
     **/
    PalletSudoEvent: {
        _enum: {
            Sudid: {
                sudoResult: 'Result<Null, SpRuntimeDispatchError>',
            },
            KeyChanged: {
                _alias: {
                    new_: 'new',
                },
                old: 'Option<AccountId32>',
                new_: 'AccountId32',
            },
            KeyRemoved: 'Null',
            SudoAsDone: {
                sudoResult: 'Result<Null, SpRuntimeDispatchError>',
            },
        },
    },
    /**
     * Lookup69: pallet_utility::pallet::Event
     **/
    PalletUtilityEvent: {
        _enum: {
            BatchInterrupted: {
                index: 'u32',
                error: 'SpRuntimeDispatchError',
            },
            BatchCompleted: 'Null',
            BatchCompletedWithErrors: 'Null',
            ItemCompleted: 'Null',
            ItemFailed: {
                error: 'SpRuntimeDispatchError',
            },
            DispatchedAs: {
                result: 'Result<Null, SpRuntimeDispatchError>',
            },
            IfElseMainSuccess: 'Null',
            IfElseFallbackCalled: {
                mainError: 'SpRuntimeDispatchError',
            },
        },
    },
    /**
     * Lookup70: pallet_proxy::pallet::Event<T>
     **/
    PalletProxyEvent: {
        _enum: {
            ProxyExecuted: {
                result: 'Result<Null, SpRuntimeDispatchError>',
            },
            PureCreated: {
                pure: 'AccountId32',
                who: 'AccountId32',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                disambiguationIndex: 'u16',
                at: 'u32',
                extrinsicIndex: 'u32',
            },
            PureKilled: {
                pure: 'AccountId32',
                spawner: 'AccountId32',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                disambiguationIndex: 'u16',
            },
            Announced: {
                real: 'AccountId32',
                proxy: 'AccountId32',
                callHash: 'H256',
            },
            ProxyAdded: {
                delegator: 'AccountId32',
                delegatee: 'AccountId32',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                delay: 'u32',
            },
            ProxyRemoved: {
                delegator: 'AccountId32',
                delegatee: 'AccountId32',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                delay: 'u32',
            },
            DepositPoked: {
                who: 'AccountId32',
                kind: 'PalletProxyDepositKind',
                oldDeposit: 'u128',
                newDeposit: 'u128',
            },
        },
    },
    /**
     * Lookup71: creditcoin3_runtime::ProxyFilter
     **/
    Creditcoin3RuntimeProxyFilter: {
        _enum: ['All', 'NonTransfer', 'Staking', 'Timelock', 'Emergency'],
    },
    /**
     * Lookup73: pallet_proxy::DepositKind
     **/
    PalletProxyDepositKind: {
        _enum: ['Proxies', 'Announcements'],
    },
    /**
     * Lookup74: pallet_identity::pallet::Event<T>
     **/
    PalletIdentityEvent: {
        _enum: {
            IdentitySet: {
                who: 'AccountId32',
            },
            IdentityCleared: {
                who: 'AccountId32',
                deposit: 'u128',
            },
            IdentityKilled: {
                who: 'AccountId32',
                deposit: 'u128',
            },
            JudgementRequested: {
                who: 'AccountId32',
                registrarIndex: 'u32',
            },
            JudgementUnrequested: {
                who: 'AccountId32',
                registrarIndex: 'u32',
            },
            JudgementGiven: {
                target: 'AccountId32',
                registrarIndex: 'u32',
            },
            RegistrarAdded: {
                registrarIndex: 'u32',
            },
            SubIdentityAdded: {
                sub: 'AccountId32',
                main: 'AccountId32',
                deposit: 'u128',
            },
            SubIdentitiesSet: {
                main: 'AccountId32',
                numberOfSubs: 'u32',
                newDeposit: 'u128',
            },
            SubIdentityRenamed: {
                sub: 'AccountId32',
                main: 'AccountId32',
            },
            SubIdentityRemoved: {
                sub: 'AccountId32',
                main: 'AccountId32',
                deposit: 'u128',
            },
            SubIdentityRevoked: {
                sub: 'AccountId32',
                main: 'AccountId32',
                deposit: 'u128',
            },
            AuthorityAdded: {
                authority: 'AccountId32',
            },
            AuthorityRemoved: {
                authority: 'AccountId32',
            },
            UsernameSet: {
                who: 'AccountId32',
                username: 'Bytes',
            },
            UsernameQueued: {
                who: 'AccountId32',
                username: 'Bytes',
                expiration: 'u32',
            },
            PreapprovalExpired: {
                whose: 'AccountId32',
            },
            PrimaryUsernameSet: {
                who: 'AccountId32',
                username: 'Bytes',
            },
            DanglingUsernameRemoved: {
                who: 'AccountId32',
                username: 'Bytes',
            },
            UsernameUnbound: {
                username: 'Bytes',
            },
            UsernameRemoved: {
                username: 'Bytes',
            },
            UsernameKilled: {
                username: 'Bytes',
            },
        },
    },
    /**
     * Lookup76: pallet_fast_unstake::pallet::Event<T>
     **/
    PalletFastUnstakeEvent: {
        _enum: {
            Unstaked: {
                stash: 'AccountId32',
                result: 'Result<Null, SpRuntimeDispatchError>',
            },
            Slashed: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            BatchChecked: {
                eras: 'Vec<u32>',
            },
            BatchFinished: {
                _alias: {
                    size_: 'size',
                },
                size_: 'u32',
            },
            InternalError: 'Null',
        },
    },
    /**
     * Lookup78: pallet_nomination_pools::pallet::Event<T>
     **/
    PalletNominationPoolsEvent: {
        _enum: {
            Created: {
                depositor: 'AccountId32',
                poolId: 'u32',
            },
            Bonded: {
                member: 'AccountId32',
                poolId: 'u32',
                bonded: 'u128',
                joined: 'bool',
            },
            PaidOut: {
                member: 'AccountId32',
                poolId: 'u32',
                payout: 'u128',
            },
            Unbonded: {
                member: 'AccountId32',
                poolId: 'u32',
                balance: 'u128',
                points: 'u128',
                era: 'u32',
            },
            Withdrawn: {
                member: 'AccountId32',
                poolId: 'u32',
                balance: 'u128',
                points: 'u128',
            },
            Destroyed: {
                poolId: 'u32',
            },
            StateChanged: {
                poolId: 'u32',
                newState: 'PalletNominationPoolsPoolState',
            },
            MemberRemoved: {
                poolId: 'u32',
                member: 'AccountId32',
                releasedBalance: 'u128',
            },
            RolesUpdated: {
                root: 'Option<AccountId32>',
                bouncer: 'Option<AccountId32>',
                nominator: 'Option<AccountId32>',
            },
            PoolSlashed: {
                poolId: 'u32',
                balance: 'u128',
            },
            UnbondingPoolSlashed: {
                poolId: 'u32',
                era: 'u32',
                balance: 'u128',
            },
            PoolCommissionUpdated: {
                poolId: 'u32',
                current: 'Option<(Perbill,AccountId32)>',
            },
            PoolMaxCommissionUpdated: {
                poolId: 'u32',
                maxCommission: 'Perbill',
            },
            PoolCommissionChangeRateUpdated: {
                poolId: 'u32',
                changeRate: 'PalletNominationPoolsCommissionChangeRate',
            },
            PoolCommissionClaimPermissionUpdated: {
                poolId: 'u32',
                permission: 'Option<PalletNominationPoolsCommissionClaimPermission>',
            },
            PoolCommissionClaimed: {
                poolId: 'u32',
                commission: 'u128',
            },
            MinBalanceDeficitAdjusted: {
                poolId: 'u32',
                amount: 'u128',
            },
            MinBalanceExcessAdjusted: {
                poolId: 'u32',
                amount: 'u128',
            },
            MemberClaimPermissionUpdated: {
                member: 'AccountId32',
                permission: 'PalletNominationPoolsClaimPermission',
            },
            MetadataUpdated: {
                poolId: 'u32',
                caller: 'AccountId32',
            },
            PoolNominationMade: {
                poolId: 'u32',
                caller: 'AccountId32',
            },
            PoolNominatorChilled: {
                poolId: 'u32',
                caller: 'AccountId32',
            },
            GlobalParamsUpdated: {
                minJoinBond: 'u128',
                minCreateBond: 'u128',
                maxPools: 'Option<u32>',
                maxMembers: 'Option<u32>',
                maxMembersPerPool: 'Option<u32>',
                globalMaxCommission: 'Option<Perbill>',
            },
        },
    },
    /**
     * Lookup79: pallet_nomination_pools::PoolState
     **/
    PalletNominationPoolsPoolState: {
        _enum: ['Open', 'Blocked', 'Destroying'],
    },
    /**
     * Lookup82: pallet_nomination_pools::CommissionChangeRate<BlockNumber>
     **/
    PalletNominationPoolsCommissionChangeRate: {
        maxIncrease: 'Perbill',
        minDelay: 'u32',
    },
    /**
     * Lookup84: pallet_nomination_pools::CommissionClaimPermission<sp_core::crypto::AccountId32>
     **/
    PalletNominationPoolsCommissionClaimPermission: {
        _enum: {
            Permissionless: 'Null',
            Account: 'AccountId32',
        },
    },
    /**
     * Lookup85: pallet_nomination_pools::ClaimPermission
     **/
    PalletNominationPoolsClaimPermission: {
        _enum: ['Permissioned', 'PermissionlessCompound', 'PermissionlessWithdraw', 'PermissionlessAll'],
    },
    /**
     * Lookup87: pallet_ethereum::pallet::Event
     **/
    PalletEthereumEvent: {
        _enum: {
            Executed: {
                from: 'H160',
                to: 'H160',
                transactionHash: 'H256',
                exitReason: 'EvmCoreErrorExitReason',
                extraData: 'Bytes',
            },
        },
    },
    /**
     * Lookup90: evm_core::error::ExitReason
     **/
    EvmCoreErrorExitReason: {
        _enum: {
            Succeed: 'EvmCoreErrorExitSucceed',
            Error: 'EvmCoreErrorExitError',
            Revert: 'EvmCoreErrorExitRevert',
            Fatal: 'EvmCoreErrorExitFatal',
        },
    },
    /**
     * Lookup91: evm_core::error::ExitSucceed
     **/
    EvmCoreErrorExitSucceed: {
        _enum: ['Stopped', 'Returned', 'Suicided'],
    },
    /**
     * Lookup92: evm_core::error::ExitError
     **/
    EvmCoreErrorExitError: {
        _enum: {
            StackUnderflow: 'Null',
            StackOverflow: 'Null',
            InvalidJump: 'Null',
            InvalidRange: 'Null',
            DesignatedInvalid: 'Null',
            CallTooDeep: 'Null',
            CreateCollision: 'Null',
            CreateContractLimit: 'Null',
            OutOfOffset: 'Null',
            OutOfGas: 'Null',
            OutOfFund: 'Null',
            PCUnderflow: 'Null',
            CreateEmpty: 'Null',
            Other: 'Text',
            MaxNonce: 'Null',
            InvalidCode: 'u8',
        },
    },
    /**
     * Lookup96: evm_core::error::ExitRevert
     **/
    EvmCoreErrorExitRevert: {
        _enum: ['Reverted'],
    },
    /**
     * Lookup97: evm_core::error::ExitFatal
     **/
    EvmCoreErrorExitFatal: {
        _enum: {
            NotSupported: 'Null',
            UnhandledInterrupt: 'Null',
            CallErrorAsFatal: 'EvmCoreErrorExitError',
            Other: 'Text',
        },
    },
    /**
     * Lookup98: pallet_evm::pallet::Event<T>
     **/
    PalletEvmEvent: {
        _enum: {
            Log: {
                log: 'EthereumLog',
            },
            Created: {
                address: 'H160',
            },
            CreatedFailed: {
                address: 'H160',
            },
            Executed: {
                address: 'H160',
            },
            ExecutedFailed: {
                address: 'H160',
            },
        },
    },
    /**
     * Lookup99: ethereum::log::Log
     **/
    EthereumLog: {
        address: 'H160',
        topics: 'Vec<H256>',
        data: 'Bytes',
    },
    /**
     * Lookup101: pallet_base_fee::pallet::Event
     **/
    PalletBaseFeeEvent: {
        _enum: {
            NewBaseFeePerGas: {
                fee: 'U256',
            },
            BaseFeeOverflow: 'Null',
            NewElasticity: {
                elasticity: 'Permill',
            },
        },
    },
    /**
     * Lookup105: pallet_attestation::pallet::Event<T>
     **/
    PalletAttestationEvent: {
        _enum: {
            AttestorRegistered: '(u64,AccountId32)',
            AttestorUnregistered: '(u64,AccountId32)',
            InvulnerableRegistered: '(u64,AccountId32)',
            InvulnerableUnregistered: '(u64,AccountId32)',
            BlockAttested: '(u64,u64,H256)',
            CheckpointReached: '(u64,AttestorPrimitivesAttestationCheckpoint)',
            PendingTargetSampleSizeSet: '(u64,u32)',
            TargetSampleSizeChanged: '(u64,u32)',
            Bonded: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            Unbonded: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            Withdrawn: {
                stash: 'AccountId32',
                amount: 'u128',
            },
            AttestorActivated: '(u64,AccountId32,[u8;48])',
            AttestorChilled: '(u64,AccountId32)',
            AttestorsElected: {
                epoch: 'u64',
                chainKey: 'u64',
                attestors: 'Vec<AccountId32>',
            },
            MinBondRequirementUpdated: '(u64,u128)',
            AttestationIntervalChanged: '(u64,u64)',
            PendingAttestationIntervalSet: '(u64,u64)',
            CheckpointsCleared: 'u64',
            CheckpointIntervalChanged: '(u64,u32)',
            MaxCatchupChanged: '(u64,u32)',
            PendingMaxCatchupSet: '(u64,u32)',
            ClearedStorageForRemovedChain: 'u64',
            MaxAttestorsChanged: '(u64,u32)',
            AttestationChainGenesisBlockNumberSet: '(u64,u64)',
            ChangedElectionPolicy: '(u64,PalletAttestationAttestorElectionPolicy)',
            AuthorizedAttestorAdded: '(u64,AccountId32)',
            AuthorizedAttestorRemoved: '(u64,AccountId32)',
            ForcedElection: {
                chainKey: 'u64',
                epoch: 'u64',
            },
            ForcedUpdatesApplied: 'Null',
            RevertedAttestationChainTo: {
                chainKey: 'u64',
                checkpointHeight: 'u64',
                checkpointDigest: 'H256',
            },
            ForwardCheckpointPatchApplied: {
                chainKey: 'u64',
                wipedSuffix: 'bool',
                tipBlockNumber: 'u64',
            },
            AttestorPeerKeyUpdated: '(u64,AccountId32,[u8;32])',
            PeerRegistrationRequiredChanged: '(u64,bool)',
        },
    },
    /**
     * Lookup106: attestor_primitives::AttestationCheckpoint
     **/
    AttestorPrimitivesAttestationCheckpoint: {
        blockNumber: 'u64',
        digest: 'H256',
    },
    /**
     * Lookup109: pallet_attestation::pallet::AttestorElectionPolicy
     **/
    PalletAttestationAttestorElectionPolicy: {
        _enum: ['OpenToAny', 'AuthorizedOnly', 'DeniedToAll'],
    },
    /**
     * Lookup110: pallet_supported_chains::pallet::Event<T>
     **/
    PalletSupportedChainsEvent: {
        _enum: {
            ChainRegistered: {
                chainKey: 'u64',
                chainId: 'u64',
                chainName: 'Bytes',
                chainEncoding: 'AttestorPrimitivesChainEncodingVersion',
                maturityStrategy: 'Text',
            },
            ChainRemoved: {
                chainKey: 'u64',
                chainId: 'u64',
                chainName: 'Bytes',
                chainEncoding: 'AttestorPrimitivesChainEncodingVersion',
                maturityStrategy: 'Text',
            },
            MaturityStrategySet: {
                chainKey: 'u64',
                chainId: 'u64',
                maturityStrategy: 'Text',
            },
            ChainNameSet: {
                chainKey: 'u64',
                chainId: 'u64',
                oldChainName: 'Bytes',
                chainName: 'Bytes',
            },
        },
    },
    /**
     * Lookup111: attestor_primitives::ChainEncodingVersion
     **/
    AttestorPrimitivesChainEncodingVersion: {
        _enum: ['__Unused0', 'V1'],
    },
    /**
     * Lookup112: pallet_randomness::pallet::Event<T>
     **/
    PalletRandomnessEvent: {
        _enum: {
            StoreRandomnessForEpoch: {
                epochIndex: 'u64',
                randomness: '[u8;32]',
            },
        },
    },
    /**
     * Lookup113: pallet_membership::pallet::Event<T, I>
     **/
    PalletMembershipEvent: {
        _enum: ['MemberAdded', 'MemberRemoved', 'MembersSwapped', 'MembersReset', 'KeyChanged', 'Dummy'],
    },
    /**
     * Lookup114: pallet_migrations::pallet::Event<T>
     **/
    PalletMigrationsEvent: {
        _enum: {
            UpgradeStarted: {
                migrations: 'u32',
            },
            UpgradeCompleted: 'Null',
            UpgradeFailed: 'Null',
            MigrationSkipped: {
                index: 'u32',
            },
            MigrationAdvanced: {
                index: 'u32',
                took: 'u32',
            },
            MigrationCompleted: {
                index: 'u32',
                took: 'u32',
            },
            MigrationFailed: {
                index: 'u32',
                took: 'u32',
            },
            HistoricCleared: {
                nextCursor: 'Option<Bytes>',
            },
        },
    },
    /**
     * Lookup116: pallet_multisig::pallet::Event<T>
     **/
    PalletMultisigEvent: {
        _enum: {
            NewMultisig: {
                approving: 'AccountId32',
                multisig: 'AccountId32',
                callHash: '[u8;32]',
            },
            MultisigApproval: {
                approving: 'AccountId32',
                timepoint: 'PalletMultisigTimepoint',
                multisig: 'AccountId32',
                callHash: '[u8;32]',
            },
            MultisigExecuted: {
                approving: 'AccountId32',
                timepoint: 'PalletMultisigTimepoint',
                multisig: 'AccountId32',
                callHash: '[u8;32]',
                result: 'Result<Null, SpRuntimeDispatchError>',
            },
            MultisigCancelled: {
                cancelling: 'AccountId32',
                timepoint: 'PalletMultisigTimepoint',
                multisig: 'AccountId32',
                callHash: '[u8;32]',
            },
            DepositPoked: {
                who: 'AccountId32',
                callHash: '[u8;32]',
                oldDeposit: 'u128',
                newDeposit: 'u128',
            },
        },
    },
    /**
     * Lookup117: pallet_multisig::Timepoint<BlockNumber>
     **/
    PalletMultisigTimepoint: {
        height: 'u32',
        index: 'u32',
    },
    /**
     * Lookup118: pallet_safe_mode::pallet::Event<T>
     **/
    PalletSafeModeEvent: {
        _enum: {
            Entered: {
                until: 'u32',
            },
            Extended: {
                until: 'u32',
            },
            Exited: {
                reason: 'PalletSafeModeExitReason',
            },
            DepositPlaced: {
                account: 'AccountId32',
                amount: 'u128',
            },
            DepositReleased: {
                account: 'AccountId32',
                amount: 'u128',
            },
            DepositSlashed: {
                account: 'AccountId32',
                amount: 'u128',
            },
            CannotDeposit: 'Null',
            CannotRelease: 'Null',
        },
    },
    /**
     * Lookup119: pallet_safe_mode::pallet::ExitReason
     **/
    PalletSafeModeExitReason: {
        _enum: ['Timeout', 'Force'],
    },
    /**
     * Lookup120: pallet_tx_pause::pallet::Event<T>
     **/
    PalletTxPauseEvent: {
        _enum: {
            CallPaused: {
                fullName: '(Bytes,Bytes)',
            },
            CallUnpaused: {
                fullName: '(Bytes,Bytes)',
            },
        },
    },
    /**
     * Lookup124: pallet_preimage::pallet::Event<T>
     **/
    PalletPreimageEvent: {
        _enum: {
            Noted: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
            Requested: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
            Cleared: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
        },
    },
    /**
     * Lookup125: pallet_scheduler::pallet::Event<T>
     **/
    PalletSchedulerEvent: {
        _enum: {
            Scheduled: {
                when: 'u32',
                index: 'u32',
            },
            Canceled: {
                when: 'u32',
                index: 'u32',
            },
            Dispatched: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
                result: 'Result<Null, SpRuntimeDispatchError>',
            },
            RetrySet: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
                period: 'u32',
                retries: 'u8',
            },
            RetryCancelled: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
            },
            CallUnavailable: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
            },
            PeriodicFailed: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
            },
            RetryFailed: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
            },
            PermanentlyOverweight: {
                task: '(u32,u32)',
                id: 'Option<[u8;32]>',
            },
            AgendaIncomplete: {
                when: 'u32',
            },
        },
    },
    /**
     * Lookup128: frame_system::Phase
     **/
    FrameSystemPhase: {
        _enum: {
            ApplyExtrinsic: 'u32',
            Finalization: 'Null',
            Initialization: 'Null',
        },
    },
    /**
     * Lookup130: frame_system::LastRuntimeUpgradeInfo
     **/
    FrameSystemLastRuntimeUpgradeInfo: {
        specVersion: 'Compact<u32>',
        specName: 'Text',
    },
    /**
     * Lookup132: frame_system::CodeUpgradeAuthorization<T>
     **/
    FrameSystemCodeUpgradeAuthorization: {
        codeHash: 'H256',
        checkVersion: 'bool',
    },
    /**
     * Lookup133: frame_system::pallet::Call<T>
     **/
    FrameSystemCall: {
        _enum: {
            remark: {
                remark: 'Bytes',
            },
            set_heap_pages: {
                pages: 'u64',
            },
            set_code: {
                code: 'Bytes',
            },
            set_code_without_checks: {
                code: 'Bytes',
            },
            set_storage: {
                items: 'Vec<(Bytes,Bytes)>',
            },
            kill_storage: {
                _alias: {
                    keys_: 'keys',
                },
                keys_: 'Vec<Bytes>',
            },
            kill_prefix: {
                prefix: 'Bytes',
                subkeys: 'u32',
            },
            remark_with_event: {
                remark: 'Bytes',
            },
            __Unused8: 'Null',
            authorize_upgrade: {
                codeHash: 'H256',
            },
            authorize_upgrade_without_checks: {
                codeHash: 'H256',
            },
            apply_authorized_upgrade: {
                code: 'Bytes',
            },
        },
    },
    /**
     * Lookup137: frame_system::limits::BlockWeights
     **/
    FrameSystemLimitsBlockWeights: {
        baseBlock: 'SpWeightsWeightV2Weight',
        maxBlock: 'SpWeightsWeightV2Weight',
        perClass: 'FrameSupportDispatchPerDispatchClassWeightsPerClass',
    },
    /**
     * Lookup138: frame_support::dispatch::PerDispatchClass<frame_system::limits::WeightsPerClass>
     **/
    FrameSupportDispatchPerDispatchClassWeightsPerClass: {
        normal: 'FrameSystemLimitsWeightsPerClass',
        operational: 'FrameSystemLimitsWeightsPerClass',
        mandatory: 'FrameSystemLimitsWeightsPerClass',
    },
    /**
     * Lookup139: frame_system::limits::WeightsPerClass
     **/
    FrameSystemLimitsWeightsPerClass: {
        baseExtrinsic: 'SpWeightsWeightV2Weight',
        maxExtrinsic: 'Option<SpWeightsWeightV2Weight>',
        maxTotal: 'Option<SpWeightsWeightV2Weight>',
        reserved: 'Option<SpWeightsWeightV2Weight>',
    },
    /**
     * Lookup141: frame_system::limits::BlockLength
     **/
    FrameSystemLimitsBlockLength: {
        max: 'FrameSupportDispatchPerDispatchClassU32',
    },
    /**
     * Lookup142: frame_support::dispatch::PerDispatchClass<T>
     **/
    FrameSupportDispatchPerDispatchClassU32: {
        normal: 'u32',
        operational: 'u32',
        mandatory: 'u32',
    },
    /**
     * Lookup143: sp_weights::RuntimeDbWeight
     **/
    SpWeightsRuntimeDbWeight: {
        read: 'u64',
        write: 'u64',
    },
    /**
     * Lookup144: sp_version::RuntimeVersion
     **/
    SpVersionRuntimeVersion: {
        specName: 'Text',
        implName: 'Text',
        authoringVersion: 'u32',
        specVersion: 'u32',
        implVersion: 'u32',
        apis: 'Vec<([u8;8],u32)>',
        transactionVersion: 'u32',
        systemVersion: 'u8',
    },
    /**
     * Lookup149: frame_system::pallet::Error<T>
     **/
    FrameSystemError: {
        _enum: [
            'InvalidSpecName',
            'SpecVersionNeedsToIncrease',
            'FailedToExtractRuntimeVersion',
            'NonDefaultComposite',
            'NonZeroRefCount',
            'CallFiltered',
            'MultiBlockMigrationsOngoing',
            'NothingAuthorized',
            'Unauthorized',
        ],
    },
    /**
     * Lookup152: sp_consensus_babe::app::Public
     **/
    SpConsensusBabeAppPublic: '[u8;32]',
    /**
     * Lookup155: sp_consensus_babe::digests::NextConfigDescriptor
     **/
    SpConsensusBabeDigestsNextConfigDescriptor: {
        _enum: {
            __Unused0: 'Null',
            V1: {
                c: '(u64,u64)',
                allowedSlots: 'SpConsensusBabeAllowedSlots',
            },
        },
    },
    /**
     * Lookup157: sp_consensus_babe::AllowedSlots
     **/
    SpConsensusBabeAllowedSlots: {
        _enum: ['PrimarySlots', 'PrimaryAndSecondaryPlainSlots', 'PrimaryAndSecondaryVRFSlots'],
    },
    /**
     * Lookup161: sp_consensus_babe::digests::PreDigest
     **/
    SpConsensusBabeDigestsPreDigest: {
        _enum: {
            __Unused0: 'Null',
            Primary: 'SpConsensusBabeDigestsPrimaryPreDigest',
            SecondaryPlain: 'SpConsensusBabeDigestsSecondaryPlainPreDigest',
            SecondaryVRF: 'SpConsensusBabeDigestsSecondaryVRFPreDigest',
        },
    },
    /**
     * Lookup162: sp_consensus_babe::digests::PrimaryPreDigest
     **/
    SpConsensusBabeDigestsPrimaryPreDigest: {
        authorityIndex: 'u32',
        slot: 'u64',
        vrfSignature: 'SpCoreSr25519VrfVrfSignature',
    },
    /**
     * Lookup163: sp_core::sr25519::vrf::VrfSignature
     **/
    SpCoreSr25519VrfVrfSignature: {
        preOutput: '[u8;32]',
        proof: '[u8;64]',
    },
    /**
     * Lookup165: sp_consensus_babe::digests::SecondaryPlainPreDigest
     **/
    SpConsensusBabeDigestsSecondaryPlainPreDigest: {
        authorityIndex: 'u32',
        slot: 'u64',
    },
    /**
     * Lookup166: sp_consensus_babe::digests::SecondaryVRFPreDigest
     **/
    SpConsensusBabeDigestsSecondaryVRFPreDigest: {
        authorityIndex: 'u32',
        slot: 'u64',
        vrfSignature: 'SpCoreSr25519VrfVrfSignature',
    },
    /**
     * Lookup167: sp_consensus_babe::BabeEpochConfiguration
     **/
    SpConsensusBabeBabeEpochConfiguration: {
        c: '(u64,u64)',
        allowedSlots: 'SpConsensusBabeAllowedSlots',
    },
    /**
     * Lookup171: pallet_babe::pallet::Call<T>
     **/
    PalletBabeCall: {
        _enum: {
            report_equivocation: {
                equivocationProof: 'SpConsensusSlotsEquivocationProof',
                keyOwnerProof: 'SpSessionMembershipProof',
            },
            report_equivocation_unsigned: {
                equivocationProof: 'SpConsensusSlotsEquivocationProof',
                keyOwnerProof: 'SpSessionMembershipProof',
            },
            plan_config_change: {
                config: 'SpConsensusBabeDigestsNextConfigDescriptor',
            },
        },
    },
    /**
     * Lookup172: sp_consensus_slots::EquivocationProof<sp_runtime::generic::header::Header<Number, Hash>, sp_consensus_babe::app::Public>
     **/
    SpConsensusSlotsEquivocationProof: {
        offender: 'SpConsensusBabeAppPublic',
        slot: 'u64',
        firstHeader: 'SpRuntimeHeader',
        secondHeader: 'SpRuntimeHeader',
    },
    /**
     * Lookup173: sp_runtime::generic::header::Header<Number, Hash>
     **/
    SpRuntimeHeader: {
        parentHash: 'H256',
        number: 'Compact<u32>',
        stateRoot: 'H256',
        extrinsicsRoot: 'H256',
        digest: 'SpRuntimeDigest',
    },
    /**
     * Lookup174: sp_session::MembershipProof
     **/
    SpSessionMembershipProof: {
        session: 'u32',
        trieNodes: 'Vec<Bytes>',
        validatorCount: 'u32',
    },
    /**
     * Lookup175: pallet_babe::pallet::Error<T>
     **/
    PalletBabeError: {
        _enum: [
            'InvalidEquivocationProof',
            'InvalidKeyOwnershipProof',
            'DuplicateOffenceReport',
            'InvalidConfiguration',
        ],
    },
    /**
     * Lookup176: pallet_timestamp::pallet::Call<T>
     **/
    PalletTimestampCall: {
        _enum: {
            set: {
                now: 'Compact<u64>',
            },
        },
    },
    /**
     * Lookup178: pallet_balances::types::BalanceLock<Balance>
     **/
    PalletBalancesBalanceLock: {
        id: '[u8;8]',
        amount: 'u128',
        reasons: 'PalletBalancesReasons',
    },
    /**
     * Lookup179: pallet_balances::types::Reasons
     **/
    PalletBalancesReasons: {
        _enum: ['Fee', 'Misc', 'All'],
    },
    /**
     * Lookup182: pallet_balances::types::ReserveData<ReserveIdentifier, Balance>
     **/
    PalletBalancesReserveData: {
        id: '[u8;8]',
        amount: 'u128',
    },
    /**
     * Lookup185: frame_support::traits::tokens::misc::IdAmount<creditcoin3_runtime::RuntimeHoldReason, Balance>
     **/
    FrameSupportTokensMiscIdAmountRuntimeHoldReason: {
        id: 'Creditcoin3RuntimeRuntimeHoldReason',
        amount: 'u128',
    },
    /**
     * Lookup188: frame_support::traits::tokens::misc::IdAmount<creditcoin3_runtime::RuntimeFreezeReason, Balance>
     **/
    FrameSupportTokensMiscIdAmountRuntimeFreezeReason: {
        id: 'Creditcoin3RuntimeRuntimeFreezeReason',
        amount: 'u128',
    },
    /**
     * Lookup189: creditcoin3_runtime::RuntimeFreezeReason
     **/
    Creditcoin3RuntimeRuntimeFreezeReason: {
        _enum: {
            __Unused0: 'Null',
            __Unused1: 'Null',
            __Unused2: 'Null',
            __Unused3: 'Null',
            __Unused4: 'Null',
            __Unused5: 'Null',
            __Unused6: 'Null',
            __Unused7: 'Null',
            __Unused8: 'Null',
            __Unused9: 'Null',
            __Unused10: 'Null',
            __Unused11: 'Null',
            __Unused12: 'Null',
            __Unused13: 'Null',
            __Unused14: 'Null',
            __Unused15: 'Null',
            __Unused16: 'Null',
            __Unused17: 'Null',
            NominationPools: 'PalletNominationPoolsFreezeReason',
        },
    },
    /**
     * Lookup190: pallet_nomination_pools::pallet::FreezeReason
     **/
    PalletNominationPoolsFreezeReason: {
        _enum: ['PoolMinBalance'],
    },
    /**
     * Lookup192: pallet_balances::pallet::Call<T, I>
     **/
    PalletBalancesCall: {
        _enum: {
            transfer_allow_death: {
                dest: 'MultiAddress',
                value: 'Compact<u128>',
            },
            __Unused1: 'Null',
            force_transfer: {
                source: 'MultiAddress',
                dest: 'MultiAddress',
                value: 'Compact<u128>',
            },
            transfer_keep_alive: {
                dest: 'MultiAddress',
                value: 'Compact<u128>',
            },
            transfer_all: {
                dest: 'MultiAddress',
                keepAlive: 'bool',
            },
            force_unreserve: {
                who: 'MultiAddress',
                amount: 'u128',
            },
            upgrade_accounts: {
                who: 'Vec<AccountId32>',
            },
            __Unused7: 'Null',
            force_set_balance: {
                who: 'MultiAddress',
                newFree: 'Compact<u128>',
            },
            force_adjust_total_issuance: {
                direction: 'PalletBalancesAdjustmentDirection',
                delta: 'Compact<u128>',
            },
            burn: {
                value: 'Compact<u128>',
                keepAlive: 'bool',
            },
        },
    },
    /**
     * Lookup194: pallet_balances::types::AdjustmentDirection
     **/
    PalletBalancesAdjustmentDirection: {
        _enum: ['Increase', 'Decrease'],
    },
    /**
     * Lookup195: pallet_balances::pallet::Error<T, I>
     **/
    PalletBalancesError: {
        _enum: [
            'VestingBalance',
            'LiquidityRestrictions',
            'InsufficientBalance',
            'ExistentialDeposit',
            'Expendability',
            'ExistingVestingSchedule',
            'DeadAccount',
            'TooManyReserves',
            'TooManyHolds',
            'TooManyFreezes',
            'IssuanceDeactivated',
            'DeltaZero',
        ],
    },
    /**
     * Lookup196: pallet_staking::StakingLedger<T>
     **/
    PalletStakingStakingLedger: {
        stash: 'AccountId32',
        total: 'Compact<u128>',
        active: 'Compact<u128>',
        unlocking: 'Vec<PalletStakingUnlockChunk>',
        legacyClaimedRewards: 'Vec<u32>',
    },
    /**
     * Lookup198: pallet_staking::UnlockChunk<Balance>
     **/
    PalletStakingUnlockChunk: {
        value: 'Compact<u128>',
        era: 'Compact<u32>',
    },
    /**
     * Lookup201: pallet_staking::Nominations<T>
     **/
    PalletStakingNominations: {
        targets: 'Vec<AccountId32>',
        submittedIn: 'u32',
        suppressed: 'bool',
    },
    /**
     * Lookup203: pallet_staking::ActiveEraInfo
     **/
    PalletStakingActiveEraInfo: {
        index: 'u32',
        start: 'Option<u64>',
    },
    /**
     * Lookup206: sp_staking::PagedExposureMetadata<Balance>
     **/
    SpStakingPagedExposureMetadata: {
        total: 'Compact<u128>',
        own: 'Compact<u128>',
        nominatorCount: 'u32',
        pageCount: 'u32',
    },
    /**
     * Lookup208: sp_staking::ExposurePage<sp_core::crypto::AccountId32, Balance>
     **/
    SpStakingExposurePage: {
        pageTotal: 'Compact<u128>',
        others: 'Vec<SpStakingIndividualExposure>',
    },
    /**
     * Lookup209: pallet_staking::EraRewardPoints<sp_core::crypto::AccountId32>
     **/
    PalletStakingEraRewardPoints: {
        total: 'u32',
        individual: 'BTreeMap<AccountId32, u32>',
    },
    /**
     * Lookup215: pallet_staking::UnappliedSlash<sp_core::crypto::AccountId32, Balance>
     **/
    PalletStakingUnappliedSlash: {
        validator: 'AccountId32',
        own: 'u128',
        others: 'Vec<(AccountId32,u128)>',
        reporters: 'Vec<AccountId32>',
        payout: 'u128',
    },
    /**
     * Lookup219: pallet_staking::slashing::SlashingSpans
     **/
    PalletStakingSlashingSlashingSpans: {
        spanIndex: 'u32',
        lastStart: 'u32',
        lastNonzeroSlash: 'u32',
        prior: 'Vec<u32>',
    },
    /**
     * Lookup220: pallet_staking::slashing::SpanRecord<Balance>
     **/
    PalletStakingSlashingSpanRecord: {
        slashed: 'u128',
        paidOut: 'u128',
    },
    /**
     * Lookup221: pallet_staking::pallet::pallet::Call<T>
     **/
    PalletStakingPalletCall: {
        _enum: {
            bond: {
                value: 'Compact<u128>',
                payee: 'PalletStakingRewardDestination',
            },
            bond_extra: {
                maxAdditional: 'Compact<u128>',
            },
            unbond: {
                value: 'Compact<u128>',
            },
            withdraw_unbonded: {
                numSlashingSpans: 'u32',
            },
            validate: {
                prefs: 'PalletStakingValidatorPrefs',
            },
            nominate: {
                targets: 'Vec<MultiAddress>',
            },
            chill: 'Null',
            set_payee: {
                payee: 'PalletStakingRewardDestination',
            },
            set_controller: 'Null',
            set_validator_count: {
                _alias: {
                    new_: 'new',
                },
                new_: 'Compact<u32>',
            },
            increase_validator_count: {
                additional: 'Compact<u32>',
            },
            scale_validator_count: {
                factor: 'Percent',
            },
            force_no_eras: 'Null',
            force_new_era: 'Null',
            set_invulnerables: {
                invulnerables: 'Vec<AccountId32>',
            },
            force_unstake: {
                stash: 'AccountId32',
                numSlashingSpans: 'u32',
            },
            force_new_era_always: 'Null',
            cancel_deferred_slash: {
                era: 'u32',
                slashIndices: 'Vec<u32>',
            },
            payout_stakers: {
                validatorStash: 'AccountId32',
                era: 'u32',
            },
            rebond: {
                value: 'Compact<u128>',
            },
            reap_stash: {
                stash: 'AccountId32',
                numSlashingSpans: 'u32',
            },
            kick: {
                who: 'Vec<MultiAddress>',
            },
            set_staking_configs: {
                minNominatorBond: 'PalletStakingPalletConfigOpU128',
                minValidatorBond: 'PalletStakingPalletConfigOpU128',
                maxNominatorCount: 'PalletStakingPalletConfigOpU32',
                maxValidatorCount: 'PalletStakingPalletConfigOpU32',
                chillThreshold: 'PalletStakingPalletConfigOpPercent',
                minCommission: 'PalletStakingPalletConfigOpPerbill',
                maxStakedRewards: 'PalletStakingPalletConfigOpPercent',
            },
            chill_other: {
                stash: 'AccountId32',
            },
            force_apply_min_commission: {
                validatorStash: 'AccountId32',
            },
            set_min_commission: {
                _alias: {
                    new_: 'new',
                },
                new_: 'Perbill',
            },
            payout_stakers_by_page: {
                validatorStash: 'AccountId32',
                era: 'u32',
                page: 'u32',
            },
            update_payee: {
                controller: 'AccountId32',
            },
            deprecate_controller_batch: {
                controllers: 'Vec<AccountId32>',
            },
            restore_ledger: {
                stash: 'AccountId32',
                maybeController: 'Option<AccountId32>',
                maybeTotal: 'Option<u128>',
                maybeUnlocking: 'Option<Vec<PalletStakingUnlockChunk>>',
            },
            migrate_currency: {
                stash: 'AccountId32',
            },
            __Unused31: 'Null',
            __Unused32: 'Null',
            manual_slash: {
                validatorStash: 'AccountId32',
                era: 'u32',
                slashFraction: 'Perbill',
            },
        },
    },
    /**
     * Lookup223: pallet_staking::pallet::pallet::ConfigOp<T>
     **/
    PalletStakingPalletConfigOpU128: {
        _enum: {
            Noop: 'Null',
            Set: 'u128',
            Remove: 'Null',
        },
    },
    /**
     * Lookup224: pallet_staking::pallet::pallet::ConfigOp<T>
     **/
    PalletStakingPalletConfigOpU32: {
        _enum: {
            Noop: 'Null',
            Set: 'u32',
            Remove: 'Null',
        },
    },
    /**
     * Lookup225: pallet_staking::pallet::pallet::ConfigOp<sp_arithmetic::per_things::Percent>
     **/
    PalletStakingPalletConfigOpPercent: {
        _enum: {
            Noop: 'Null',
            Set: 'Percent',
            Remove: 'Null',
        },
    },
    /**
     * Lookup226: pallet_staking::pallet::pallet::ConfigOp<sp_arithmetic::per_things::Perbill>
     **/
    PalletStakingPalletConfigOpPerbill: {
        _enum: {
            Noop: 'Null',
            Set: 'Perbill',
            Remove: 'Null',
        },
    },
    /**
     * Lookup230: pallet_staking::pallet::pallet::Error<T>
     **/
    PalletStakingPalletError: {
        _enum: [
            'NotController',
            'NotStash',
            'AlreadyBonded',
            'AlreadyPaired',
            'EmptyTargets',
            'DuplicateIndex',
            'InvalidSlashIndex',
            'InsufficientBond',
            'NoMoreChunks',
            'NoUnlockChunk',
            'FundedTarget',
            'InvalidEraToReward',
            'InvalidNumberOfNominations',
            'NotSortedAndUnique',
            'AlreadyClaimed',
            'InvalidPage',
            'IncorrectHistoryDepth',
            'IncorrectSlashingSpans',
            'BadState',
            'TooManyTargets',
            'BadTarget',
            'CannotChillOther',
            'TooManyNominators',
            'TooManyValidators',
            'CommissionTooLow',
            'BoundNotMet',
            'ControllerDeprecated',
            'CannotRestoreLedger',
            'RewardDestinationRestricted',
            'NotEnoughFunds',
            'VirtualStakerNotAllowed',
            'CannotReapStash',
            'AlreadyMigrated',
            'Restricted',
        ],
    },
    /**
     * Lookup231: sp_staking::offence::OffenceDetails<sp_core::crypto::AccountId32, Offender>
     **/
    SpStakingOffenceOffenceDetails: {
        offender: '(AccountId32,SpStakingExposure)',
        reporters: 'Vec<AccountId32>',
    },
    /**
     * Lookup235: creditcoin3_runtime::opaque::SessionKeys
     **/
    Creditcoin3RuntimeOpaqueSessionKeys: {
        grandpa: 'SpConsensusGrandpaAppPublic',
        babe: 'SpConsensusBabeAppPublic',
        imOnline: 'PalletImOnlineSr25519AppSr25519Public',
    },
    /**
     * Lookup240: sp_core::crypto::KeyTypeId
     **/
    SpCoreCryptoKeyTypeId: '[u8;4]',
    /**
     * Lookup241: pallet_session::pallet::Call<T>
     **/
    PalletSessionCall: {
        _enum: {
            set_keys: {
                _alias: {
                    keys_: 'keys',
                },
                keys_: 'Creditcoin3RuntimeOpaqueSessionKeys',
                proof: 'Bytes',
            },
            purge_keys: 'Null',
        },
    },
    /**
     * Lookup242: pallet_session::pallet::Error<T>
     **/
    PalletSessionError: {
        _enum: ['InvalidProof', 'NoAssociatedValidatorId', 'DuplicatedKey', 'NoKeys', 'NoAccount'],
    },
    /**
     * Lookup243: pallet_grandpa::StoredState<N>
     **/
    PalletGrandpaStoredState: {
        _enum: {
            Live: 'Null',
            PendingPause: {
                scheduledAt: 'u32',
                delay: 'u32',
            },
            Paused: 'Null',
            PendingResume: {
                scheduledAt: 'u32',
                delay: 'u32',
            },
        },
    },
    /**
     * Lookup244: pallet_grandpa::StoredPendingChange<N, Limit>
     **/
    PalletGrandpaStoredPendingChange: {
        scheduledAt: 'u32',
        delay: 'u32',
        nextAuthorities: 'Vec<(SpConsensusGrandpaAppPublic,u64)>',
        forced: 'Option<u32>',
    },
    /**
     * Lookup246: pallet_grandpa::pallet::Call<T>
     **/
    PalletGrandpaCall: {
        _enum: {
            report_equivocation: {
                equivocationProof: 'SpConsensusGrandpaEquivocationProof',
                keyOwnerProof: 'SpSessionMembershipProof',
            },
            report_equivocation_unsigned: {
                equivocationProof: 'SpConsensusGrandpaEquivocationProof',
                keyOwnerProof: 'SpSessionMembershipProof',
            },
            note_stalled: {
                delay: 'u32',
                bestFinalizedBlockNumber: 'u32',
            },
        },
    },
    /**
     * Lookup247: sp_consensus_grandpa::EquivocationProof<primitive_types::H256, N>
     **/
    SpConsensusGrandpaEquivocationProof: {
        setId: 'u64',
        equivocation: 'SpConsensusGrandpaEquivocation',
    },
    /**
     * Lookup248: sp_consensus_grandpa::Equivocation<primitive_types::H256, N>
     **/
    SpConsensusGrandpaEquivocation: {
        _enum: {
            Prevote: 'FinalityGrandpaEquivocationPrevote',
            Precommit: 'FinalityGrandpaEquivocationPrecommit',
        },
    },
    /**
     * Lookup249: finality_grandpa::Equivocation<sp_consensus_grandpa::app::Public, finality_grandpa::Prevote<primitive_types::H256, N>, sp_consensus_grandpa::app::Signature>
     **/
    FinalityGrandpaEquivocationPrevote: {
        roundNumber: 'u64',
        identity: 'SpConsensusGrandpaAppPublic',
        first: '(FinalityGrandpaPrevote,SpConsensusGrandpaAppSignature)',
        second: '(FinalityGrandpaPrevote,SpConsensusGrandpaAppSignature)',
    },
    /**
     * Lookup250: finality_grandpa::Prevote<primitive_types::H256, N>
     **/
    FinalityGrandpaPrevote: {
        targetHash: 'H256',
        targetNumber: 'u32',
    },
    /**
     * Lookup251: sp_consensus_grandpa::app::Signature
     **/
    SpConsensusGrandpaAppSignature: '[u8;64]',
    /**
     * Lookup253: finality_grandpa::Equivocation<sp_consensus_grandpa::app::Public, finality_grandpa::Precommit<primitive_types::H256, N>, sp_consensus_grandpa::app::Signature>
     **/
    FinalityGrandpaEquivocationPrecommit: {
        roundNumber: 'u64',
        identity: 'SpConsensusGrandpaAppPublic',
        first: '(FinalityGrandpaPrecommit,SpConsensusGrandpaAppSignature)',
        second: '(FinalityGrandpaPrecommit,SpConsensusGrandpaAppSignature)',
    },
    /**
     * Lookup254: finality_grandpa::Precommit<primitive_types::H256, N>
     **/
    FinalityGrandpaPrecommit: {
        targetHash: 'H256',
        targetNumber: 'u32',
    },
    /**
     * Lookup256: pallet_grandpa::pallet::Error<T>
     **/
    PalletGrandpaError: {
        _enum: [
            'PauseFailed',
            'ResumeFailed',
            'ChangePending',
            'TooSoon',
            'InvalidKeyOwnershipProof',
            'InvalidEquivocationProof',
            'DuplicateOffenceReport',
        ],
    },
    /**
     * Lookup259: pallet_im_online::pallet::Call<T>
     **/
    PalletImOnlineCall: {
        _enum: {
            heartbeat: {
                heartbeat: 'PalletImOnlineHeartbeat',
                signature: 'PalletImOnlineSr25519AppSr25519Signature',
            },
        },
    },
    /**
     * Lookup260: pallet_im_online::Heartbeat<BlockNumber>
     **/
    PalletImOnlineHeartbeat: {
        blockNumber: 'u32',
        sessionIndex: 'u32',
        authorityIndex: 'u32',
        validatorsLen: 'u32',
    },
    /**
     * Lookup261: pallet_im_online::sr25519::app_sr25519::Signature
     **/
    PalletImOnlineSr25519AppSr25519Signature: '[u8;64]',
    /**
     * Lookup262: pallet_im_online::pallet::Error<T>
     **/
    PalletImOnlineError: {
        _enum: ['InvalidKey', 'DuplicatedHeartbeat'],
    },
    /**
     * Lookup263: pallet_bags_list::list::Node<T, I>
     **/
    PalletBagsListListNode: {
        id: 'AccountId32',
        prev: 'Option<AccountId32>',
        next: 'Option<AccountId32>',
        bagUpper: 'u64',
        score: 'u64',
    },
    /**
     * Lookup264: pallet_bags_list::list::Bag<T, I>
     **/
    PalletBagsListListBag: {
        head: 'Option<AccountId32>',
        tail: 'Option<AccountId32>',
    },
    /**
     * Lookup265: pallet_bags_list::pallet::Call<T, I>
     **/
    PalletBagsListCall: {
        _enum: {
            rebag: {
                dislocated: 'MultiAddress',
            },
            put_in_front_of: {
                lighter: 'MultiAddress',
            },
            put_in_front_of_other: {
                heavier: 'MultiAddress',
                lighter: 'MultiAddress',
            },
        },
    },
    /**
     * Lookup267: pallet_bags_list::pallet::Error<T, I>
     **/
    PalletBagsListError: {
        _enum: {
            List: 'PalletBagsListListListError',
            Locked: 'Null',
        },
    },
    /**
     * Lookup268: pallet_bags_list::list::ListError
     **/
    PalletBagsListListListError: {
        _enum: ['Duplicate', 'NotHeavier', 'NotInSameBag', 'NodeNotFound', 'Locked'],
    },
    /**
     * Lookup271: pallet_transaction_payment::Releases
     **/
    PalletTransactionPaymentReleases: {
        _enum: ['V1Ancient', 'V2'],
    },
    /**
     * Lookup272: frame_support::traits::storage::NoDrop<frame_support::traits::tokens::fungible::imbalance::Imbalance<B, OnDrop, OppositeOnDrop>>
     **/
    FrameSupportStorageNoDrop: 'FrameSupportTokensFungibleImbalance',
    /**
     * Lookup273: frame_support::traits::tokens::fungible::imbalance::Imbalance<B, OnDrop, OppositeOnDrop>
     **/
    FrameSupportTokensFungibleImbalance: {
        amount: 'u128',
    },
    /**
     * Lookup274: pallet_sudo::pallet::Call<T>
     **/
    PalletSudoCall: {
        _enum: {
            sudo: {
                call: 'Call',
            },
            sudo_unchecked_weight: {
                call: 'Call',
                weight: 'SpWeightsWeightV2Weight',
            },
            set_key: {
                _alias: {
                    new_: 'new',
                },
                new_: 'MultiAddress',
            },
            sudo_as: {
                who: 'MultiAddress',
                call: 'Call',
            },
            remove_key: 'Null',
        },
    },
    /**
     * Lookup276: pallet_utility::pallet::Call<T>
     **/
    PalletUtilityCall: {
        _enum: {
            batch: {
                calls: 'Vec<Call>',
            },
            as_derivative: {
                index: 'u16',
                call: 'Call',
            },
            batch_all: {
                calls: 'Vec<Call>',
            },
            dispatch_as: {
                asOrigin: 'Creditcoin3RuntimeOriginCaller',
                call: 'Call',
            },
            force_batch: {
                calls: 'Vec<Call>',
            },
            with_weight: {
                call: 'Call',
                weight: 'SpWeightsWeightV2Weight',
            },
            if_else: {
                main: 'Call',
                fallback: 'Call',
            },
            dispatch_as_fallible: {
                asOrigin: 'Creditcoin3RuntimeOriginCaller',
                call: 'Call',
            },
        },
    },
    /**
     * Lookup278: creditcoin3_runtime::OriginCaller
     **/
    Creditcoin3RuntimeOriginCaller: {
        _enum: {
            system: 'FrameSupportDispatchRawOrigin',
            __Unused1: 'Null',
            __Unused2: 'Null',
            __Unused3: 'Null',
            __Unused4: 'Null',
            __Unused5: 'Null',
            __Unused6: 'Null',
            __Unused7: 'Null',
            __Unused8: 'Null',
            __Unused9: 'Null',
            __Unused10: 'Null',
            __Unused11: 'Null',
            __Unused12: 'Null',
            __Unused13: 'Null',
            __Unused14: 'Null',
            __Unused15: 'Null',
            __Unused16: 'Null',
            __Unused17: 'Null',
            __Unused18: 'Null',
            Ethereum: 'PalletEthereumRawOrigin',
        },
    },
    /**
     * Lookup279: frame_support::dispatch::RawOrigin<sp_core::crypto::AccountId32>
     **/
    FrameSupportDispatchRawOrigin: {
        _enum: {
            Root: 'Null',
            Signed: 'AccountId32',
            None: 'Null',
            Authorized: 'Null',
        },
    },
    /**
     * Lookup280: pallet_ethereum::RawOrigin
     **/
    PalletEthereumRawOrigin: {
        _enum: {
            EthereumTransaction: 'H160',
        },
    },
    /**
     * Lookup281: pallet_proxy::pallet::Call<T>
     **/
    PalletProxyCall: {
        _enum: {
            proxy: {
                real: 'MultiAddress',
                forceProxyType: 'Option<Creditcoin3RuntimeProxyFilter>',
                call: 'Call',
            },
            add_proxy: {
                delegate: 'MultiAddress',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                delay: 'u32',
            },
            remove_proxy: {
                delegate: 'MultiAddress',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                delay: 'u32',
            },
            remove_proxies: 'Null',
            create_pure: {
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                delay: 'u32',
                index: 'u16',
            },
            kill_pure: {
                spawner: 'MultiAddress',
                proxyType: 'Creditcoin3RuntimeProxyFilter',
                index: 'u16',
                height: 'Compact<u32>',
                extIndex: 'Compact<u32>',
            },
            announce: {
                real: 'MultiAddress',
                callHash: 'H256',
            },
            remove_announcement: {
                real: 'MultiAddress',
                callHash: 'H256',
            },
            reject_announcement: {
                delegate: 'MultiAddress',
                callHash: 'H256',
            },
            proxy_announced: {
                delegate: 'MultiAddress',
                real: 'MultiAddress',
                forceProxyType: 'Option<Creditcoin3RuntimeProxyFilter>',
                call: 'Call',
            },
            poke_deposit: 'Null',
        },
    },
    /**
     * Lookup283: pallet_identity::pallet::Call<T>
     **/
    PalletIdentityCall: {
        _enum: {
            add_registrar: {
                account: 'MultiAddress',
            },
            set_identity: {
                info: 'PalletIdentityLegacyIdentityInfo',
            },
            set_subs: {
                subs: 'Vec<(AccountId32,Data)>',
            },
            clear_identity: 'Null',
            request_judgement: {
                regIndex: 'Compact<u32>',
                maxFee: 'Compact<u128>',
            },
            cancel_request: {
                regIndex: 'u32',
            },
            set_fee: {
                index: 'Compact<u32>',
                fee: 'Compact<u128>',
            },
            set_account_id: {
                _alias: {
                    new_: 'new',
                },
                index: 'Compact<u32>',
                new_: 'MultiAddress',
            },
            set_fields: {
                index: 'Compact<u32>',
                fields: 'u64',
            },
            provide_judgement: {
                regIndex: 'Compact<u32>',
                target: 'MultiAddress',
                judgement: 'PalletIdentityJudgement',
                identity: 'H256',
            },
            kill_identity: {
                target: 'MultiAddress',
            },
            add_sub: {
                sub: 'MultiAddress',
                data: 'Data',
            },
            rename_sub: {
                sub: 'MultiAddress',
                data: 'Data',
            },
            remove_sub: {
                sub: 'MultiAddress',
            },
            quit_sub: 'Null',
            add_username_authority: {
                authority: 'MultiAddress',
                suffix: 'Bytes',
                allocation: 'u32',
            },
            remove_username_authority: {
                suffix: 'Bytes',
                authority: 'MultiAddress',
            },
            set_username_for: {
                who: 'MultiAddress',
                username: 'Bytes',
                signature: 'Option<SpRuntimeMultiSignature>',
                useAllocation: 'bool',
            },
            accept_username: {
                username: 'Bytes',
            },
            remove_expired_approval: {
                username: 'Bytes',
            },
            set_primary_username: {
                username: 'Bytes',
            },
            unbind_username: {
                username: 'Bytes',
            },
            remove_username: {
                username: 'Bytes',
            },
            kill_username: {
                username: 'Bytes',
            },
        },
    },
    /**
     * Lookup284: pallet_identity::legacy::IdentityInfo<FieldLimit>
     **/
    PalletIdentityLegacyIdentityInfo: {
        additional: 'Vec<(Data,Data)>',
        display: 'Data',
        legal: 'Data',
        web: 'Data',
        riot: 'Data',
        email: 'Data',
        pgpFingerprint: 'Option<[u8;20]>',
        image: 'Data',
        twitter: 'Data',
    },
    /**
     * Lookup320: pallet_identity::types::Judgement<Balance>
     **/
    PalletIdentityJudgement: {
        _enum: {
            Unknown: 'Null',
            FeePaid: 'u128',
            Reasonable: 'Null',
            KnownGood: 'Null',
            OutOfDate: 'Null',
            LowQuality: 'Null',
            Erroneous: 'Null',
        },
    },
    /**
     * Lookup322: sp_runtime::MultiSignature
     **/
    SpRuntimeMultiSignature: {
        _enum: {
            Ed25519: '[u8;64]',
            Sr25519: '[u8;64]',
            Ecdsa: '[u8;65]',
            Eth: '[u8;65]',
        },
    },
    /**
     * Lookup324: pallet_fast_unstake::pallet::Call<T>
     **/
    PalletFastUnstakeCall: {
        _enum: {
            register_fast_unstake: 'Null',
            deregister: 'Null',
            control: {
                erasToCheck: 'u32',
            },
        },
    },
    /**
     * Lookup325: pallet_nomination_pools::pallet::Call<T>
     **/
    PalletNominationPoolsCall: {
        _enum: {
            join: {
                amount: 'Compact<u128>',
                poolId: 'u32',
            },
            bond_extra: {
                extra: 'PalletNominationPoolsBondExtra',
            },
            claim_payout: 'Null',
            unbond: {
                memberAccount: 'MultiAddress',
                unbondingPoints: 'Compact<u128>',
            },
            pool_withdraw_unbonded: {
                poolId: 'u32',
                numSlashingSpans: 'u32',
            },
            withdraw_unbonded: {
                memberAccount: 'MultiAddress',
                numSlashingSpans: 'u32',
            },
            create: {
                amount: 'Compact<u128>',
                root: 'MultiAddress',
                nominator: 'MultiAddress',
                bouncer: 'MultiAddress',
            },
            create_with_pool_id: {
                amount: 'Compact<u128>',
                root: 'MultiAddress',
                nominator: 'MultiAddress',
                bouncer: 'MultiAddress',
                poolId: 'u32',
            },
            nominate: {
                poolId: 'u32',
                validators: 'Vec<AccountId32>',
            },
            set_state: {
                poolId: 'u32',
                state: 'PalletNominationPoolsPoolState',
            },
            set_metadata: {
                poolId: 'u32',
                metadata: 'Bytes',
            },
            set_configs: {
                minJoinBond: 'PalletNominationPoolsConfigOpU128',
                minCreateBond: 'PalletNominationPoolsConfigOpU128',
                maxPools: 'PalletNominationPoolsConfigOpU32',
                maxMembers: 'PalletNominationPoolsConfigOpU32',
                maxMembersPerPool: 'PalletNominationPoolsConfigOpU32',
                globalMaxCommission: 'PalletNominationPoolsConfigOpPerbill',
            },
            update_roles: {
                poolId: 'u32',
                newRoot: 'PalletNominationPoolsConfigOpAccountId32',
                newNominator: 'PalletNominationPoolsConfigOpAccountId32',
                newBouncer: 'PalletNominationPoolsConfigOpAccountId32',
            },
            chill: {
                poolId: 'u32',
            },
            bond_extra_other: {
                member: 'MultiAddress',
                extra: 'PalletNominationPoolsBondExtra',
            },
            set_claim_permission: {
                permission: 'PalletNominationPoolsClaimPermission',
            },
            claim_payout_other: {
                other: 'AccountId32',
            },
            set_commission: {
                poolId: 'u32',
                newCommission: 'Option<(Perbill,AccountId32)>',
            },
            set_commission_max: {
                poolId: 'u32',
                maxCommission: 'Perbill',
            },
            set_commission_change_rate: {
                poolId: 'u32',
                changeRate: 'PalletNominationPoolsCommissionChangeRate',
            },
            claim_commission: {
                poolId: 'u32',
            },
            adjust_pool_deposit: {
                poolId: 'u32',
            },
            set_commission_claim_permission: {
                poolId: 'u32',
                permission: 'Option<PalletNominationPoolsCommissionClaimPermission>',
            },
            apply_slash: {
                memberAccount: 'MultiAddress',
            },
            migrate_delegation: {
                memberAccount: 'MultiAddress',
            },
            migrate_pool_to_delegate_stake: {
                poolId: 'u32',
            },
        },
    },
    /**
     * Lookup326: pallet_nomination_pools::BondExtra<Balance>
     **/
    PalletNominationPoolsBondExtra: {
        _enum: {
            FreeBalance: 'u128',
            Rewards: 'Null',
        },
    },
    /**
     * Lookup327: pallet_nomination_pools::ConfigOp<T>
     **/
    PalletNominationPoolsConfigOpU128: {
        _enum: {
            Noop: 'Null',
            Set: 'u128',
            Remove: 'Null',
        },
    },
    /**
     * Lookup328: pallet_nomination_pools::ConfigOp<T>
     **/
    PalletNominationPoolsConfigOpU32: {
        _enum: {
            Noop: 'Null',
            Set: 'u32',
            Remove: 'Null',
        },
    },
    /**
     * Lookup329: pallet_nomination_pools::ConfigOp<sp_arithmetic::per_things::Perbill>
     **/
    PalletNominationPoolsConfigOpPerbill: {
        _enum: {
            Noop: 'Null',
            Set: 'Perbill',
            Remove: 'Null',
        },
    },
    /**
     * Lookup330: pallet_nomination_pools::ConfigOp<sp_core::crypto::AccountId32>
     **/
    PalletNominationPoolsConfigOpAccountId32: {
        _enum: {
            Noop: 'Null',
            Set: 'AccountId32',
            Remove: 'Null',
        },
    },
    /**
     * Lookup331: pallet_ethereum::pallet::Call<T>
     **/
    PalletEthereumCall: {
        _enum: {
            transact: {
                transaction: 'EthereumTransactionTransactionV3',
            },
        },
    },
    /**
     * Lookup332: ethereum::transaction::TransactionV3
     **/
    EthereumTransactionTransactionV3: {
        _enum: {
            Legacy: 'EthereumTransactionLegacyLegacyTransaction',
            EIP2930: 'EthereumTransactionEip2930Eip2930Transaction',
            EIP1559: 'EthereumTransactionEip1559Eip1559Transaction',
            EIP7702: 'EthereumTransactionEip7702Eip7702Transaction',
        },
    },
    /**
     * Lookup333: ethereum::transaction::legacy::LegacyTransaction
     **/
    EthereumTransactionLegacyLegacyTransaction: {
        nonce: 'U256',
        gasPrice: 'U256',
        gasLimit: 'U256',
        action: 'EthereumTransactionLegacyTransactionAction',
        value: 'U256',
        input: 'Bytes',
        signature: 'EthereumTransactionLegacyTransactionSignature',
    },
    /**
     * Lookup334: ethereum::transaction::legacy::TransactionAction
     **/
    EthereumTransactionLegacyTransactionAction: {
        _enum: {
            Call: 'H160',
            Create: 'Null',
        },
    },
    /**
     * Lookup335: ethereum::transaction::legacy::TransactionSignature
     **/
    EthereumTransactionLegacyTransactionSignature: {
        v: 'u64',
        r: 'H256',
        s: 'H256',
    },
    /**
     * Lookup337: ethereum::transaction::eip2930::EIP2930Transaction
     **/
    EthereumTransactionEip2930Eip2930Transaction: {
        chainId: 'u64',
        nonce: 'U256',
        gasPrice: 'U256',
        gasLimit: 'U256',
        action: 'EthereumTransactionLegacyTransactionAction',
        value: 'U256',
        input: 'Bytes',
        accessList: 'Vec<EthereumTransactionEip2930AccessListItem>',
        signature: 'EthereumTransactionEip2930TransactionSignature',
    },
    /**
     * Lookup339: ethereum::transaction::eip2930::AccessListItem
     **/
    EthereumTransactionEip2930AccessListItem: {
        address: 'H160',
        storageKeys: 'Vec<H256>',
    },
    /**
     * Lookup340: ethereum::transaction::eip2930::TransactionSignature
     **/
    EthereumTransactionEip2930TransactionSignature: {
        oddYParity: 'bool',
        r: 'H256',
        s: 'H256',
    },
    /**
     * Lookup341: ethereum::transaction::eip1559::EIP1559Transaction
     **/
    EthereumTransactionEip1559Eip1559Transaction: {
        chainId: 'u64',
        nonce: 'U256',
        maxPriorityFeePerGas: 'U256',
        maxFeePerGas: 'U256',
        gasLimit: 'U256',
        action: 'EthereumTransactionLegacyTransactionAction',
        value: 'U256',
        input: 'Bytes',
        accessList: 'Vec<EthereumTransactionEip2930AccessListItem>',
        signature: 'EthereumTransactionEip2930TransactionSignature',
    },
    /**
     * Lookup342: ethereum::transaction::eip7702::EIP7702Transaction
     **/
    EthereumTransactionEip7702Eip7702Transaction: {
        chainId: 'u64',
        nonce: 'U256',
        maxPriorityFeePerGas: 'U256',
        maxFeePerGas: 'U256',
        gasLimit: 'U256',
        destination: 'EthereumTransactionLegacyTransactionAction',
        value: 'U256',
        data: 'Bytes',
        accessList: 'Vec<EthereumTransactionEip2930AccessListItem>',
        authorizationList: 'Vec<EthereumTransactionEip7702AuthorizationListItem>',
        signature: 'EthereumTransactionEip2930TransactionSignature',
    },
    /**
     * Lookup344: ethereum::transaction::eip7702::AuthorizationListItem
     **/
    EthereumTransactionEip7702AuthorizationListItem: {
        chainId: 'u64',
        address: 'H160',
        nonce: 'U256',
        signature: 'EthereumTransactionEip2930MalleableTransactionSignature',
    },
    /**
     * Lookup345: ethereum::transaction::eip2930::MalleableTransactionSignature
     **/
    EthereumTransactionEip2930MalleableTransactionSignature: {
        oddYParity: 'bool',
        r: 'H256',
        s: 'H256',
    },
    /**
     * Lookup346: pallet_evm::pallet::Call<T>
     **/
    PalletEvmCall: {
        _enum: {
            withdraw: {
                address: 'H160',
                value: 'u128',
            },
            call: {
                source: 'H160',
                target: 'H160',
                input: 'Bytes',
                value: 'U256',
                gasLimit: 'u64',
                maxFeePerGas: 'U256',
                maxPriorityFeePerGas: 'Option<U256>',
                nonce: 'Option<U256>',
                accessList: 'Vec<(H160,Vec<H256>)>',
                authorizationList: 'Vec<EthereumTransactionEip7702AuthorizationListItem>',
            },
            create: {
                source: 'H160',
                init: 'Bytes',
                value: 'U256',
                gasLimit: 'u64',
                maxFeePerGas: 'U256',
                maxPriorityFeePerGas: 'Option<U256>',
                nonce: 'Option<U256>',
                accessList: 'Vec<(H160,Vec<H256>)>',
                authorizationList: 'Vec<EthereumTransactionEip7702AuthorizationListItem>',
            },
            create2: {
                source: 'H160',
                init: 'Bytes',
                salt: 'H256',
                value: 'U256',
                gasLimit: 'u64',
                maxFeePerGas: 'U256',
                maxPriorityFeePerGas: 'Option<U256>',
                nonce: 'Option<U256>',
                accessList: 'Vec<(H160,Vec<H256>)>',
                authorizationList: 'Vec<EthereumTransactionEip7702AuthorizationListItem>',
            },
        },
    },
    /**
     * Lookup350: pallet_dynamic_fee::pallet::Call<T>
     **/
    PalletDynamicFeeCall: {
        _enum: {
            note_min_gas_price_target: {
                target: 'U256',
            },
        },
    },
    /**
     * Lookup351: pallet_base_fee::pallet::Call<T>
     **/
    PalletBaseFeeCall: {
        _enum: {
            set_base_fee_per_gas: {
                fee: 'U256',
            },
            set_elasticity: {
                elasticity: 'Permill',
            },
        },
    },
    /**
     * Lookup352: pallet_hotfix_sufficients::pallet::Call<T>
     **/
    PalletHotfixSufficientsCall: {
        _enum: {
            hotfix_inc_account_sufficients: {
                addresses: 'Vec<H160>',
            },
        },
    },
    /**
     * Lookup354: pallet_attestation::pallet::Call<T>
     **/
    PalletAttestationCall: {
        _enum: {
            set_chain_attestation_interval: {
                chainKey: 'u64',
                chainAttestationInterval: 'u64',
            },
            set_target_sample_size: {
                chainKey: 'u64',
                newTargetSampleSize: 'u32',
            },
            register_attestor: {
                chainKey: 'u64',
                attestorId: 'AccountId32',
            },
            unregister_attestor: {
                chainKey: 'u64',
                attestorId: 'AccountId32',
            },
            set_max_attestors: {
                chainKey: 'u64',
                newMax: 'u32',
            },
            register_invulnerable: {
                chainKey: 'u64',
                attestor: 'AccountId32',
            },
            unregister_invulnerable: {
                chainKey: 'u64',
                attestor: 'AccountId32',
            },
            set_max_invulnerables: {
                chainKey: 'u64',
                newMax: 'u32',
            },
            __Unused8: 'Null',
            commit_attestation: {
                attestation: 'AttestorPrimitivesSignedAttestation',
            },
            set_attestations_per_checkpoint: {
                chainKey: 'u64',
                attestationsPerCheckpoint: 'u32',
            },
            set_min_bond_requirement: {
                chainKey: 'u64',
                minBondRequirement: 'u128',
            },
            __Unused12: 'Null',
            attest: {
                chainKey: 'u64',
                blsPublicKey: '[u8;48]',
                proofOfPossession: '[u8;96]',
            },
            chill: {
                chainKey: 'u64',
                attestorId: 'AccountId32',
            },
            __Unused15: 'Null',
            withdraw_unbonded: 'Null',
            __Unused17: 'Null',
            import_checkpoints: {
                chainKey: 'u64',
                checkpoints: 'Vec<AttestorPrimitivesAttestationCheckpoint>',
            },
            set_attestation_chain_genesis_block_number: {
                chainKey: 'u64',
                genesisBlockNumber: 'u64',
            },
            __Unused20: 'Null',
            set_election_policy: {
                chainKey: 'u64',
                newPolicy: 'PalletAttestationAttestorElectionPolicy',
            },
            authorize_attestor: {
                chainKey: 'u64',
                attestorId: 'AccountId32',
            },
            remove_authorized_attestor: {
                chainKey: 'u64',
                attestorId: 'AccountId32',
            },
            kick_active_attestor: {
                chainKey: 'u64',
                attestorId: 'AccountId32',
                unregister: 'bool',
            },
            __Unused25: 'Null',
            set_max_catchup: {
                chainKey: 'u64',
                maxCatchup: 'u32',
            },
            force_apply_updates: 'Null',
            revert_to: {
                chainKey: 'u64',
                checkpointHeight: 'u64',
            },
            forward_patch_checkpoints: {
                chainKey: 'u64',
                wipeSuffix: 'bool',
                checkpoints: 'Vec<AttestorPrimitivesAttestationCheckpoint>',
            },
            force_election: {
                chainKey: 'u64',
            },
            set_attestor_peer_key: {
                chainKey: 'u64',
                publicKey: '[u8;32]',
                proofOfPossession: '[u8;64]',
                expectedPreviousKey: 'Option<[u8;32]>',
            },
            set_peer_registration_required: {
                chainKey: 'u64',
                required: 'bool',
            },
        },
    },
    /**
     * Lookup355: attestor_primitives::SignedAttestation<primitive_types::H256, sp_core::crypto::AccountId32>
     **/
    AttestorPrimitivesSignedAttestation: {
        attestation: 'AttestorPrimitivesAttestationData',
        signature: '[u8;96]',
        attestors: 'Vec<AccountId32>',
        continuityProof: 'AttestorPrimitivesBlockContinuityProof',
    },
    /**
     * Lookup356: attestor_primitives::AttestationData<primitive_types::H256>
     **/
    AttestorPrimitivesAttestationData: {
        chainKey: 'u64',
        headerNumber: 'u64',
        headerHash: 'H256',
        root: 'H256',
        prevDigest: 'Option<H256>',
    },
    /**
     * Lookup359: attestor_primitives::block::ContinuityProof
     **/
    AttestorPrimitivesBlockContinuityProof: {
        lowerEndpointDigest: 'H256',
        roots: 'Vec<H256>',
    },
    /**
     * Lookup362: pallet_supported_chains::pallet::Call<T>
     **/
    PalletSupportedChainsCall: {
        _enum: {
            register_chain: {
                chainId: 'u64',
                chainName: 'Text',
                targetSampleSize: 'Option<u32>',
                chainAttestationInterval: 'Option<u64>',
                attestationCheckpointInterval: 'Option<u32>',
                maxAttestors: 'Option<u32>',
                maxInvulnerables: 'Option<u32>',
                attestationChainGenesisBlockNumber: 'Option<u64>',
                encoding: 'AttestorPrimitivesChainEncodingVersion',
                maturityStrategy: 'Option<Text>',
                electionPolicy: 'PalletAttestationAttestorElectionPolicy',
            },
            remove_chain: {
                chainKey: 'u64',
                removeCheckpoints: 'bool',
            },
            set_maturity_strategy: {
                chainKey: 'u64',
                maturityStrategy: 'Text',
            },
            set_chain_name: {
                chainKey: 'u64',
                chainName: 'Text',
            },
        },
    },
    /**
     * Lookup364: pallet_randomness::pallet::Call<T>
     **/
    PalletRandomnessCall: 'Null',
    /**
     * Lookup365: pallet_membership::pallet::Call<T, I>
     **/
    PalletMembershipCall: {
        _enum: {
            add_member: {
                who: 'MultiAddress',
            },
            remove_member: {
                who: 'MultiAddress',
            },
            swap_member: {
                remove: 'MultiAddress',
                add: 'MultiAddress',
            },
            reset_members: {
                members: 'Vec<AccountId32>',
            },
            change_key: {
                _alias: {
                    new_: 'new',
                },
                new_: 'MultiAddress',
            },
            set_prime: {
                who: 'MultiAddress',
            },
            clear_prime: 'Null',
        },
    },
    /**
     * Lookup366: pallet_migrations::pallet::Call<T>
     **/
    PalletMigrationsCall: {
        _enum: {
            force_set_cursor: {
                cursor: 'Option<PalletMigrationsMigrationCursor>',
            },
            force_set_active_cursor: {
                index: 'u32',
                innerCursor: 'Option<Bytes>',
                startedAt: 'Option<u32>',
            },
            force_onboard_mbms: 'Null',
            clear_historic: {
                selector: 'PalletMigrationsHistoricCleanupSelector',
            },
        },
    },
    /**
     * Lookup368: pallet_migrations::MigrationCursor<bounded_collections::bounded_vec::BoundedVec<T, S>, BlockNumber>
     **/
    PalletMigrationsMigrationCursor: {
        _enum: {
            Active: 'PalletMigrationsActiveCursor',
            Stuck: 'Null',
        },
    },
    /**
     * Lookup370: pallet_migrations::ActiveCursor<bounded_collections::bounded_vec::BoundedVec<T, S>, BlockNumber>
     **/
    PalletMigrationsActiveCursor: {
        index: 'u32',
        innerCursor: 'Option<Bytes>',
        startedAt: 'u32',
    },
    /**
     * Lookup372: pallet_migrations::HistoricCleanupSelector<bounded_collections::bounded_vec::BoundedVec<T, S>>
     **/
    PalletMigrationsHistoricCleanupSelector: {
        _enum: {
            Specific: 'Vec<Bytes>',
            Wildcard: {
                limit: 'Option<u32>',
                previousCursor: 'Option<Bytes>',
            },
        },
    },
    /**
     * Lookup374: pallet_multisig::pallet::Call<T>
     **/
    PalletMultisigCall: {
        _enum: {
            as_multi_threshold_1: {
                otherSignatories: 'Vec<AccountId32>',
                call: 'Call',
            },
            as_multi: {
                threshold: 'u16',
                otherSignatories: 'Vec<AccountId32>',
                maybeTimepoint: 'Option<PalletMultisigTimepoint>',
                call: 'Call',
                maxWeight: 'SpWeightsWeightV2Weight',
            },
            approve_as_multi: {
                threshold: 'u16',
                otherSignatories: 'Vec<AccountId32>',
                maybeTimepoint: 'Option<PalletMultisigTimepoint>',
                callHash: '[u8;32]',
                maxWeight: 'SpWeightsWeightV2Weight',
            },
            cancel_as_multi: {
                threshold: 'u16',
                otherSignatories: 'Vec<AccountId32>',
                timepoint: 'PalletMultisigTimepoint',
                callHash: '[u8;32]',
            },
            poke_deposit: {
                threshold: 'u16',
                otherSignatories: 'Vec<AccountId32>',
                callHash: '[u8;32]',
            },
        },
    },
    /**
     * Lookup376: pallet_safe_mode::pallet::Call<T>
     **/
    PalletSafeModeCall: {
        _enum: {
            enter: 'Null',
            force_enter: 'Null',
            extend: 'Null',
            force_extend: 'Null',
            force_exit: 'Null',
            force_slash_deposit: {
                account: 'AccountId32',
                block: 'u32',
            },
            release_deposit: {
                account: 'AccountId32',
                block: 'u32',
            },
            force_release_deposit: {
                account: 'AccountId32',
                block: 'u32',
            },
        },
    },
    /**
     * Lookup377: pallet_tx_pause::pallet::Call<T>
     **/
    PalletTxPauseCall: {
        _enum: {
            pause: {
                fullName: '(Bytes,Bytes)',
            },
            unpause: {
                ident: '(Bytes,Bytes)',
            },
        },
    },
    /**
     * Lookup379: pallet_preimage::pallet::Call<T>
     **/
    PalletPreimageCall: {
        _enum: {
            note_preimage: {
                bytes: 'Bytes',
            },
            unnote_preimage: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
            request_preimage: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
            unrequest_preimage: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
            ensure_updated: {
                hashes: 'Vec<H256>',
            },
        },
    },
    /**
     * Lookup380: pallet_scheduler::pallet::Call<T>
     **/
    PalletSchedulerCall: {
        _enum: {
            schedule: {
                when: 'u32',
                maybePeriodic: 'Option<(u32,u32)>',
                priority: 'u8',
                call: 'Call',
            },
            cancel: {
                when: 'u32',
                index: 'u32',
            },
            schedule_named: {
                id: '[u8;32]',
                when: 'u32',
                maybePeriodic: 'Option<(u32,u32)>',
                priority: 'u8',
                call: 'Call',
            },
            cancel_named: {
                id: '[u8;32]',
            },
            schedule_after: {
                after: 'u32',
                maybePeriodic: 'Option<(u32,u32)>',
                priority: 'u8',
                call: 'Call',
            },
            schedule_named_after: {
                id: '[u8;32]',
                after: 'u32',
                maybePeriodic: 'Option<(u32,u32)>',
                priority: 'u8',
                call: 'Call',
            },
            set_retry: {
                task: '(u32,u32)',
                retries: 'u8',
                period: 'u32',
            },
            set_retry_named: {
                id: '[u8;32]',
                retries: 'u8',
                period: 'u32',
            },
            cancel_retry: {
                task: '(u32,u32)',
            },
            cancel_retry_named: {
                id: '[u8;32]',
            },
        },
    },
    /**
     * Lookup382: pallet_sudo::pallet::Error<T>
     **/
    PalletSudoError: {
        _enum: ['RequireSudo'],
    },
    /**
     * Lookup383: pallet_utility::pallet::Error<T>
     **/
    PalletUtilityError: {
        _enum: ['TooManyCalls'],
    },
    /**
     * Lookup386: pallet_proxy::ProxyDefinition<sp_core::crypto::AccountId32, creditcoin3_runtime::ProxyFilter, BlockNumber>
     **/
    PalletProxyProxyDefinition: {
        delegate: 'AccountId32',
        proxyType: 'Creditcoin3RuntimeProxyFilter',
        delay: 'u32',
    },
    /**
     * Lookup390: pallet_proxy::Announcement<sp_core::crypto::AccountId32, primitive_types::H256, BlockNumber>
     **/
    PalletProxyAnnouncement: {
        real: 'AccountId32',
        callHash: 'H256',
        height: 'u32',
    },
    /**
     * Lookup392: pallet_proxy::pallet::Error<T>
     **/
    PalletProxyError: {
        _enum: [
            'TooMany',
            'NotFound',
            'NotProxy',
            'Unproxyable',
            'Duplicate',
            'NoPermission',
            'Unannounced',
            'NoSelfProxy',
        ],
    },
    /**
     * Lookup393: pallet_identity::types::Registration<Balance, MaxJudgements, pallet_identity::legacy::IdentityInfo<FieldLimit>>
     **/
    PalletIdentityRegistration: {
        judgements: 'Vec<(u32,PalletIdentityJudgement)>',
        deposit: 'u128',
        info: 'PalletIdentityLegacyIdentityInfo',
    },
    /**
     * Lookup401: pallet_identity::types::RegistrarInfo<Balance, sp_core::crypto::AccountId32, IdField>
     **/
    PalletIdentityRegistrarInfo: {
        account: 'AccountId32',
        fee: 'u128',
        fields: 'u64',
    },
    /**
     * Lookup404: pallet_identity::types::AuthorityProperties<sp_core::crypto::AccountId32>
     **/
    PalletIdentityAuthorityProperties: {
        accountId: 'AccountId32',
        allocation: 'u32',
    },
    /**
     * Lookup405: pallet_identity::types::UsernameInformation<sp_core::crypto::AccountId32, Balance>
     **/
    PalletIdentityUsernameInformation: {
        owner: 'AccountId32',
        provider: 'PalletIdentityProvider',
    },
    /**
     * Lookup406: pallet_identity::types::Provider<Balance>
     **/
    PalletIdentityProvider: {
        _enum: {
            Allocation: 'Null',
            AuthorityDeposit: 'u128',
            System: 'Null',
        },
    },
    /**
     * Lookup408: pallet_identity::pallet::Error<T>
     **/
    PalletIdentityError: {
        _enum: [
            'TooManySubAccounts',
            'NotFound',
            'NotNamed',
            'EmptyIndex',
            'FeeChanged',
            'NoIdentity',
            'StickyJudgement',
            'JudgementGiven',
            'InvalidJudgement',
            'InvalidIndex',
            'InvalidTarget',
            'TooManyRegistrars',
            'AlreadyClaimed',
            'NotSub',
            'NotOwned',
            'JudgementForDifferentIdentity',
            'JudgementPaymentFailed',
            'InvalidSuffix',
            'NotUsernameAuthority',
            'NoAllocation',
            'InvalidSignature',
            'RequiresSignature',
            'InvalidUsername',
            'UsernameTaken',
            'NoUsername',
            'NotExpired',
            'TooEarly',
            'NotUnbinding',
            'AlreadyUnbinding',
            'InsufficientPrivileges',
        ],
    },
    /**
     * Lookup409: pallet_fast_unstake::types::UnstakeRequest<T>
     **/
    PalletFastUnstakeUnstakeRequest: {
        stashes: 'Vec<(AccountId32,u128)>',
        checked: 'Vec<u32>',
    },
    /**
     * Lookup412: pallet_fast_unstake::pallet::Error<T>
     **/
    PalletFastUnstakeError: {
        _enum: ['NotController', 'AlreadyQueued', 'NotFullyBonded', 'NotQueued', 'AlreadyHead', 'CallNotAllowed'],
    },
    /**
     * Lookup413: pallet_nomination_pools::PoolMember<T>
     **/
    PalletNominationPoolsPoolMember: {
        poolId: 'u32',
        points: 'u128',
        lastRecordedRewardCounter: 'u128',
        unbondingEras: 'BTreeMap<u32, u128>',
    },
    /**
     * Lookup418: pallet_nomination_pools::BondedPoolInner<T>
     **/
    PalletNominationPoolsBondedPoolInner: {
        commission: 'PalletNominationPoolsCommission',
        memberCounter: 'u32',
        points: 'u128',
        roles: 'PalletNominationPoolsPoolRoles',
        state: 'PalletNominationPoolsPoolState',
    },
    /**
     * Lookup419: pallet_nomination_pools::Commission<T>
     **/
    PalletNominationPoolsCommission: {
        current: 'Option<(Perbill,AccountId32)>',
        max: 'Option<Perbill>',
        changeRate: 'Option<PalletNominationPoolsCommissionChangeRate>',
        throttleFrom: 'Option<u32>',
        claimPermission: 'Option<PalletNominationPoolsCommissionClaimPermission>',
    },
    /**
     * Lookup421: pallet_nomination_pools::PoolRoles<sp_core::crypto::AccountId32>
     **/
    PalletNominationPoolsPoolRoles: {
        depositor: 'AccountId32',
        root: 'Option<AccountId32>',
        nominator: 'Option<AccountId32>',
        bouncer: 'Option<AccountId32>',
    },
    /**
     * Lookup422: pallet_nomination_pools::RewardPool<T>
     **/
    PalletNominationPoolsRewardPool: {
        lastRecordedRewardCounter: 'u128',
        lastRecordedTotalPayouts: 'u128',
        totalRewardsClaimed: 'u128',
        totalCommissionPending: 'u128',
        totalCommissionClaimed: 'u128',
    },
    /**
     * Lookup423: pallet_nomination_pools::SubPools<T>
     **/
    PalletNominationPoolsSubPools: {
        noEra: 'PalletNominationPoolsUnbondPool',
        withEra: 'BTreeMap<u32, PalletNominationPoolsUnbondPool>',
    },
    /**
     * Lookup424: pallet_nomination_pools::UnbondPool<T>
     **/
    PalletNominationPoolsUnbondPool: {
        points: 'u128',
        balance: 'u128',
    },
    /**
     * Lookup429: frame_support::PalletId
     **/
    FrameSupportPalletId: '[u8;8]',
    /**
     * Lookup430: pallet_nomination_pools::pallet::Error<T>
     **/
    PalletNominationPoolsError: {
        _enum: {
            PoolNotFound: 'Null',
            PoolMemberNotFound: 'Null',
            RewardPoolNotFound: 'Null',
            SubPoolsNotFound: 'Null',
            AccountBelongsToOtherPool: 'Null',
            FullyUnbonding: 'Null',
            MaxUnbondingLimit: 'Null',
            CannotWithdrawAny: 'Null',
            MinimumBondNotMet: 'Null',
            OverflowRisk: 'Null',
            NotDestroying: 'Null',
            NotNominator: 'Null',
            NotKickerOrDestroying: 'Null',
            NotOpen: 'Null',
            MaxPools: 'Null',
            MaxPoolMembers: 'Null',
            CanNotChangeState: 'Null',
            DoesNotHavePermission: 'Null',
            MetadataExceedsMaxLen: 'Null',
            Defensive: 'PalletNominationPoolsDefensiveError',
            PartialUnbondNotAllowedPermissionlessly: 'Null',
            MaxCommissionRestricted: 'Null',
            CommissionExceedsMaximum: 'Null',
            CommissionExceedsGlobalMaximum: 'Null',
            CommissionChangeThrottled: 'Null',
            CommissionChangeRateNotAllowed: 'Null',
            NoPendingCommission: 'Null',
            NoCommissionCurrentSet: 'Null',
            PoolIdInUse: 'Null',
            InvalidPoolId: 'Null',
            BondExtraRestricted: 'Null',
            NothingToAdjust: 'Null',
            NothingToSlash: 'Null',
            SlashTooLow: 'Null',
            AlreadyMigrated: 'Null',
            NotMigrated: 'Null',
            NotSupported: 'Null',
            Restricted: 'Null',
        },
    },
    /**
     * Lookup431: pallet_nomination_pools::pallet::DefensiveError
     **/
    PalletNominationPoolsDefensiveError: {
        _enum: [
            'NotEnoughSpaceInUnbondPool',
            'PoolNotFound',
            'RewardPoolNotFound',
            'SubPoolsNotFound',
            'BondedStashKilledPrematurely',
            'DelegationUnsupported',
            'SlashNotApplied',
        ],
    },
    /**
     * Lookup433: fp_rpc::TransactionStatus
     **/
    FpRpcTransactionStatus: {
        transactionHash: 'H256',
        transactionIndex: 'u32',
        from: 'H160',
        to: 'Option<H160>',
        contractAddress: 'Option<H160>',
        logs: 'Vec<EthereumLog>',
        logsBloom: 'EthbloomBloom',
    },
    /**
     * Lookup436: ethbloom::Bloom
     **/
    EthbloomBloom: '[u8;256]',
    /**
     * Lookup438: ethereum::receipt::ReceiptV4
     **/
    EthereumReceiptReceiptV4: {
        _enum: {
            Legacy: 'EthereumReceiptEip658ReceiptData',
            EIP2930: 'EthereumReceiptEip658ReceiptData',
            EIP1559: 'EthereumReceiptEip658ReceiptData',
            EIP7702: 'EthereumReceiptEip658ReceiptData',
        },
    },
    /**
     * Lookup439: ethereum::receipt::EIP658ReceiptData
     **/
    EthereumReceiptEip658ReceiptData: {
        statusCode: 'u8',
        usedGas: 'U256',
        logsBloom: 'EthbloomBloom',
        logs: 'Vec<EthereumLog>',
    },
    /**
     * Lookup440: ethereum::block::Block<ethereum::transaction::TransactionV3>
     **/
    EthereumBlock: {
        header: 'EthereumHeader',
        transactions: 'Vec<EthereumTransactionTransactionV3>',
        ommers: 'Vec<EthereumHeader>',
    },
    /**
     * Lookup441: ethereum::header::Header
     **/
    EthereumHeader: {
        parentHash: 'H256',
        ommersHash: 'H256',
        beneficiary: 'H160',
        stateRoot: 'H256',
        transactionsRoot: 'H256',
        receiptsRoot: 'H256',
        logsBloom: 'EthbloomBloom',
        difficulty: 'U256',
        number: 'U256',
        gasLimit: 'U256',
        gasUsed: 'U256',
        timestamp: 'u64',
        extraData: 'Bytes',
        mixHash: 'H256',
        nonce: 'EthereumTypesHashH64',
    },
    /**
     * Lookup442: ethereum_types::hash::H64
     **/
    EthereumTypesHashH64: '[u8;8]',
    /**
     * Lookup447: pallet_ethereum::pallet::Error<T>
     **/
    PalletEthereumError: {
        _enum: ['InvalidSignature', 'PreLogExists'],
    },
    /**
     * Lookup448: pallet_evm::CodeMetadata
     **/
    PalletEvmCodeMetadata: {
        _alias: {
            size_: 'size',
            hash_: 'hash',
        },
        size_: 'u64',
        hash_: 'H256',
    },
    /**
     * Lookup450: pallet_evm::pallet::Error<T>
     **/
    PalletEvmError: {
        _enum: [
            'BalanceLow',
            'FeeOverflow',
            'PaymentOverflow',
            'WithdrawFailed',
            'GasPriceTooLow',
            'InvalidNonce',
            'GasLimitTooLow',
            'GasLimitTooHigh',
            'InvalidChainId',
            'InvalidSignature',
            'Reentrancy',
            'TransactionMustComeFromEOA',
            'Undefined',
            'CreateOriginNotAllowed',
            'AuthorizationListTooLarge',
        ],
    },
    /**
     * Lookup451: pallet_hotfix_sufficients::pallet::Error<T>
     **/
    PalletHotfixSufficientsError: {
        _enum: ['MaxAddressCountExceeded'],
    },
    /**
     * Lookup453: attestor_primitives::Attestor<sp_core::crypto::AccountId32>
     **/
    AttestorPrimitivesAttestor: {
        blsPublicKey: 'Option<[u8;48]>',
        status: 'AttestorPrimitivesAttestorStatus',
        stash: 'AccountId32',
    },
    /**
     * Lookup455: attestor_primitives::AttestorStatus
     **/
    AttestorPrimitivesAttestorStatus: {
        _enum: ['Active', 'Idle', 'Waiting', 'Leaving'],
    },
    /**
     * Lookup457: pallet_attestation::pallet::RetiredAttestorBlsKeyEntry<sp_core::crypto::AccountId32>
     **/
    PalletAttestationRetiredAttestorBlsKeyEntry: {
        blsPublicKey: '[u8;48]',
        purgeAtEra: 'u32',
        stash: 'AccountId32',
    },
    /**
     * Lookup463: pallet_attestation::ledger::AttestorLedger<T>
     **/
    PalletAttestationLedgerAttestorLedger: {
        stash: 'AccountId32',
        totalStaked: 'Compact<u128>',
        active: 'Compact<u128>',
        unlocking: 'Vec<PalletAttestationLedgerUnlockChunk>',
    },
    /**
     * Lookup465: pallet_attestation::ledger::UnlockChunk<Balance>
     **/
    PalletAttestationLedgerUnlockChunk: {
        value: 'Compact<u128>',
        era: 'Compact<u32>',
    },
    /**
     * Lookup467: pallet_attestation::clear_or_revert::RemovedChainCleanupPhase
     **/
    PalletAttestationClearOrRevertRemovedChainCleanupPhase: {
        _enum: {
            ChillAttestors: 'Option<Bytes>',
            RetiredKeys: 'Null',
            BlsKeyOwners: 'Null',
            Invulnerables: 'Null',
            PeerKeys: 'Null',
            PeerKeyOwners: 'Null',
            KickedAttestors: 'Null',
        },
    },
    /**
     * Lookup468: pallet_attestation::clear_or_revert::CheckpointPruningState
     **/
    PalletAttestationClearOrRevertCheckpointPruningState: {
        stopHeight: 'u64',
        nextPivot: 'u64',
    },
    /**
     * Lookup469: pallet_attestation::pallet::Error<T>
     **/
    PalletAttestationError: {
        _enum: [
            'AlreadyAttestor',
            'AttestorListFull',
            'AddressNotAttestor',
            'InvulnerableListFull',
            'MaxInvulnerablesCannotBeChanged',
            'AddressIsNotInvulnerable',
            'InvalidAttestation',
            'NoPreviousDigest',
            'AttestationExists',
            'ChainNotSupported',
            'InvalidBlsPublicKey',
            'InvalidBlsSignature',
            'InvalidProofOfPossession',
            'CheckpointCreationError',
            'LastCheckpointEmpty',
            'CheckpointWidthIsZero',
            'CheckpointingQueueDrained',
            'AttestationNotFound',
            'CheckpointTargetNotFound',
            'InvalidAttestorAccount',
            'InsufficientBalance',
            'NotStash',
            'NoMoreChunks',
            'NotYourAttestor',
            'AlreadyBonded',
            'AttestorNotIdle',
            'NoSupportedChains',
            'InvalidAttestationInterval',
            'InvalidAttestationsPerCheckpoint',
            'InvalidMaxCatchup',
            'InvalidTargetSampleSize',
            'InvalidMaxAttestors',
            'TooManyAttestors',
            'AttestationFoundWhileImporting',
            'InvalidAttestationBlockNumber',
            'InvalidAttestorFound',
            'AttestorNotActive',
            'AttestorWithInvalidPublicKey',
            'MajorityNotReached',
            'BlsKeyAlreadyRegistered',
            'InsufficientUniqueSigners',
            'RetiredAttestorPendingFull',
            'AttestorAlreadyAuthorized',
            'NotPreAuthorizedToRegister',
            'ControllerRetiredByAnotherStash',
            'AttestorNotAuthorized',
            'NoFinalizedAttestation',
            'AttestationsAlreadyExist',
            'EmptyContinuityProof',
            'InvalidAttestationContinuityProof',
            'InvalidAttestationContinuityProofTail',
            'InvalidAttestationContinuityProofHead',
            'InvalidAttestationContinuityProofBlock',
            'InvalidAttestationContinuityProofBlockGenesis',
            'InvalidAttestationPrevDigest',
            'TooManyAttestations',
            'NoSuchCheckpoint',
            'LastCheckpointNotSet',
            'TriedToRevertDuringOngoingReversion',
            'AttestorAlreadyIdle',
            'AttestorChillAlreadyScheduled',
            'CheckpointMaintenanceInProgress',
            'EmptyCheckpointPatch',
            'CheckpointSuffixWipeTooLarge',
            'TooManyAttestationsForForwardPatchClear',
            'OversizedContinuityProof',
            'AttestationCleanupInProgress',
            'TooManyAttestationsInBlock',
            'InvalidMaxInvulnerables',
            'InvalidPeerKeyProof',
            'PeerKeyAlreadyRegistered',
            'PeerKeyNotRegistered',
            'PeerKeyRegistrationChanged',
            'AttestorKicked',
        ],
    },
    /**
     * Lookup470: supported_chains_primitives::SupportedChain
     **/
    SupportedChainsPrimitivesSupportedChain: {
        chainId: 'u64',
        chainName: 'Bytes',
        chainEncoding: 'AttestorPrimitivesChainEncodingVersion',
        maturityStrategy: 'Text',
    },
    /**
     * Lookup472: pallet_supported_chains::pallet::Error<T>
     **/
    PalletSupportedChainsError: {
        _enum: [
            'ChainAlreadyRegistered',
            'ChainNotSupported',
            'Arithmetic',
            'InvalidMaturityStrategy',
            'MaturityStrategyUnchanged',
            'ChainNameUnchanged',
            'TooManyChains',
        ],
    },
    /**
     * Lookup476: pallet_randomness::pallet::Error<T>
     **/
    PalletRandomnessError: 'Null',
    /**
     * Lookup478: pallet_membership::pallet::Error<T, I>
     **/
    PalletMembershipError: {
        _enum: ['AlreadyMember', 'NotMember', 'TooManyMembers'],
    },
    /**
     * Lookup479: pallet_migrations::pallet::Error<T>
     **/
    PalletMigrationsError: {
        _enum: ['Ongoing'],
    },
    /**
     * Lookup481: pallet_multisig::Multisig<BlockNumber, Balance, sp_core::crypto::AccountId32, MaxApprovals>
     **/
    PalletMultisigMultisig: {
        when: 'PalletMultisigTimepoint',
        deposit: 'u128',
        depositor: 'AccountId32',
        approvals: 'Vec<AccountId32>',
    },
    /**
     * Lookup483: pallet_multisig::pallet::Error<T>
     **/
    PalletMultisigError: {
        _enum: [
            'MinimumThreshold',
            'AlreadyApproved',
            'NoApprovalsNeeded',
            'TooFewSignatories',
            'TooManySignatories',
            'SignatoriesOutOfOrder',
            'SenderInSignatories',
            'NotFound',
            'NotOwner',
            'NoTimepoint',
            'WrongTimepoint',
            'UnexpectedTimepoint',
            'MaxWeightTooLow',
            'AlreadyStored',
        ],
    },
    /**
     * Lookup484: pallet_safe_mode::pallet::Error<T>
     **/
    PalletSafeModeError: {
        _enum: [
            'Entered',
            'Exited',
            'NotConfigured',
            'NoDeposit',
            'AlreadyDeposited',
            'CannotReleaseYet',
            'CurrencyError',
        ],
    },
    /**
     * Lookup485: pallet_tx_pause::pallet::Error<T>
     **/
    PalletTxPauseError: {
        _enum: ['IsPaused', 'IsUnpaused', 'Unpausable', 'NotFound'],
    },
    /**
     * Lookup488: pallet_preimage::OldRequestStatus<sp_core::crypto::AccountId32, Balance>
     **/
    PalletPreimageOldRequestStatus: {
        _enum: {
            Unrequested: {
                deposit: '(AccountId32,u128)',
                len: 'u32',
            },
            Requested: {
                deposit: 'Option<(AccountId32,u128)>',
                count: 'u32',
                len: 'Option<u32>',
            },
        },
    },
    /**
     * Lookup490: pallet_preimage::RequestStatus<sp_core::crypto::AccountId32, frame_support::traits::tokens::fungible::HoldConsideration<A, F, R, D, Fp>>
     **/
    PalletPreimageRequestStatus: {
        _enum: {
            Unrequested: {
                ticket: '(AccountId32,u128)',
                len: 'u32',
            },
            Requested: {
                maybeTicket: 'Option<(AccountId32,u128)>',
                count: 'u32',
                maybeLen: 'Option<u32>',
            },
        },
    },
    /**
     * Lookup495: pallet_preimage::pallet::Error<T>
     **/
    PalletPreimageError: {
        _enum: [
            'TooBig',
            'AlreadyNoted',
            'NotAuthorized',
            'NotNoted',
            'Requested',
            'NotRequested',
            'TooMany',
            'TooFew',
        ],
    },
    /**
     * Lookup498: pallet_scheduler::Scheduled<Name, frame_support::traits::preimages::Bounded<creditcoin3_runtime::RuntimeCall, sp_runtime::traits::BlakeTwo256>, BlockNumber, creditcoin3_runtime::OriginCaller, sp_core::crypto::AccountId32>
     **/
    PalletSchedulerScheduled: {
        maybeId: 'Option<[u8;32]>',
        priority: 'u8',
        call: 'FrameSupportPreimagesBounded',
        maybePeriodic: 'Option<(u32,u32)>',
        origin: 'Creditcoin3RuntimeOriginCaller',
    },
    /**
     * Lookup499: frame_support::traits::preimages::Bounded<creditcoin3_runtime::RuntimeCall, sp_runtime::traits::BlakeTwo256>
     **/
    FrameSupportPreimagesBounded: {
        _enum: {
            Legacy: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
            },
            Inline: 'Bytes',
            Lookup: {
                _alias: {
                    hash_: 'hash',
                },
                hash_: 'H256',
                len: 'u32',
            },
        },
    },
    /**
     * Lookup500: sp_runtime::traits::BlakeTwo256
     **/
    SpRuntimeBlakeTwo256: 'Null',
    /**
     * Lookup503: pallet_scheduler::RetryConfig<Period>
     **/
    PalletSchedulerRetryConfig: {
        totalRetries: 'u8',
        remaining: 'u8',
        period: 'u32',
    },
    /**
     * Lookup504: pallet_scheduler::pallet::Error<T>
     **/
    PalletSchedulerError: {
        _enum: ['FailedToSchedule', 'NotFound', 'TargetBlockNumberInPast', 'RescheduleNoChange', 'Named'],
    },
    /**
     * Lookup507: creditcoin3_runtime::check_sender::CheckSender<T>
     **/
    Creditcoin3RuntimeCheckSender: 'Null',
    /**
     * Lookup508: frame_system::extensions::check_spec_version::CheckSpecVersion<T>
     **/
    FrameSystemExtensionsCheckSpecVersion: 'Null',
    /**
     * Lookup509: frame_system::extensions::check_tx_version::CheckTxVersion<T>
     **/
    FrameSystemExtensionsCheckTxVersion: 'Null',
    /**
     * Lookup510: frame_system::extensions::check_genesis::CheckGenesis<T>
     **/
    FrameSystemExtensionsCheckGenesis: 'Null',
    /**
     * Lookup513: frame_system::extensions::check_nonce::CheckNonce<T>
     **/
    FrameSystemExtensionsCheckNonce: 'Compact<u32>',
    /**
     * Lookup514: frame_system::extensions::check_weight::CheckWeight<T>
     **/
    FrameSystemExtensionsCheckWeight: 'Null',
    /**
     * Lookup515: pallet_transaction_payment::ChargeTransactionPayment<T>
     **/
    PalletTransactionPaymentChargeTransactionPayment: 'Compact<u128>',
    /**
     * Lookup516: frame_metadata_hash_extension::CheckMetadataHash<T>
     **/
    FrameMetadataHashExtensionCheckMetadataHash: {
        mode: 'FrameMetadataHashExtensionMode',
    },
    /**
     * Lookup517: frame_metadata_hash_extension::Mode
     **/
    FrameMetadataHashExtensionMode: {
        _enum: ['Disabled', 'Enabled'],
    },
    /**
     * Lookup518: pallet_attestation::extensions::PrevalidateAttestationCommit<T>
     **/
    PalletAttestationExtensionsPrevalidateAttestationCommit: 'Null',
    /**
     * Lookup519: frame_system::extensions::weight_reclaim::WeightReclaim<T>
     **/
    FrameSystemExtensionsWeightReclaim: 'Null',
    /**
     * Lookup521: creditcoin3_runtime::Runtime
     **/
    Creditcoin3RuntimeRuntime: 'Null',
};
