//! Checks on self-contained Ethereum transactions that create a contract.

use crate::{Runtime, RuntimeCall, RuntimeOrigin, System};
use pallet_ethereum::{Call, RawOrigin, Transaction, TransactionAction};
use pallet_evm::AddressMapping as _;
use sp_core::H160;
use sp_runtime::{
    traits::{Dispatchable, PostDispatchInfoOf},
    DispatchResultWithInfo,
};

/// The init code of `call` when it is an Ethereum contract creation.
fn init_code(call: &RuntimeCall) -> Option<&[u8]> {
    let RuntimeCall::Ethereum(Call::transact { transaction }) = call else {
        return None;
    };
    let (action, input) = match transaction {
        Transaction::Legacy(t) => (&t.action, &t.input),
        Transaction::EIP2930(t) => (&t.action, &t.input),
        Transaction::EIP1559(t) => (&t.action, &t.input),
        Transaction::EIP7702(t) => (&t.destination, &t.data),
    };
    matches!(action, TransactionAction::Create).then_some(input.as_slice())
}

/// Whether `call` is a contract creation carrying more init code than the EVM accepts.
///
/// The EVM configuration caps init code (EIP-3860). A creation over the cap is not a valid
/// transaction, so it is refused before inclusion like any other malformed transaction.
pub fn exceeds_init_code_limit(call: &RuntimeCall) -> bool {
    let Some(limit) = <Runtime as pallet_evm::Config>::config().max_initcode_size else {
        return false;
    };
    init_code(call).is_some_and(|code| code.len() > limit)
}

