//! Sender check used in the transaction extension tuple.

use crate::evm_origin::is_restricted_account;
use core::marker::PhantomData;
use frame_support::{
    pallet_prelude::TransactionSource,
    traits::{Contains, OriginTrait},
    DefaultNoBound,
};
use frame_system::{CheckNonZeroSender, Config};
use parity_scale_codec::{Decode, DecodeWithMemTracking, Encode};
use scale_info::TypeInfo;
use sp_core::crypto::AccountId32;
use sp_runtime::{
    impl_tx_ext_default,
    traits::{DispatchInfoOf, Implication, TransactionExtension, ValidateResult},
    transaction_validity::InvalidTransaction,
    Weight,
};

/// `frame_system::CheckNonZeroSender` plus the runtime's account restrictions and the call filter.
/// Keeps its identifier and encoding.
///
/// A signed call the filter refuses (safe mode, `TxPause`) would otherwise be included and charged
/// its fee only to fail with `CallFiltered`; it is refused before inclusion instead.
#[derive(Encode, Decode, DecodeWithMemTracking, DefaultNoBound, Clone, Eq, PartialEq, TypeInfo)]
#[scale_info(skip_type_params(T))]
pub struct CheckSender<T>(PhantomData<T>);

impl<T> core::fmt::Debug for CheckSender<T> {
    #[cfg(feature = "std")]
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "CheckSender")
    }

    #[cfg(not(feature = "std"))]
    fn fmt(&self, _: &mut core::fmt::Formatter) -> core::fmt::Result {
        Ok(())
    }
}

impl<T> CheckSender<T> {
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T: Config<AccountId = AccountId32> + Send + Sync> TransactionExtension<T::RuntimeCall>
    for CheckSender<T>
{
    const IDENTIFIER: &'static str = CheckNonZeroSender::<T>::IDENTIFIER;
    type Implicit = ();
    type Val = ();
    type Pre = ();

    fn weight(&self, call: &T::RuntimeCall) -> Weight {
        CheckNonZeroSender::<T>::new().weight(call)
    }

    fn validate(
        &self,
        origin: T::RuntimeOrigin,
        call: &T::RuntimeCall,
        info: &DispatchInfoOf<T::RuntimeCall>,
        len: usize,
        self_implicit: Self::Implicit,
        inherited_implication: &impl Implication,
        source: TransactionSource,
    ) -> ValidateResult<Self::Val, T::RuntimeCall> {
        let (validity, (), origin) = CheckNonZeroSender::<T>::new().validate(
            origin,
            call,
            info,
            len,
            self_implicit,
            inherited_implication,
            source,
        )?;
        if let Some(signer) = origin.as_signer() {
            if is_restricted_account(signer) {
                return Err(InvalidTransaction::BadSigner.into());
            }
            if !T::BaseCallFilter::contains(call) {
                return Err(InvalidTransaction::Call.into());
            }
        }
        Ok((validity, (), origin))
    }

    impl_tx_ext_default!(T::RuntimeCall; prepare);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Runtime, RuntimeCall, RuntimeOrigin, System};
    use frame_support::{assert_ok, dispatch::DispatchInfo};
    use sp_core::{ed25519, sr25519, Pair};
    use sp_runtime::{
        traits::DispatchTransaction,
        transaction_validity::{TransactionSource::External, TransactionValidityError},
        BuildStorage,
    };

    fn new_test_ext() -> sp_io::TestExternalities {
        let storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        let mut ext = sp_io::TestExternalities::new(storage);
        ext.execute_with(|| System::set_block_number(1));
        ext
    }

    fn validate(who: AccountId32) -> Result<(), TransactionValidityError> {
        let call = RuntimeCall::System(frame_system::Call::remark { remark: vec![] });
        CheckSender::<Runtime>::new()
            .validate_only(
                RuntimeOrigin::signed(who),
                &call,
                &DispatchInfo::default(),
                0,
                External,
                0,
            )
            .map(|_| ())
    }

    #[test]
    fn identifier_and_encoding_match_check_non_zero_sender() {
        assert_eq!(
            <CheckSender<Runtime> as TransactionExtension<RuntimeCall>>::IDENTIFIER,
            "CheckNonZeroSender"
        );
        assert!(CheckSender::<Runtime>::new().encode().is_empty());
    }

    #[test]
    fn restricted_senders_are_bad_signers() {
        new_test_ext().execute_with(|| {
            let bad = InvalidTransaction::BadSigner.into();
            assert_eq!(validate(AccountId32::new([0; 32])), Err(bad));
            let mut other = [0u8; 32];
            other[31] = 0x80;
            assert_eq!(validate(AccountId32::new(other)), Err(bad));
            let mut third = [0u8; 32];
            third[0] = 1;
            assert_eq!(validate(AccountId32::new(third)), Err(bad));
        });
    }

    #[test]
    fn other_senders_pass() {
        new_test_ext().execute_with(|| {
            assert_ok!(validate(AccountId32::new(
                ed25519::Pair::from_seed(&[1; 32]).public().0
            )));
            assert_ok!(validate(AccountId32::new(
                sr25519::Pair::from_seed(&[2; 32]).public().0
            )));
            assert_ok!(validate(AccountId32::new([0x5A; 32])));
        });
    }
}
