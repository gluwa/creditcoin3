//! Origin for the Substrate-signed `pallet_evm` dispatchables.

use ed25519_dalek::VerifyingKey;
use frame_system::RawOrigin;
use pallet_evm::{EnsureAddressOrigin, EnsureAddressTruncated};
use sp_core::{crypto::AccountId32, H160};

/// Whether `who` is not allowed to sign.
pub fn is_restricted_account(who: &AccountId32) -> bool {
    VerifyingKey::from_bytes(AsRef::<[u8; 32]>::as_ref(who)).is_ok_and(|key| key.is_weak())
}

/// `EnsureAddressTruncated` with the runtime's account restrictions.
pub struct EnsureAddressTruncatedRestricted;

impl<OuterOrigin> EnsureAddressOrigin<OuterOrigin> for EnsureAddressTruncatedRestricted
where
    OuterOrigin: Into<Result<RawOrigin<AccountId32>, OuterOrigin>> + From<RawOrigin<AccountId32>>,
{
    type Success = AccountId32;

    fn try_address_origin(address: &H160, origin: OuterOrigin) -> Result<AccountId32, OuterOrigin> {
        if address.is_zero() {
            return Err(origin);
        }
        let who = EnsureAddressTruncated::try_address_origin(address, origin)?;
        if is_restricted_account(&who) {
            return Err(OuterOrigin::from(RawOrigin::Signed(who)));
        }
        Ok(who)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Runtime, RuntimeOrigin, System};
    use frame_support::{assert_noop, assert_ok};
    use hex_literal::hex;
    use sp_core::{ed25519, sr25519, Pair};
    use sp_runtime::{traits::BadOrigin, BuildStorage};

    const RESTRICTED: [[u8; 32]; 14] = [
        hex!("0100000000000000000000000000000000000000000000000000000000000000"),
        hex!("ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f"),
        hex!("0000000000000000000000000000000000000000000000000000000000000000"),
        hex!("0000000000000000000000000000000000000000000000000000000000000080"),
        hex!("26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05"),
        hex!("26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85"),
        hex!("c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a"),
        hex!("c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa"),
        hex!("0100000000000000000000000000000000000000000000000000000000000080"),
        hex!("ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"),
        hex!("edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f"),
        hex!("edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"),
        hex!("eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f"),
        hex!("eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"),
    ];

    fn new_test_ext() -> sp_io::TestExternalities {
        let storage = frame_system::GenesisConfig::<Runtime>::default()
            .build_storage()
            .unwrap();
        let mut ext = sp_io::TestExternalities::new(storage);
        ext.execute_with(|| System::set_block_number(1));
        ext
    }

    fn truncated(who: &AccountId32) -> H160 {
        H160::from_slice(&AsRef::<[u8; 32]>::as_ref(who)[0..20])
    }

    fn try_origin(address: H160, who: &AccountId32) -> Result<AccountId32, RuntimeOrigin> {
        EnsureAddressTruncatedRestricted::try_address_origin(
            &address,
            RuntimeOrigin::signed(who.clone()),
        )
    }

    #[test]
    fn other_accounts_are_not_restricted() {
        let accounts = [
            AccountId32::new(ed25519::Pair::from_seed(&[1; 32]).public().0),
            AccountId32::new(sr25519::Pair::from_seed(&[2; 32]).public().0),
            AccountId32::new([0x5A; 32]),
            <crate::AddressMapping as pallet_evm::AddressMapping<AccountId32>>::into_account_id(
                H160::zero(),
            ),
        ];
        for who in accounts {
            assert!(!is_restricted_account(&who), "{who:?}");
        }
    }

    #[test]
    fn origin_keeps_the_truncated_rule() {
        let stash = AccountId32::new([0x5A; 32]);
        assert_eq!(
            try_origin(truncated(&stash), &stash).ok(),
            Some(stash.clone())
        );
        assert!(try_origin(H160::repeat_byte(0xBB), &stash).is_err());
        assert!(EnsureAddressTruncatedRestricted::try_address_origin(
            &H160::zero(),
            RuntimeOrigin::root()
        )
        .is_err());
    }

    #[test]
    fn origin_rejects_the_zero_address_for_any_signer() {
        let mut zero_prefixed = [0u8; 32];
        zero_prefixed[31] = 0x11;
        let who = AccountId32::new(zero_prefixed);
        assert!(!is_restricted_account(&who));
        assert_eq!(truncated(&who), H160::zero());
        assert!(try_origin(H160::zero(), &who).is_err());
    }

    #[test]
    fn origin_rejects_restricted_accounts() {
        for encoding in RESTRICTED {
            let who = AccountId32::new(encoding);
            assert!(
                try_origin(truncated(&who), &who).is_err(),
                "{encoding:02x?}"
            );
        }
    }

    #[test]
    fn restricted_account_cannot_withdraw() {
        new_test_ext().execute_with(|| {
            let who = AccountId32::new(RESTRICTED[3]);
            assert_noop!(
                pallet_evm::Pallet::<Runtime>::withdraw(
                    RuntimeOrigin::signed(who),
                    H160::zero(),
                    1
                ),
                BadOrigin
            );
        });
    }

    #[test]
    fn account_can_withdraw_from_its_truncated_address() {
        new_test_ext().execute_with(|| {
            let stash = AccountId32::new([0x5A; 32]);
            let address = truncated(&stash);
            let mapped =
                <crate::AddressMapping as pallet_evm::AddressMapping<AccountId32>>::into_account_id(
                    address,
                );
            let amount = 10 * crate::CTC;
            let _ =
                <crate::Balances as frame_support::traits::Currency<AccountId32>>::deposit_creating(
                    &mapped, amount,
                );
            assert_ok!(pallet_evm::Pallet::<Runtime>::withdraw(
                RuntimeOrigin::signed(stash.clone()),
                address,
                amount / 2
            ));
            assert_eq!(crate::Balances::free_balance(&stash), amount / 2);
        });
    }
}