/// Dispatches the self-contained Ethereum transaction `call` sent by `source`.
///
/// An included transaction uses up its sender's nonce whatever the outcome of its execution.
/// The executor takes the nonce of a message call first thing, but takes the nonce of a
/// contract creation part-way through, after checks that can end the creation early. This keeps
/// the two alike: a creation that was applied and left the nonce untouched has it taken here.
pub fn apply(
    call: RuntimeCall,
    source: H160,
) -> DispatchResultWithInfo<PostDispatchInfoOf<RuntimeCall>> {
    let sender = init_code(&call)
        .is_some()
        .then(|| <Runtime as pallet_evm::Config>::AddressMapping::into_account_id(source));
    let nonce_before = sender.as_ref().map(System::account_nonce);

    let result = call.dispatch(RuntimeOrigin::from(RawOrigin::EthereumTransaction(source)));

    match (sender, nonce_before, &result) {
        (Some(sender), Some(nonce_before), Ok(_)) => {
            if System::account_nonce(&sender) == nonce_before {
                System::inc_account_nonce(&sender);
            }
        }
        // An `Err` rolls back the fee and the nonce while the extrinsic stays in the block.
        // Validation mirrors every `Err` the dispatch can return today, so a transaction that
        // passed it never gets here. Log it loudly in case a future executor adds a new one.
        (_, _, Err(error)) => {
            log::error!(
                target: "runtime::ethereum",
                "self-contained transaction from {source:?} failed to dispatch: {error:?}"
            );
        }
        _ => {}
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Balances;
    use ethereum::{legacy::TransactionSignature, LegacyTransaction, LegacyTransactionMessage};
    use fp_self_contained::SelfContainedCall;
    use frame_support::{
        assert_ok,
        dispatch::GetDispatchInfo,
        traits::{fungible::Inspect, Get},
    };
    use parity_scale_codec::Encode;
    use sp_core::{ecdsa, Pair, H256, U256};
    use sp_runtime::{
        transaction_validity::{InvalidTransaction, TransactionValidityError},
        AccountId32, BuildStorage,
    };

    const INITIAL: u128 = 1_000 * 1_000_000_000_000_000_000;
    const GAS_LIMIT: u64 = 2_000_000;
    const CHAIN_ID: u64 = 42;

    fn key() -> ecdsa::Pair {
        ecdsa::Pair::from_seed(&[0x42; 32])
    }

    /// The Ethereum address of `key()`.
    fn sender() -> H160 {
        let message = [0x01; 32];
        let signature = key().sign_prehashed(&message);
        let public = sp_io::crypto::secp256k1_ecdsa_recover(&signature.0, &message)
            .ok()
            .expect("signature recovers");
        H160::from_slice(&sp_io::hashing::keccak_256(&public)[12..])
    }

    fn sender_account() -> AccountId32 {
        <Runtime as pallet_evm::Config>::AddressMapping::into_account_id(sender())
    }

    fn nonce() -> u32 {
        System::account_nonce(sender_account())
    }

    fn init_code_limit() -> usize {
        <Runtime as pallet_evm::Config>::config()
            .max_initcode_size
            .expect("the configured hard fork caps init code")
    }

    fn new_test_ext() -> sp_io::TestExternalities {
        let mut storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        pallet_balances::GenesisConfig::<Runtime> {
            balances: vec![(sender_account(), INITIAL)],
            ..Default::default()
        }
        .assimilate_storage(&mut storage)
        .unwrap();
        let mut ext = sp_io::TestExternalities::new(storage);
        ext.execute_with(|| {
            System::set_block_number(1);
            // An EIP-155 signature cannot encode chain id 0, the genesis default.
            pallet_evm_chain_id::ChainId::<Runtime>::put(CHAIN_ID);
        });
        ext
    }

    /// A signed legacy transaction from `sender()` at its current nonce.
    fn transaction(action: TransactionAction, input: Vec<u8>, gas_limit: u64) -> RuntimeCall {
        let chain_id: u64 = <Runtime as pallet_evm::Config>::ChainId::get();
        let message = LegacyTransactionMessage {
            nonce: U256::from(nonce()),
            gas_price: pallet_base_fee::BaseFeePerGas::<Runtime>::get() * 2,
            gas_limit: U256::from(gas_limit),
            action,
            value: U256::zero(),
            input,
            chain_id: Some(chain_id),
        };
        let signature = key().sign_prehashed(&message.hash().0);
        let v = u64::from(signature.0[64]) + 35 + 2 * chain_id;
        let signature = TransactionSignature::new(
            v,
            H256::from_slice(&signature.0[..32]),
            H256::from_slice(&signature.0[32..64]),
        )
        .expect("valid signature");
        RuntimeCall::Ethereum(Call::transact {
            transaction: Transaction::Legacy(LegacyTransaction {
                nonce: message.nonce,
                gas_price: message.gas_price,
                gas_limit: message.gas_limit,
                action: message.action,
                value: message.value,
                input: message.input,
                signature,
            }),
        })
    }

    fn creation(init_code_len: usize) -> RuntimeCall {
        transaction(TransactionAction::Create, vec![0; init_code_len], GAS_LIMIT)
    }

    fn signer(call: &RuntimeCall) -> H160 {
        call.check_self_contained()
            .expect("self-contained")
            .expect("signature recovers")
    }

    fn validate(call: &RuntimeCall) -> Result<(), TransactionValidityError> {
        call.validate_self_contained(
            &signer(call),
            &call.get_dispatch_info(),
            call.encoded_size(),
        )
        .expect("self-contained")
        .map(|_| ())
    }

    fn pre_dispatch(call: &RuntimeCall) -> Result<(), TransactionValidityError> {
        call.pre_dispatch_self_contained(
            &signer(call),
            &call.get_dispatch_info(),
            call.encoded_size(),
        )
        .expect("self-contained")
    }

    fn apply(call: RuntimeCall) {
        let source = signer(&call);
        assert_ok!(call.apply_self_contained(source).expect("self-contained"));
    }

    #[test]
    fn signer_is_the_funded_sender() {
        new_test_ext().execute_with(|| {
            assert_eq!(signer(&creation(1)), sender());
        });
    }

    #[test]
    fn creation_over_the_init_code_limit_is_refused() {
        new_test_ext().execute_with(|| {
            let call = creation(init_code_limit() + 1);
            assert!(exceeds_init_code_limit(&call));
            assert_eq!(validate(&call), Err(InvalidTransaction::Call.into()));
            assert_eq!(pre_dispatch(&call), Err(InvalidTransaction::Call.into()));
        });
    }

    #[test]
    fn creation_at_the_init_code_limit_is_accepted() {
        new_test_ext().execute_with(|| {
            let call = creation(init_code_limit());
            assert!(!exceeds_init_code_limit(&call));
            assert_ok!(validate(&call));
            assert_ok!(pre_dispatch(&call));
            apply(call);
            assert_eq!(nonce(), 1);
        });
    }

    #[test]
    fn message_call_is_never_measured_against_the_init_code_limit() {
        new_test_ext().execute_with(|| {
            let call = transaction(
                TransactionAction::Call(H160::repeat_byte(0xBB)),
                vec![0; init_code_limit() + 1],
                GAS_LIMIT,
            );
            assert!(!exceeds_init_code_limit(&call));
            assert_ok!(validate(&call));
            assert_ok!(pre_dispatch(&call));
            apply(call);
            assert_eq!(nonce(), 1);
        });
    }

    #[test]
    fn every_applied_creation_takes_exactly_one_nonce() {
        new_test_ext().execute_with(|| {
            // A creation the executor ends before it reaches its own nonce step.
            let before = Balances::balance(&sender_account());
            apply(creation(init_code_limit() + 1));
            assert_eq!(nonce(), 1);
            assert!(Balances::balance(&sender_account()) < before);

            // A creation that runs to completion is not counted twice.
            apply(creation(1));
            assert_eq!(nonce(), 2);

            // Message calls are left alone.
            apply(transaction(
                TransactionAction::Call(H160::repeat_byte(0xBB)),
                vec![],
                GAS_LIMIT,
            ));
            assert_eq!(nonce(), 3);
        });
    }

    /// Whether the executor alone, without `apply`, leaves the sender's nonce untouched when it
    /// runs `call`. The state is rolled back afterwards.
    fn executor_leaves_nonce(call: &RuntimeCall) -> bool {
        let source = signer(call);
        frame_support::storage::with_transaction(|| {
            let before = nonce();
            let result = call
                .clone()
                .dispatch(RuntimeOrigin::from(RawOrigin::EthereumTransaction(source)));
            assert_ok!(result);
            frame_support::storage::TransactionOutcome::Rollback(
                Ok::<_, sp_runtime::DispatchError>(nonce() == before),
            )
        })
        .expect("rolled back")
    }

    /// The executor meters an account read just before it takes a creation's nonce. A gas limit
    /// that leaves room for the transaction itself but not for that read passes validation and
    /// ends the creation early. The gas limits around that boundary, for an at-limit creation.
    fn gas_limits_around_the_early_exit() -> impl Iterator<Item = u64> {
        let ratio = <Runtime as pallet_evm::Config>::GasLimitPovSizeRatio::get();
        let boundary = ratio * init_code_limit() as u64;
        (boundary - 200 * ratio..boundary + 600 * ratio).step_by(16 * ratio as usize)
    }

    /// An at-limit creation that passes validation and that the executor ends before taking its
    /// nonce.
    fn valid_creation_ending_early() -> RuntimeCall {
        gas_limits_around_the_early_exit()
            .map(|gas_limit| {
                transaction(
                    TransactionAction::Create,
                    vec![0; init_code_limit()],
                    gas_limit,
                )
            })
            .find(|call| {
                validate(call).is_ok() && pre_dispatch(call).is_ok() && executor_leaves_nonce(call)
            })
            .expect("a valid creation the executor ends early")
    }

    #[test]
    fn applied_transaction_cannot_be_applied_again() {
        new_test_ext().execute_with(|| {
            let call = valid_creation_ending_early();
            apply(call.clone());
            assert_eq!(nonce(), 1);
            assert_eq!(validate(&call), Err(InvalidTransaction::Stale.into()));
            assert_eq!(pre_dispatch(&call), Err(InvalidTransaction::Stale.into()));
        });
    }

    #[test]
    fn valid_creation_takes_its_nonce_whatever_the_gas_limit() {
        let mut applied = 0;
        let mut ended_early = 0;
        for gas_limit in gas_limits_around_the_early_exit() {
            new_test_ext().execute_with(|| {
                let call = transaction(
                    TransactionAction::Create,
                    vec![0; init_code_limit()],
                    gas_limit,
                );
                if validate(&call).is_ok() && pre_dispatch(&call).is_ok() {
                    if executor_leaves_nonce(&call) {
                        ended_early += 1;
                    }
                    apply(call);
                    assert_eq!(nonce(), 1, "gas limit {gas_limit}");
                    applied += 1;
                }
            });
        }
        assert!(
            ended_early > 0,
            "the sweep must cover valid creations the executor ends early"
        );
        assert!(
            applied > ended_early,
            "the sweep must also cover creations that run"
        );
    }
}
