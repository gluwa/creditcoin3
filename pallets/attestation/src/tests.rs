use super::*;
use crate::clear_or_revert::{
    CheckpointPruningState, RemovedChainCleanupPhase, MAX_ATTESTATIONS_CLEARED_PER_BLOCK,
    MAX_CHECKPOINTS_CLEARED_PER_BLOCK, MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK,
};
use crate::impls::ONE_TENTH_CTC;
use crate::mock::*;
use crate::Call;
use attestor_primitives::{
    block::Block, block::ContinuityProof, AttestationCheckpoint,
    AttestationData as AttestationPrimitive, AttestorStatus, ChainKey, SignedAttestation,
};
use attestor_primitives::{BlsPublicKey, BlsSignature, ChainEncodingVersion, Digest};
use bls_signatures::{aggregate, key::Serialize, PrivateKey, PublicKey};
use continuity_dev::construct_fragment;
use frame_support::{
    assert_err, assert_noop, assert_ok,
    dispatch::{GetDispatchInfo, Pays},
    BoundedVec,
};
use parity_scale_codec::Encode as _;
use sp_core::Pair as _;
use sp_core::{Get, H256};
use sp_io::TestExternalities;
use sp_runtime::traits::BadOrigin;
use sp_std::collections::vec_deque::VecDeque;
use sp_std::ops::RangeInclusive;
use supported_chains_primitives::chain_removal_listener::ChainRemovalListenerWeight;
use supported_chains_primitives::provider::SupportedChainsProvider;

/// First filler account id used by [`pad_active_attestors`]. Far above the `STASH_*` /
/// `ATTESTOR_*` range in `mock.rs` so padding can never collide with a real test account.
const ACTIVE_ATTESTOR_FILLER_BASE: AccountId = 1_000;

/// Pad `ActiveAttestors` for `chain_key` up to `size` with accounts that never sign.
///
/// The quorum is `2/3+1` of `|ActiveAttestors|`, so a test that needs an *unmet* threshold must
/// have more active attestors than signers — `TargetSampleSize` cannot do it, being inert.
/// Padding is enough for that: the
/// filler ids are never listed in an attestation, so they move the denominator only and need no
/// BLS key, `Attestors` row, stash, or balance.
///
/// Call this *after* any `force_election` / `progress_to_block` that rebuilds `ActiveAttestors`,
/// since the election overwrites the map wholesale.
fn pad_active_attestors(chain_key: ChainKey, size: usize) {
    ActiveAttestors::<Test>::mutate(chain_key, |active| {
        let mut next = ACTIVE_ATTESTOR_FILLER_BASE;
        while active.len() < size {
            if !active.contains(&next) {
                active.push(next);
            }
            next += 1;
        }
    });
}

#[derive(Debug, Clone)]
pub struct Attestor {
    pub stash: RuntimeOrigin,
    pub stash_id: AccountId,
    pub attestor_id: AccountId,
    #[allow(dead_code)]
    pub attestor_origin: RuntimeOrigin,
    private_key: PrivateKey,
    pub public_key: BlsPublicKey,
    pub signature: BlsSignature,
}

impl Attestor {
    pub fn new(stash_id: u64, attestor_id: u64) -> Self {
        let rng = sp_core::H256::random().0;
        let private_key = PrivateKey::new(rng);
        let public_key: BlsPublicKey = private_key.public_key().as_bytes()[..].try_into().unwrap();
        // The proof of possession is bound to `(chain_key, attestor_id)`, so it can only be
        // minted for a specific claimant on a specific chain. Pre-built for the chain nearly
        // every test uses; `pop_for` covers the rest and the negative cases.
        let signature = Self::sign_pop(&private_key, SUPPORTED_CHAIN_KEY, attestor_id, &public_key);

        let stash = RuntimeOrigin::signed(stash_id);

        Self {
            stash,
            stash_id,
            attestor_id,
            attestor_origin: RuntimeOrigin::signed(attestor_id),
            private_key,
            public_key,
            signature,
        }
    }

    /// Mint a proof of possession for an arbitrary `(chain_key, attestor_id)` pair.
    ///
    /// Passing a pair other than this attestor's own is how the replay tests build the proof an
    /// attacker would have copied off the wire.
    pub fn pop_for(&self, chain_key: ChainKey, attestor_id: mock::AccountId) -> BlsSignature {
        Self::sign_pop(&self.private_key, chain_key, attestor_id, &self.public_key)
    }

    fn sign_pop(
        private_key: &PrivateKey,
        chain_key: ChainKey,
        attestor_id: mock::AccountId,
        public_key: &BlsPublicKey,
    ) -> BlsSignature {
        let message = attestor_primitives::proof_of_possession_message(
            chain_key,
            attestor_id.encode().as_slice(),
            public_key,
        );
        private_key.sign(message).as_bytes()[..].try_into().unwrap()
    }

    pub fn sign(&self, message: &[u8]) -> BlsSignature {
        self.private_key.sign(message).as_bytes()[..]
            .try_into()
            .unwrap()
    }

    pub fn private_key(&self) -> PrivateKey {
        self.private_key
    }
}

pub fn create_signed_attestation(
    attestors: Vec<Attestor>,
    chain_key: ChainKey,
    header_number: u64,
    prev_digest: Option<H256>,
    continuity_proof: Option<ContinuityProof>,
) -> SignedAttestation<H256, mock::AccountId> {
    let continuity_proof = if let Some(p) = continuity_proof {
        p
    } else {
        construct_fragment(
            prev_digest,
            RangeInclusive::new(1, header_number.saturating_sub(1)),
        )
    };

    let attestation_prev_digest = (!continuity_proof.is_empty()).then(|| {
        let start = header_number.saturating_sub(continuity_proof.len() as u64);
        continuity_proof.compute_continuity_digest(start)
    });

    let attestation = AttestationPrimitive {
        chain_key,
        header_number,
        header_hash: H256::random(),
        root: H256::from([0; 32]),
        prev_digest: attestation_prev_digest,
    };

    self::bls_sign_attestation(attestors, attestation, continuity_proof)
}

pub fn bls_sign_attestation(
    attestors: Vec<Attestor>,
    attestation: AttestationPrimitive<H256>,
    continuity_proof: ContinuityProof,
) -> SignedAttestation<H256, mock::AccountId> {
    let mut signatures = Vec::new();
    for attestor in attestors.iter() {
        let signature = attestor.sign(&attestation.serialize());
        let bls_sig = bls_signatures::Signature::from_bytes(&signature[..])
            .expect("Failed to create signature");

        signatures.push(bls_sig);
    }
    let aggregated_signature = aggregate(&signatures).expect("Failed to aggregate signatures");

    SignedAttestation {
        attestation,
        signature: aggregated_signature.as_bytes()[..]
            .try_into()
            .expect("Failed to convert to array"),
        attestors: attestors.iter().map(|a| a.attestor_id).collect::<Vec<_>>(),
        continuity_proof,
    }
}

pub fn create_checkpoint(
    attestaion_interval: u64,
    mut last_digest: Option<H256>,
    attestors: Vec<Attestor>,
) -> (
    Vec<SignedAttestation<H256, mock::AccountId>>,
    Option<Digest>,
) {
    let attestations = Vec::new();
    for i in 0..attestaion_interval {
        let attestation_header_number = attestaion_interval * i;
        let fragment_start = attestation_header_number.saturating_sub(attestaion_interval) + 1;
        let fragment = construct_fragment(
            last_digest,
            RangeInclusive::new(fragment_start, attestation_header_number.saturating_sub(1)),
        );

        let attestation = create_signed_attestation(
            attestors.clone(),
            SUPPORTED_CHAIN_KEY,
            attestation_header_number,
            last_digest,
            Some(fragment),
        );
        last_digest = Some(attestation.digest());

        assert_ok!(Attestation::commit_attestation(
            attestors[0].attestor_origin.clone(),
            attestation.clone()
        ));
    }
    (attestations, last_digest)
}

fn insert_checkpoint_and_bucket_entry<Test: pallet::Config>(
    chain_key: ChainKey,
    block_number: u64,
    digest: Digest,
) {
    Checkpoints::<Test>::insert(chain_key, block_number, digest);
    let checkpoint_pivot = Pallet::<Test>::compute_block_index_for(block_number);
    CheckpointBuckets::<Test>::insert((chain_key, checkpoint_pivot, block_number), ());
}

#[test]
fn test_create_signed_attestation_consistency() {
    let attestors = vec![Attestor::new(STASH_1, ATTESTOR_1)];

    // Test with default continuity proof (non-empty)
    let chain_key = 1;
    let header_number = 10u64;
    let prev_digest = Some(H256::from_low_u64_be(42));
    let signed = create_signed_attestation(
        attestors.clone(),
        chain_key,
        header_number,
        prev_digest,
        None,
    );

    // Verify attestation fields
    assert_eq!(signed.attestation.chain_key, chain_key);
    assert_eq!(signed.attestation.header_number, header_number);
    assert_eq!(signed.attestation.root, H256::from([0; 32]));

    // Verify continuity proof is consistent with attestation
    let start = header_number.saturating_sub(signed.continuity_proof.len() as u64);
    let expected_prev_digest = (!signed.continuity_proof.is_empty())
        .then(|| signed.continuity_proof.compute_continuity_digest(start));
    assert_eq!(signed.attestation.prev_digest, expected_prev_digest);

    // Verify continuity proof tail chains from the provided prev_digest
    if !signed.continuity_proof.is_empty() {
        assert_eq!(
            signed.continuity_proof.tail_prev_digest(),
            prev_digest,
            "tail_prev_digest should match the provided prev_digest"
        );
    }

    // Verify attestors list
    assert_eq!(signed.attestors.len(), 1);
    assert_eq!(signed.attestors[0], attestors[0].attestor_id);

    // Test with empty continuity proof (header_number = 1, range is 1..=0 which is empty)
    let signed_empty = create_signed_attestation(
        attestors.clone(),
        chain_key,
        1,
        None,
        Some(ContinuityProof::default()),
    );
    assert!(signed_empty.continuity_proof.is_empty());
    assert_eq!(signed_empty.attestation.prev_digest, None);
    assert_eq!(signed_empty.attestation.chain_key, chain_key);
    assert_eq!(signed_empty.attestation.header_number, 1);
    assert_eq!(signed_empty.continuity_proof.tail_prev_digest(), None);
}

#[test]
fn set_min_bond_requirement_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_min_bond_requirement(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, 200),
            BadOrigin
        );
    })
}

#[test]
fn set_min_bond_requirement_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_min_bond_requirement(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                200
            ),
            BadOrigin
        );
    })
}

#[test]
fn set_min_bond_requirement_should_update_storage_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        let min_bond_requirement = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);
        assert_eq!(min_bond_requirement, 100_000_000_000_000_000_000);

        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            200
        ));

        let min_bond_requirement = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);
        assert_eq!(min_bond_requirement, 200);

        System::assert_last_event(
            crate::Event::MinBondRequirementUpdated(SUPPORTED_CHAIN_KEY, 200).into(),
        );
    })
}

#[test]
fn set_min_bond_requirement_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            200
        ));
    })
}

#[test]
fn set_max_attestors_should_update_storage_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        // Stay at-or-below the mock runtime ceiling (`MaxAttestorsDefault = 100`).
        let max_attestors = 50;

        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            max_attestors
        ));

        let from_storage = Attestation::max_attestors(SUPPORTED_CHAIN_KEY);
        assert_eq!(from_storage, max_attestors);

        System::assert_last_event(
            crate::Event::MaxAttestorsChanged(SUPPORTED_CHAIN_KEY, max_attestors).into(),
        );
    })
}

#[test]
fn set_max_attestors_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let max_attestors = 50;

        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            max_attestors
        ));
    })
}

#[test]
fn set_max_attestors_rejects_zero() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_max_attestors(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, 0),
            Error::<Test>::InvalidMaxAttestors
        );
    })
}

#[test]
fn set_max_attestors_rejects_above_runtime_ceiling() {
    ExtBuilder.build_and_execute(|| {
        // Mock runtime ceiling is `MaxAttestorsDefault = 100`. Anything above it must be
        // rejected: the runtime ceiling backs the `BoundedVec` capacities used elsewhere
        // and drives the `commit_attestation` weight benchmark, so silently storing a
        // higher per-chain value would overflow those bounds or undercharge weight.
        assert_noop!(
            Attestation::set_max_attestors(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, 101),
            Error::<Test>::InvalidMaxAttestors
        );
    })
}

#[test]
fn set_max_attestors_rejects_unsupported_chain() {
    ExtBuilder.build_and_execute(|| {
        let unsupported_chain: ChainKey = 999;
        assert_noop!(
            Attestation::set_max_attestors(RuntimeOrigin::root(), unsupported_chain, 50),
            Error::<Test>::ChainNotSupported
        );
    })
}

#[test]
fn chill_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::chill(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            BadOrigin
        );
    })
}

#[test]
fn chill_should_error_when_not_signed_by_an_attestor() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::chill(
                RuntimeOrigin::signed(STASH_1),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            Error::<Test>::AddressNotAttestor,
        );
    })
}

#[test]
fn chill_should_error_when_attestor_is_idle() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_noop!(
            Attestation::chill(
                RuntimeOrigin::signed(STASH_1),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            Error::<Test>::AttestorAlreadyIdle
        );
    })
}

#[test]
fn voluntary_chill_from_active_sets_leaving_then_idle_and_emits_chilled_on_epoch() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));

        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.status, AttestorStatus::Active);
        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        assert_ok!(Attestation::chill(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.status, AttestorStatus::Leaving);
        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.status, AttestorStatus::Idle);
        assert!(!ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        System::assert_has_event(
            crate::Event::AttestorChilled(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        );
    })
}

#[test]
fn register_attestor_should_update_storage_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));
        System::assert_last_event(
            crate::Event::AttestorRegistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        );
    })
}

#[test]
fn register_attestor_should_create_ledger_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        // assert_eq!(Attestors::<Test>::count(), 1);
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        assert_eq!(attestor.bls_public_key, None);
        assert_eq!(attestor.status, AttestorStatus::Idle);

        let min_bond_requirement = MinBondRequirement::<Test>::get(SUPPORTED_CHAIN_KEY);

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);

        System::assert_last_event(
            crate::Event::AttestorRegistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        );
    })
}

#[test]
fn register_attestor_without_sufficient_funds_should_fail() {
    ExtBuilder.build_and_execute(|| {
        // Set min bond
        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            10_000_000_000_000_000_000_000_000
        ));

        let att = Attestor::new(STASH_3, ATTESTOR_1);
        assert_noop!(
            Attestation::register_attestor(att.stash, SUPPORTED_CHAIN_KEY, att.attestor_id),
            Error::<Test>::InsufficientBalance
        );

        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, 0);
    })
}

#[test]
fn register_attestor_without_sufficient_funds_should_fail_2() {
    ExtBuilder.build_and_execute(|| {
        let free_balance = Attestation::get_free_balance(&STASH_3);
        // 1_000_000_000_000_000_000_000 balance - 500 existential deposit
        assert_eq!(free_balance, 999_999_999_999_999_999_500);

        // Set min bond
        // Balance of Stash 3 is 1_000_000_000_000_000_000_000
        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            600_000_000_000_000_000_000
        ));

        let att = Attestor::new(STASH_3, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let free_balance = Attestation::get_free_balance(&STASH_3);
        assert_eq!(
            free_balance + ONE_TENTH_CTC as u128,
            399_999_999_999_999_999_500
        );

        // We should not be able to register another attestor because we don't have enough funds
        let att = Attestor::new(STASH_3, ATTESTOR_2);
        assert_noop!(
            Attestation::register_attestor(att.stash, SUPPORTED_CHAIN_KEY, att.attestor_id),
            Error::<Test>::InsufficientBalance
        );
    })
}

#[test]
fn register_attestor_requires_funds_for_bond_and_controller_funding() {
    ExtBuilder.build_and_execute(|| {
        let free_balance = Attestation::get_free_balance(&STASH_3);

        // Covers the bond but not the controller funding on top of it.
        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            free_balance
        ));
        let att = Attestor::new(STASH_3, ATTESTOR_1);
        assert_noop!(
            Attestation::register_attestor(att.stash.clone(), SUPPORTED_CHAIN_KEY, att.attestor_id),
            Error::<Test>::InsufficientBalance
        );

        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            free_balance - ONE_TENTH_CTC as u128
        ));
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        // The recorded bond is fully backed by the stash balance.
        let ledger = Ledger::<Test>::get(STASH_3).unwrap();
        assert!(Balances::free_balance(STASH_3) >= ledger.total_staked);
    })
}

#[test]
fn bond_extra_never_records_a_partial_bond() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_3, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        let before = Ledger::<Test>::get(STASH_3).unwrap();

        // Less free balance than the bond left: nothing is added to the ledger.
        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            Balances::free_balance(STASH_3) - before.total_staked + 1
        ));
        assert_noop!(
            Attestation::bond_extra(SUPPORTED_CHAIN_KEY, &STASH_3),
            Error::<Test>::InsufficientBalance
        );
        assert_eq!(
            Ledger::<Test>::get(STASH_3).unwrap().total_staked,
            before.total_staked
        );
    })
}

#[test]
fn unregistering_settles_the_bond_recorded_at_registration() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        let bond = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);
        assert_eq!(
            Attestation::attestor_collateral(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            Some(bond)
        );

        // Lowering the minimum to zero must not strand the stake.
        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            0
        ));
        assert_ok!(Attestation::unregister_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let ledger = Ledger::<Test>::get(STASH_1).unwrap();
        assert_eq!(ledger.active, 0);
        assert_eq!(ledger.unlocking.iter().map(|c| c.value).sum::<u128>(), bond);
        assert_eq!(
            Attestation::attestor_collateral(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            None
        );
    })
}

#[test]
fn raising_the_minimum_does_not_release_a_shared_stashes_other_bonds() {
    ExtBuilder.build_and_execute(|| {
        let first = Attestor::new(STASH_1, ATTESTOR_1);
        let second = Attestor::new(STASH_1, ATTESTOR_2);
        for attestor in [&first, &second] {
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));
        }
        let bond = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        assert_ok!(Attestation::set_min_bond_requirement(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            bond * 10
        ));
        assert_ok!(Attestation::unregister_attestor(
            first.stash,
            SUPPORTED_CHAIN_KEY,
            first.attestor_id,
        ));

        // Only the first attestor's own bond is released; the second stays backed.
        let ledger = Ledger::<Test>::get(STASH_1).unwrap();
        assert_eq!(ledger.active, bond);
        assert_eq!(ledger.unlocking.iter().map(|c| c.value).sum::<u128>(), bond);
    })
}

#[test]
fn registering_multiple_attestor_increases_locked_balance() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_3, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let min_bond_requirement = MinBondRequirement::<Test>::get(SUPPORTED_CHAIN_KEY);

        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement);

        // We should not be able to register another attestor because we don't have enough funds
        let att = Attestor::new(STASH_3, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement * 2);

        let att = Attestor::new(STASH_3, ATTESTOR_3);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement * 3);
    })
}

#[test]
fn registering_dergegistering_multiple_attestor_increases_decreases_locked_balance() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_3, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let min_bond_requirement = MinBondRequirement::<Test>::get(SUPPORTED_CHAIN_KEY);

        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement);

        // We should not be able to register another attestor because we don't have enough funds
        let att = Attestor::new(STASH_3, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement * 2);

        // deregister the second attestor
        assert_ok!(Attestation::unregister_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        // Still locked
        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement * 2);

        // Proceed to block 50
        progress_to_block(50);

        // withdraw unbonded
        assert_ok!(Attestation::withdraw_unbonded(att.stash));

        // get locked balance
        let locked_balance = Attestation::get_locked_balance(&STASH_3);
        assert_eq!(locked_balance, min_bond_requirement);
    })
}

#[test]
fn attestor_should_be_able_to_toggle_status() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        // assert_eq!(Attestors::<Test>::count(), 1);
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        // Public key should be None
        assert_eq!(attestor.bls_public_key, None);
        // Default status should be Idle
        assert_eq!(attestor.status, AttestorStatus::Idle);

        // Start attesting
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));
        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        // Public key should be set
        assert_eq!(attestor.bls_public_key, Some(att.public_key));
        assert_eq!(attestor.status, AttestorStatus::Waiting);

        // Chill
        assert_ok!(Attestation::chill(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));
        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.status, AttestorStatus::Idle);
    })
}

#[test]
fn attestor_should_be_elected_after_5_blocks_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        assert_eq!(
            Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY),
            AttestorElectionPolicy::OpenToAny
        );

        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        // assert_eq!(Attestors::<Test>::count(), 1);
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        // Public key should be None
        assert_eq!(attestor.bls_public_key, None);
        // Default status should be Idle
        assert_eq!(attestor.status, AttestorStatus::Idle);

        // Start attesting
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));

        progress_to_block(5);

        assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));

        // Get events in reverse order
        let all_events = <frame_system::Pallet<Test>>::events();
        let attestors_elected_event = all_events
            .iter()
            .filter_map(|event| {
                if let RuntimeEvent::Attestation(event) = &event.event {
                    Some(event)
                } else {
                    None
                }
            })
            .next();
        assert_eq!(
            attestors_elected_event,
            Some(&Event::<Test>::AttestorsElected {
                epoch: 1,
                chain_key: 1,
                attestors: vec![ATTESTOR_1]
            })
        );
    })
}

#[test]
fn attestor_authorized_should_be_elected_after_5_blocks_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        assert_eq!(
            Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY),
            AttestorElectionPolicy::OpenToAny
        );

        // Set the election policy to AuthorizedOnly
        assert_ok!(Attestation::set_election_policy(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            AttestorElectionPolicy::AuthorizedOnly
        ));

        // Operator must authorize the controller before registration under AuthorizedOnly.
        assert_ok!(Attestation::authorize_attestor(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        // assert_eq!(Attestors::<Test>::count(), 1);
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        // Public key should be None
        assert_eq!(attestor.bls_public_key, None);
        // Default status should be Idle
        assert_eq!(attestor.status, AttestorStatus::Idle);

        // Start attesting
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));

        progress_to_block(5);

        assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));

        // Get events in reverse order
        let all_events = <frame_system::Pallet<Test>>::events();
        let attestors_elected_event = all_events
            .iter()
            .filter_map(|event| {
                if let RuntimeEvent::Attestation(event) = &event.event {
                    Some(event)
                } else {
                    None
                }
            })
            .next();
        assert_eq!(
            attestors_elected_event,
            Some(&Event::<Test>::AttestorsElected {
                epoch: 1,
                chain_key: 1,
                attestors: vec![ATTESTOR_1]
            })
        );
    })
}

#[test]
fn attestor_should_not_be_elected_after_5_blocks_if_not_signaling_start() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        // Public key should be None
        assert_eq!(attestor.bls_public_key, None);
        // Default status should be Idle
        assert_eq!(attestor.status, AttestorStatus::Idle);

        progress_to_block(5);

        assert!(!Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
    })
}

#[test]
fn attestor_should_not_be_elected_after_5_blocks_if_not_authorized() {
    ExtBuilder.build_and_execute(|| {
        // Register while OpenToAny, then switch to AuthorizedOnly without adding this key to
        // `AuthorizedAttestors` — election must skip them.
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        assert_ok!(Attestation::set_election_policy(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            AttestorElectionPolicy::AuthorizedOnly
        ));

        // assert_eq!(Attestors::<Test>::count(), 1);
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        // Public key should be None
        assert_eq!(attestor.bls_public_key, None);
        // Default status should be Idle
        assert_eq!(attestor.status, AttestorStatus::Idle);

        // Start attesting
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));

        progress_to_block(5);

        // The attestor should not be elected because they are not authorized
        assert!(!Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
    })
}

#[test]
fn register_attestor_should_fail_under_authorized_only_without_prior_authorize() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::set_election_policy(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            AttestorElectionPolicy::AuthorizedOnly
        ));

        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_noop!(
            Attestation::register_attestor(att.stash.clone(), SUPPORTED_CHAIN_KEY, att.attestor_id),
            Error::<Test>::NotPreAuthorizedToRegister
        );
    })
}

#[test]
fn attestor_authorized_should_not_be_elected_after_5_blocks_for_deny_policy() {
    ExtBuilder.build_and_execute(|| {
        assert_eq!(
            Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY),
            AttestorElectionPolicy::OpenToAny
        );

        // Set the election policy to AuthorizedOnly
        assert_ok!(Attestation::set_election_policy(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            AttestorElectionPolicy::DeniedToAll
        ));

        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        // assert_eq!(Attestors::<Test>::count(), 1);
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.stash, STASH_1);
        // Public key should be None
        assert_eq!(attestor.bls_public_key, None);
        // Default status should be Idle
        assert_eq!(attestor.status, AttestorStatus::Idle);

        // Start attesting
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));

        // Authorize the attestor
        assert_ok!(Attestation::authorize_attestor(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        progress_to_block(5);

        // The attestor should not be elected because the policy is DenyAll
        // even if it is authorized
        assert!(!Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
    })
}

#[test]
fn stash_ledger_schould_increase_when_registering_multiple_attestors() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let min_bond_requirement = MinBondRequirement::<Test>::get(SUPPORTED_CHAIN_KEY);

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        assert_eq!(ledger.total_staked, min_bond_requirement);

        let att = Attestor::new(STASH_1, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        assert_eq!(ledger.total_staked, min_bond_requirement * 2);

        let locks = Balances::locks(&STASH_1);
        assert_eq!(locks.len(), 1);
        assert_eq!(locks[0].amount, min_bond_requirement * 2);
    })
}

#[test]
fn register_attestor_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_noop!(
            Attestation::register_attestor(
                RuntimeOrigin::none(),
                SUPPORTED_CHAIN_KEY,
                att.attestor_id,
            ),
            BadOrigin
        );
    })
}

#[test]
fn register_attestor_should_error_when_chain_is_not_supported() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_noop!(
            Attestation::register_attestor(
                att.stash.clone(),
                0, // Not a supported chain
                att.attestor_id,
            ),
            Error::<Test>::ChainNotSupported
        );
    })
}

#[test]
fn register_attestor_should_error_when_address_is_already_registered() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        assert_noop!(
            Attestation::register_attestor(att.stash.clone(), SUPPORTED_CHAIN_KEY, att.attestor_id,),
            Error::<Test>::AlreadyAttestor
        );
    })
}

#[test]
fn register_attestor_should_error_when_list_is_full() {
    ExtBuilder.build_and_execute(|| {
        let root = RuntimeOrigin::root();
        let att_1 = Attestor::new(STASH_1, ATTESTOR_1);
        let att_2 = Attestor::new(STASH_2, ATTESTOR_2);
        assert_ok!(Attestation::set_max_attestors(root, SUPPORTED_CHAIN_KEY, 1));
        assert_ok!(Attestation::register_attestor(
            att_1.stash,
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));

        // note: test target is try_insert_attestor_and_emit_event()
        assert_noop!(
            Attestation::register_attestor(att_2.stash, SUPPORTED_CHAIN_KEY, att_2.attestor_id,),
            Error::<Test>::AttestorListFull
        );
    })
}

#[test]
fn attestors_count_tracks_register_and_unregister() {
    ExtBuilder.build_and_execute(|| {
        let att_1 = Attestor::new(STASH_1, ATTESTOR_1);
        let att_2 = Attestor::new(STASH_2, ATTESTOR_2);

        assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 0);

        assert_ok!(Attestation::register_attestor(
            att_1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));
        assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 1);

        assert_ok!(Attestation::register_attestor(
            att_2.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att_2.attestor_id,
        ));
        assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 2);

        // Re-registering an existing controller must not bump the counter.
        assert_noop!(
            Attestation::register_attestor(
                att_1.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                att_1.attestor_id,
            ),
            Error::<Test>::AlreadyAttestor
        );
        assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 2);

        assert_ok!(Attestation::unregister_attestor(
            att_1.stash,
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));
        assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 1);

        assert_ok!(Attestation::unregister_attestor(
            att_2.stash,
            SUPPORTED_CHAIN_KEY,
            att_2.attestor_id,
        ));
        assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 0);
    })
}

#[test]
fn attestor_list_has_space_uses_cached_count() {
    ExtBuilder.build_and_execute(|| {
        let root = RuntimeOrigin::root();
        let att_1 = Attestor::new(STASH_1, ATTESTOR_1);
        let att_2 = Attestor::new(STASH_2, ATTESTOR_2);

        assert_ok!(Attestation::set_max_attestors(root, SUPPORTED_CHAIN_KEY, 2));
        assert!(Attestation::attestor_list_has_space(SUPPORTED_CHAIN_KEY));

        assert_ok!(Attestation::register_attestor(
            att_1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));
        assert!(Attestation::attestor_list_has_space(SUPPORTED_CHAIN_KEY));

        assert_ok!(Attestation::register_attestor(
            att_2.stash,
            SUPPORTED_CHAIN_KEY,
            att_2.attestor_id,
        ));
        assert!(!Attestation::attestor_list_has_space(SUPPORTED_CHAIN_KEY));

        // Freeing a slot via unregister must be reflected immediately.
        assert_ok!(Attestation::unregister_attestor(
            att_1.stash,
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));
        assert!(Attestation::attestor_list_has_space(SUPPORTED_CHAIN_KEY));
    })
}

#[test]
fn attest_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::attest(
                RuntimeOrigin::none(),
                SUPPORTED_CHAIN_KEY,
                *b"000000000000000000000000000000000000000000000000",
                *b"000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
            ),
            BadOrigin
        );
    })
}

#[test]
fn attest_should_error_when_signer_not_registered_as_attestor() {
    ExtBuilder.build_and_execute(|| {
        let att1 = Attestor::new(STASH_1, ATTESTOR_1);

        assert_noop!(
            Attestation::attest(
                RuntimeOrigin::signed(att1.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att1.public_key,
                att1.signature
            ),
            Error::<Test>::AddressNotAttestor
        );
    })
}

#[test]
fn attest_should_error_when_public_key_is_invalid() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));

        assert_noop!(
            Attestation::attest(
                RuntimeOrigin::signed(att.attestor_id),
                SUPPORTED_CHAIN_KEY,
                *b"000000000000000000000000000000000000000000000000",
                att.signature
            ),
            Error::<Test>::InvalidBlsPublicKey
        );
    })
}

#[test]
fn attest_should_error_when_signature_is_invalid() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);


        assert_ok!(Attestation::register_attestor(att.stash, SUPPORTED_CHAIN_KEY, att.attestor_id,));

        assert_noop!(
            Attestation::attest(
                RuntimeOrigin::signed(att.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att.public_key,
                *b"000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
            ),
            Error::<Test>::InvalidBlsSignature
        );
    })
}

#[test]
fn attest_should_error_when_signature_doesnt_validate_against_public_key() {
    ExtBuilder.build_and_execute(|| {
        let att1 = Attestor::new(STASH_1, ATTESTOR_1);
        let att2 = Attestor::new(STASH_2, ATTESTOR_2);

        assert_ok!(Attestation::register_attestor(
            att1.stash,
            SUPPORTED_CHAIN_KEY,
            att1.attestor_id,
        ));

        assert_noop!(
            Attestation::attest(
                RuntimeOrigin::signed(att1.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att1.public_key,
                att2.signature
            ),
            Error::<Test>::InvalidProofOfPossession
        );
    })
}

#[test]
fn attest_should_update_storage_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        let att1 = Attestor::new(STASH_1, ATTESTOR_1);

        // setup
        assert_ok!(Attestation::register_attestor(
            att1.stash,
            SUPPORTED_CHAIN_KEY,
            att1.attestor_id,
        ));
        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.status, AttestorStatus::Idle);

        // act
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att1.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att1.public_key,
            att1.signature
        ),);

        // assert
        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
        assert_eq!(attestor.status, AttestorStatus::Waiting);
        assert_eq!(attestor.bls_public_key, Some(att1.public_key));

        System::assert_last_event(
            crate::Event::AttestorActivated(SUPPORTED_CHAIN_KEY, att1.attestor_id, att1.public_key)
                .into(),
        );
    })
}

// TODO: make this smarter and rely on the runtime value instead of the function
#[test]
fn max_attestor_default_should_be_100() {
    ExtBuilder
        .build_and_execute(|| assert_eq!(Attestation::max_attestors(SUPPORTED_CHAIN_KEY,), 100))
}

#[test]
fn max_invulnerable_default_should_be_100() {
    ExtBuilder
        .build_and_execute(|| assert_eq!(Attestation::max_invulnerables(SUPPORTED_CHAIN_KEY,), 100))
}

#[test]
fn set_max_invulnerables_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_max_invulnerables(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, 200),
            BadOrigin
        );
    })
}

#[test]
fn set_max_invulnerables_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let bad_origin = RuntimeOrigin::signed(ATTESTOR_1);
        assert_noop!(
            Attestation::set_max_invulnerables(bad_origin, SUPPORTED_CHAIN_KEY, 200),
            BadOrigin
        );
    })
}

#[test]
fn set_max_invulnerables_should_error_when_value_is_less_than_current_count() {
    ExtBuilder.build_and_execute(|| {
        // mock.rs sets one invulnerable; add a second so a non-zero max can sit below the count.
        assert_ok!(Attestation::register_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1,
        ));
        assert_noop!(
            Attestation::set_max_invulnerables(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, 1),
            Error::<Test>::MaxInvulnerablesCannotBeChanged
        );
    })
}

#[test]
fn set_max_invulnerables_rejects_zero() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_max_invulnerables(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, 0),
            Error::<Test>::InvalidMaxInvulnerables
        );
    })
}

#[test]
fn set_max_invulnerables_rejects_above_runtime_ceiling() {
    ExtBuilder.build_and_execute(|| {
        let ceiling = <Test as crate::Config>::MaxAttestationNodes::get();
        assert_noop!(
            Attestation::set_max_invulnerables(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ceiling + 1
            ),
            Error::<Test>::InvalidMaxInvulnerables
        );
    })
}

#[test]
fn set_max_invulnerables_accepts_runtime_ceiling() {
    ExtBuilder.build_and_execute(|| {
        let ceiling = <Test as crate::Config>::MaxAttestationNodes::get();
        assert_ok!(Attestation::set_max_invulnerables(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ceiling
        ));
        assert_eq!(Attestation::max_invulnerables(SUPPORTED_CHAIN_KEY), ceiling);
    })
}

#[test]
fn set_max_invulnerables_should_update_storage() {
    ExtBuilder.build_and_execute(|| {
        assert_eq!(Attestation::max_invulnerables(SUPPORTED_CHAIN_KEY,), 100);
        let count = Invulnerables::<Test>::iter_prefix_values(SUPPORTED_CHAIN_KEY)
            .collect::<Vec<_>>()
            .len();
        assert_eq!(count, 1); // from mock

        assert_ok!(Attestation::set_max_invulnerables(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            10
        ),);
        assert_eq!(Attestation::max_invulnerables(SUPPORTED_CHAIN_KEY,), 10);
        let count = Invulnerables::<Test>::iter_prefix_values(SUPPORTED_CHAIN_KEY)
            .collect::<Vec<_>>()
            .len();
        assert_eq!(count, 1); // from mock
    })
}

#[test]
fn set_max_invulnerables_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let alice_origin = RuntimeOrigin::signed(ALICE);
        assert_ok!(Attestation::set_max_invulnerables(
            alice_origin,
            SUPPORTED_CHAIN_KEY,
            10
        ),);
        assert_eq!(Attestation::max_invulnerables(SUPPORTED_CHAIN_KEY,), 10);
    })
}

#[test]
fn set_max_attestors_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_max_attestors(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, 1),
            BadOrigin
        );
    })
}

#[test]
fn set_max_attestors_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let bad_origin = RuntimeOrigin::signed(ATTESTOR_1);
        assert_noop!(
            Attestation::set_max_attestors(bad_origin, SUPPORTED_CHAIN_KEY, 1),
            BadOrigin
        );
    })
}

#[test]
fn set_max_attestors_rejects_below_registered_attestors() {
    ExtBuilder.build_and_execute(|| {
        let att_1 = Attestor::new(STASH_1, ATTESTOR_1);
        let att_2 = Attestor::new(STASH_2, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            att_1.stash,
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));
        assert_ok!(Attestation::register_attestor(
            att_2.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att_2.attestor_id,
        ));
        let before = Attestation::max_attestors(SUPPORTED_CHAIN_KEY);

        assert_noop!(
            Attestation::set_max_attestors(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, 1),
            Error::<Test>::InvalidMaxAttestors
        );
        assert_eq!(Attestation::max_attestors(SUPPORTED_CHAIN_KEY), before);

        // The registered count itself is allowed.
        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            2
        ));
        assert_eq!(Attestation::max_attestors(SUPPORTED_CHAIN_KEY), 2);

        // Room opens up once an attestor leaves.
        assert_ok!(Attestation::unregister_attestor(
            att_2.stash,
            SUPPORTED_CHAIN_KEY,
            att_2.attestor_id,
        ));
        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            1
        ));
        assert_eq!(Attestation::max_attestors(SUPPORTED_CHAIN_KEY), 1);
    })
}

#[test]
fn set_max_attestors_rejects_below_active_set() {
    ExtBuilder.build_and_execute(|| {
        // 100 active attestors need a quorum of 67; a limit of 50 would halt every commit.
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 100);
        assert_eq!(Attestation::quorum_threshold(SUPPORTED_CHAIN_KEY), 67);
        let before = Attestation::max_attestors(SUPPORTED_CHAIN_KEY);

        for below in [1, 50, 66, 67, 99] {
            assert_noop!(
                Attestation::set_max_attestors(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, below),
                Error::<Test>::InvalidMaxAttestors
            );
        }
        assert_eq!(Attestation::max_attestors(SUPPORTED_CHAIN_KEY), before);

        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            100
        ));
        assert!(
            Attestation::quorum_threshold(SUPPORTED_CHAIN_KEY)
                <= Attestation::max_attestors(SUPPORTED_CHAIN_KEY)
        );
    })
}

#[test]
fn set_max_attestors_should_work_when_list_is_empty() {
    ExtBuilder.build_and_execute(|| {
        let _ = Attestors::<Test>::clear(u32::MAX, None);
        let count = Attestors::<Test>::iter_prefix_values(SUPPORTED_CHAIN_KEY)
            .collect::<Vec<_>>()
            .len();
        assert_eq!(count, 0);

        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            5
        ));
        let max_attestors = Attestation::max_attestors(SUPPORTED_CHAIN_KEY);
        assert_eq!(max_attestors, 5);
    })
}

#[test]
fn set_max_attestors_should_work_when_expanding_existing_list() {
    ExtBuilder.build_and_execute(|| {
        let att_1 = Attestor::new(STASH_1, ATTESTOR_1);
        let att_2 = Attestor::new(STASH_2, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            att_1.stash,
            SUPPORTED_CHAIN_KEY,
            att_1.attestor_id,
        ));
        assert_ok!(Attestation::register_attestor(
            att_2.stash,
            SUPPORTED_CHAIN_KEY,
            att_2.attestor_id,
        ));

        let count = Attestors::<Test>::iter_prefix_values(SUPPORTED_CHAIN_KEY)
            .collect::<Vec<_>>()
            .len();
        assert_eq!(count, 2);
        // this is the default value
        let max_attestors = Attestation::max_attestors(SUPPORTED_CHAIN_KEY);
        assert_eq!(max_attestors, 100);

        assert_ok!(Attestation::set_max_attestors(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            10
        ),);
        let max_attestors = Attestation::max_attestors(SUPPORTED_CHAIN_KEY);
        assert_eq!(max_attestors, 10);
    })
}

#[test]
fn unregister_attestor_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::unregister_attestor(
                RuntimeOrigin::none(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            BadOrigin
        );
    })
}

#[test]
fn unregister_attestor_should_error_when_address_is_not_registered_as_attestor() {
    ExtBuilder.build_and_execute(|| {
        let attestor = RuntimeOrigin::signed(ATTESTOR_1);
        assert_noop!(
            Attestation::unregister_attestor(attestor, SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            Error::<Test>::AddressNotAttestor
        );
    })
}

#[test]
fn unregister_attestor_should_update_storage_and_emit_an_event() {
    ExtBuilder.build_and_execute(|| {
        // setup
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        assert!(Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));

        // test
        assert_ok!(Attestation::unregister_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        let attestor = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1);
        assert!(attestor.is_none());
        System::assert_last_event(
            crate::Event::AttestorUnregistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        );
    })
}

#[test]
fn unregister_invulnerable_should_update_storage_and_emit_event() {
    ExtBuilder.build_and_execute(|| {
        // setup
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        assert!(Attestation::invulnerables(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());

        // test
        assert_ok!(Attestation::unregister_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        System::assert_last_event(
            crate::Event::InvulnerableUnregistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        )
    })
}

#[test]
fn unregister_invulnerable_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        // setup
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        assert!(Attestation::invulnerables(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());

        // test
        assert_ok!(Attestation::unregister_invulnerable(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        System::assert_last_event(
            crate::Event::InvulnerableUnregistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        )
    })
}

#[test]
fn unregister_invulnerable_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::unregister_invulnerable(
                RuntimeOrigin::none(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            BadOrigin
        );
    })
}

#[test]
fn unregister_invulnerable_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::unregister_invulnerable(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            BadOrigin
        );
    })
}

#[test]
fn unregister_invulnerable_should_fail_when_address_is_not_registered_at_all() {
    ExtBuilder.build_and_execute(|| {
        assert!(!Attestors::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_noop!(
            Attestation::unregister_invulnerable(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            Error::<Test>::AddressIsNotInvulnerable
        );
    })
}

#[test]
fn unregister_invulnerable_should_fail_when_address_is_an_attestor_but_not_invulnerable() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            att.stash,
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_noop!(
            Attestation::unregister_invulnerable(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            Error::<Test>::AddressIsNotInvulnerable
        );
    })
}

#[test]
fn set_target_sample_size_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_target_sample_size(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, 512),
            BadOrigin
        );
    })
}

#[test]
fn set_target_sample_size_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let attestor = RuntimeOrigin::signed(ATTESTOR_1);

        assert_noop!(
            Attestation::set_target_sample_size(attestor, SUPPORTED_CHAIN_KEY, 512),
            BadOrigin
        );
    })
}

#[test]
fn set_target_sample_size_should_fail_with_set_size_less_than_1() {
    ExtBuilder.build_and_execute(|| {
        let new_committee_size = 0;
        assert_noop!(
            Attestation::set_target_sample_size(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_committee_size
            ),
            Error::<Test>::InvalidTargetSampleSize
        );
    })
}

#[test]
fn set_target_sample_size_should_update_storage_and_emit_an_event() {
    ExtBuilder.build_and_execute(|| {
        let committee_size = Attestation::target_sample_size(SUPPORTED_CHAIN_KEY);
        assert_eq!(committee_size, TargetSampleSizeDefault::<Test>::get());

        let new_committee_size = 512;
        assert_ok!(Attestation::set_target_sample_size(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            new_committee_size
        ));

        let committee_size = Attestation::pending_target_sample_size(SUPPORTED_CHAIN_KEY);
        assert_eq!(committee_size, Some(512));

        System::assert_last_event(
            crate::Event::PendingTargetSampleSizeSet(SUPPORTED_CHAIN_KEY, new_committee_size)
                .into(),
        );
    })
}

#[test]
fn set_target_sample_size_should_succed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let new_committee_size = 512;
        assert_ok!(Attestation::set_target_sample_size(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            new_committee_size
        ));

        let committee_size = Attestation::pending_target_sample_size(SUPPORTED_CHAIN_KEY);
        assert_eq!(committee_size, Some(512));
    })
}

#[test]
fn register_invulnerable_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_noop!(
            Attestation::register_invulnerable(
                RuntimeOrigin::none(),
                SUPPORTED_CHAIN_KEY,
                att.attestor_id,
            ),
            BadOrigin
        );
    })
}

#[test]
fn register_invulnerable_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        assert_noop!(
            Attestation::register_invulnerable(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                att.attestor_id,
            ),
            BadOrigin
        );
    })
}

#[test]
fn register_invulnerable_adds_attestor_and_invulnerable_and_emits_events() {
    ExtBuilder.build_and_execute(|| {
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_ok!(Attestation::register_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1,
        ));

        assert!(Attestation::invulnerables(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());

        // assert on event
        System::assert_last_event(
            crate::Event::InvulnerableRegistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
        );
    })
}

#[test]
fn register_invulnerable_should_succed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        assert!(!Invulnerables::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_ok!(Attestation::register_invulnerable(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1,
        ));

        assert!(Attestation::invulnerables(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());
    })
}

// Rare case that an invulnerable signals unregister and then sudo removes that one as invulnerable
#[test]
fn remove_invulnerable_works() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1,
        ));

        // Still invulnerable
        assert!(Attestation::invulnerables(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_some());

        // Remove as invulnerable
        assert_ok!(Attestation::unregister_invulnerable(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
    })
}

#[test]
fn set_chain_attestation_interval_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        let chain_attestation_interval = 101;

        assert_noop!(
            Attestation::set_chain_attestation_interval(
                RuntimeOrigin::none(),
                SUPPORTED_CHAIN_KEY,
                chain_attestation_interval
            ),
            BadOrigin
        );
    })
}

#[test]
fn set_chain_attestation_interval_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let chain_attestation_interval = 101;

        let acct: AccountId = 4;

        assert_noop!(
            Attestation::set_chain_attestation_interval(
                RuntimeOrigin::signed(acct),
                SUPPORTED_CHAIN_KEY,
                chain_attestation_interval
            ),
            BadOrigin
        );
    })
}

#[test]
fn set_chain_attestation_interval_should_error_with_interval_0() {
    ExtBuilder.build_and_execute(|| {
        let chain_attestation_interval = 0;
        assert_noop!(
            Attestation::set_chain_attestation_interval(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                chain_attestation_interval
            ),
            Error::<Test>::InvalidAttestationInterval
        );
    })
}

#[test]
fn set_chain_attestation_interval_rejects_above_runtime_ceiling() {
    ExtBuilder.build_and_execute(|| {
        let ceiling = <Test as crate::Config>::MaxChainAttestationInterval::get();
        MaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, ceiling as u32 + 1);
        assert_noop!(
            Attestation::set_chain_attestation_interval(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ceiling + 1
            ),
            Error::<Test>::InvalidAttestationInterval
        );

        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ceiling
        ));
    })
}

#[test]
fn set_chain_attestation_interval_rejects_above_max_catchup() {
    ExtBuilder.build_and_execute(|| {
        let max_catchup = Attestation::max_catchup(SUPPORTED_CHAIN_KEY) as u64;
        assert_noop!(
            Attestation::set_chain_attestation_interval(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                max_catchup + 1
            ),
            Error::<Test>::InvalidAttestationInterval
        );
        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            max_catchup
        ));

        // Checked against a pending `MaxCatchup`, which applies alongside the interval.
        assert_ok!(Attestation::set_max_catchup(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            max_catchup as u32 * 2
        ));
        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            max_catchup * 2
        ));
    })
}

#[test]
fn set_max_catchup_rejects_below_attestation_interval() {
    ExtBuilder.build_and_execute(|| {
        let interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_noop!(
            Attestation::set_max_catchup(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                interval as u32 - 1
            ),
            Error::<Test>::InvalidMaxCatchup
        );
        assert_ok!(Attestation::set_max_catchup(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            interval as u32
        ));

        // Checked against a pending interval, which applies alongside `MaxCatchup`.
        assert_ok!(Attestation::set_max_catchup(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            interval as u32 * 4
        ));
        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            interval * 2
        ));
        assert_noop!(
            Attestation::set_max_catchup(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                interval as u32 * 2 - 1
            ),
            Error::<Test>::InvalidMaxCatchup
        );
    })
}

#[test]
fn set_max_catchup_rejects_above_ceiling() {
    ExtBuilder.build_and_execute(|| {
        let ceiling = <<Test as Config>::MaxCatchupCeiling as Get<u32>>::get();
        for above in [ceiling + 1, u32::MAX] {
            assert_noop!(
                Attestation::set_max_catchup(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, above),
                Error::<Test>::InvalidMaxCatchup
            );
        }
        assert_eq!(PendingMaxCatchup::<Test>::get(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::set_max_catchup(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ceiling
        ));
        assert_eq!(
            PendingMaxCatchup::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(ceiling)
        );
    })
}

#[test]
fn set_chain_attestation_interval_should_error_for_unsupported_chain() {
    ExtBuilder.build_and_execute(|| {
        let chain_key = 2;
        let chain_attestation_interval = 101;
        assert_noop!(
            Attestation::set_chain_attestation_interval(
                RuntimeOrigin::root(),
                chain_key,
                chain_attestation_interval
            ),
            Error::<Test>::ChainNotSupported
        );
    })
}

#[test]
fn set_chain_attestation_interval_updates_internal_storage_and_emits_event() {
    ExtBuilder.build_and_execute(|| {
        let attestation_interval = Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(attestation_interval, None); // Interval set in mock genesis

        let chain_attestation_interval = 101;
        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            chain_attestation_interval
        ));

        let attestation_interval = Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(attestation_interval, Some(101));

        System::assert_last_event(
            crate::Event::PendingAttestationIntervalSet(
                SUPPORTED_CHAIN_KEY,
                chain_attestation_interval,
            )
            .into(),
        );
    })
}

#[test]
fn set_chain_attestation_interval_should_succed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let chain_attestation_interval = 101;
        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            chain_attestation_interval
        ));

        let attestation_interval = Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(attestation_interval, Some(101));
    })
}

#[test]
fn on_new_epoch_randomness_updates_attestation_interval_with_pending_value_and_emits_event() {
    ExtBuilder.build_and_execute(|| {
        // Set up pending interval change
        assert_eq!(<Test as pallet_babe::Config>::EpochDuration::get(), 3);

        // this sets the genesis slot to 6;
        go_to_block(1, 6);

        assert_eq!(*Babe::genesis_slot(), 6);
        assert_eq!(*Babe::current_slot(), 6);
        assert_eq!(Babe::epoch_index(), 0);

        let chain_attestation_interval = 101;
        assert_ok!(Attestation::set_chain_attestation_interval(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            chain_attestation_interval
        ));

        let pending_interval = Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(pending_interval, Some(101));

        // Update interval in on_initialize hook
        progress_to_block(4);

        let applied_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(applied_interval, 101);

        let pending_interval = Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(pending_interval, None);

        // Get events in reverse order
        let all_events = <frame_system::Pallet<Test>>::events();
        let interval_update_event = all_events
            .iter()
            .filter_map(|event| {
                if let RuntimeEvent::Attestation(event) = &event.event {
                    Some(event)
                } else {
                    None
                }
            })
            .next();
        assert_eq!(
            interval_update_event,
            Some(&Event::<Test>::AttestationIntervalChanged(1, 101))
        );
    });
}

// Test target sample size udpates properly on epoch change
#[test]
fn on_new_epoch_randomness_updates_target_sample_size_with_pending_value_and_emits_event() {
    ExtBuilder.build_and_execute(|| {
        // Set up pending target sample size change
        assert_eq!(<Test as pallet_babe::Config>::EpochDuration::get(), 3);

        // this sets the genesis slot to 6;
        go_to_block(1, 6);

        assert_eq!(*Babe::genesis_slot(), 6);
        assert_eq!(*Babe::current_slot(), 6);
        assert_eq!(Babe::epoch_index(), 0);

        let target_sample_size = 512;
        assert_ok!(Attestation::set_target_sample_size(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            target_sample_size
        ));

        let pending_target_sample_size =
            Attestation::pending_target_sample_size(SUPPORTED_CHAIN_KEY);
        assert_eq!(pending_target_sample_size, Some(512));

        // Update target sample size in on_initialize hook
        progress_to_block(4);

        let applied_target_sample_size = Attestation::target_sample_size(SUPPORTED_CHAIN_KEY);
        assert_eq!(applied_target_sample_size, 512);

        let pending_interval = Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(pending_interval, None);

        // Get events in reverse order
        let all_events = <frame_system::Pallet<Test>>::events();
        let interval_update_event = all_events
            .iter()
            .filter_map(|event| {
                if let RuntimeEvent::Attestation(event) = &event.event {
                    Some(event)
                } else {
                    None
                }
            })
            .next();
        assert_eq!(
            interval_update_event,
            Some(&Event::<Test>::TargetSampleSizeChanged(1, 512))
        );
    });
}
#[test]
fn set_attestations_per_checkpoint_should_update_storage() {
    ExtBuilder.build_and_execute(|| {
        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(att_per_check, 10); // Checkpoint frequencty set in mock genesis

        let new_att_per_check = 101;
        assert_ok!(Attestation::set_attestations_per_checkpoint(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            new_att_per_check
        ));

        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(att_per_check, 101);
    })
}

#[test]
fn set_attestations_per_checkpoint_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_attestations_per_checkpoint(RuntimeOrigin::none(), 2, 101),
            BadOrigin
        );
    })
}

#[test]
fn set_attestations_per_checkpoint_should_error_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_attestations_per_checkpoint(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                101
            ),
            BadOrigin
        );
    })
}

#[test]
fn set_attestations_per_checkpoint_should_error_with_invalid_interval_value() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::set_attestations_per_checkpoint(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                0
            ),
            Error::<Test>::InvalidAttestationsPerCheckpoint
        );
    })
}

#[test]
fn set_attestations_per_checkpoint_rejects_above_runtime_ceiling() {
    ExtBuilder.build_and_execute(|| {
        // Mock runtime ceiling is `MaxAttestationCheckpointInterval = 1_000`. Anything above it
        // must be rejected: `commit_attestation`'s dispatch weight scales linearly with this
        // interval, so accepting a higher value would let it exceed the `Normal` block budget.
        let ceiling = <Test as crate::Config>::MaxAttestationCheckpointInterval::get();
        assert_noop!(
            Attestation::set_attestations_per_checkpoint(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ceiling + 1
            ),
            Error::<Test>::InvalidAttestationsPerCheckpoint
        );

        assert_ok!(Attestation::set_attestations_per_checkpoint(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            ceiling
        ));
    })
}

#[test]
fn set_attestations_per_checkpoint_should_error_on_unsupported_chain() {
    ExtBuilder.build_and_execute(|| {
        let chain_key = 2;
        let att_per_check = 101;
        assert_noop!(
            Attestation::set_attestations_per_checkpoint(
                RuntimeOrigin::root(),
                chain_key,
                att_per_check
            ),
            Error::<Test>::ChainNotSupported
        );
    })
}

#[test]
fn set_attestation_per_checkpoint_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let new_att_per_check = 101;
        assert_ok!(Attestation::set_attestations_per_checkpoint(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            new_att_per_check
        ));

        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(att_per_check, 101);
    })
}

#[test]
fn commit_attestation_interval_10_works() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        log::info!("Attestation 1: {:?}", attestation_1.digest());

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        // The first attestation for a chain immediately creates a corresponding checkpoint
        // rather than adding to the checkpointing queue.
        let expected_checkpoint = AttestationCheckpoint {
            block_number: attestation_1.header_number(),
            digest: attestation_1.digest(),
        };
        assert_eq!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, expected_checkpoint.block_number),
            Some(expected_checkpoint.digest)
        );
        // assert last checkpoint
        assert_eq!(
            Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY),
            Some(expected_checkpoint)
        );

        // Create a second attestation since first became a checkpoint and was removed from attestations
        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(attestation_1.digest()),
            None,
        );

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation.clone()
        ));

        assert_eq!(
            Attestation::attestations(SUPPORTED_CHAIN_KEY, attestation.digest()),
            Some(attestation)
        );
    })
}

#[test]
fn commit_attestation_interval_1_works() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // Attestation interval 1: consecutive heights are all aligned.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        log::info!("Attestation 1: {:?}", attestation_1.digest());

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        // The first attestation for a chain immediately creates a corresponding checkpoint
        // rather than adding to the checkpointing queue.
        let expected_checkpoint = AttestationCheckpoint {
            block_number: attestation_1.header_number(),
            digest: attestation_1.digest(),
        };
        assert_eq!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, expected_checkpoint.block_number),
            Some(expected_checkpoint.digest)
        );
        // assert last checkpoint
        assert_eq!(
            Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY),
            Some(expected_checkpoint)
        );

        // Create a second attestation since first became a checkpoint and was removed from attestations
        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number: 1,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: Some(attestation_1.digest()),
        };
        let attestation = self::bls_sign_attestation(
            vec![attestor.clone()],
            attestation,
            ContinuityProof::default(),
        );

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin,
            attestation.clone()
        ));

        assert_eq!(
            Attestation::attestations(SUPPORTED_CHAIN_KEY, attestation.digest()),
            Some(attestation)
        );
    })
}

#[test]
fn commit_attestation_interval_1_fails_with_wrong_prev_digest() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // Attestation interval 1: consecutive heights are all aligned.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        log::info!("Attestation 1: {:?}", attestation_1.digest());

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        // The first attestation for a chain immediately creates a corresponding checkpoint
        // rather than adding to the checkpointing queue.
        let expected_checkpoint = AttestationCheckpoint {
            block_number: attestation_1.header_number(),
            digest: attestation_1.digest(),
        };
        assert_eq!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, expected_checkpoint.block_number),
            Some(expected_checkpoint.digest)
        );
        // assert last checkpoint
        assert_eq!(
            Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY),
            Some(expected_checkpoint)
        );

        // Create a second attestation since first became a checkpoint and was removed from attestations
        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number: 1,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: Some(H256::random()), // wrong prev digest
        };
        let attestation = self::bls_sign_attestation(
            vec![attestor.clone()],
            attestation,
            ContinuityProof::default(),
        );

        // Will error with EmptyContinuityProof because the prev digest does not match
        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation.clone()),
            Error::<Test>::EmptyContinuityProof
        );
    })
}

#[test]
fn commit_attestation_should_error_on_invalid_attestation_header() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // There is no finalized attestation yet and we are not attesting to genesis
        let attestation_1 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            // Because we use a random H256 here, the continuity proof will be invalid
            Some(H256::random()),
            None,
        );

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_1.clone()),
            Error::<Test>::NoFinalizedAttestation
        );
    })
}

#[test]
fn commit_attestation_should_error_on_invalid_continuity_proof_tail() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // commit a good one first
        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        let attestation_2 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            // Because we use a None here, the continuity proof tail will be invalid
            None,
            None,
        );

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_2.clone()),
            Error::<Test>::InvalidAttestationContinuityProofTail
        );
    })
}

/// Sets up an active attestor with a committed genesis attestation, so continuity checks for
/// follow-up attestations run against a known finalized digest. Returns the attestor and the
/// genesis digest.
fn setup_attestor_with_genesis() -> (Attestor, Digest) {
    let attestor = Attestor::new(STASH_1, ATTESTOR_1);

    assert_ok!(Attestation::register_attestor(
        attestor.stash.clone(),
        SUPPORTED_CHAIN_KEY,
        attestor.attestor_id,
    ));
    assert_ok!(Attestation::attest(
        RuntimeOrigin::signed(attestor.attestor_id),
        SUPPORTED_CHAIN_KEY,
        attestor.public_key,
        attestor.signature
    ));

    progress_to_block(5);

    let genesis =
        create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
    assert_ok!(Attestation::commit_attestation(
        attestor.attestor_origin.clone(),
        genesis.clone()
    ));

    let digest = genesis.digest();
    (attestor, digest)
}

#[test]
fn commit_attestation_should_error_on_oversized_continuity_proof() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis_digest) = setup_attestor_with_genesis();

        // Tighten the catch-up window below the proof size we're about to submit. With the
        // mock interval of 10, `max_roots = max(20, 10) = 20`.
        MaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 20);

        // A catch-up attestation at header 30 carries a 29-root proof (blocks 1..=29) — one
        // root more than the window allows.
        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            30,
            Some(genesis_digest),
            None,
        );
        assert_eq!(attestation.continuity_proof.len(), 29);

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation),
            Error::<Test>::OversizedContinuityProof
        );
    })
}

/// Builds a genesis attestation (no prev digest) that carries `roots` continuity roots.
fn genesis_attestation_with_proof(
    attestor: &Attestor,
    roots: u64,
) -> SignedAttestation<H256, mock::AccountId> {
    let attestation = AttestationPrimitive {
        chain_key: SUPPORTED_CHAIN_KEY,
        header_number: 0,
        header_hash: H256::random(),
        root: H256::from([0; 32]),
        prev_digest: None,
    };
    let proof = construct_fragment(None, RangeInclusive::new(1, roots));
    assert_eq!(proof.len() as u64, roots);
    bls_sign_attestation(vec![attestor.clone()], attestation, proof)
}

fn setup_registered_attestor() -> Attestor {
    let attestor = Attestor::new(STASH_1, ATTESTOR_1);
    assert_ok!(Attestation::register_attestor(
        attestor.stash.clone(),
        SUPPORTED_CHAIN_KEY,
        attestor.attestor_id,
    ));
    assert_ok!(Attestation::attest(
        RuntimeOrigin::signed(attestor.attestor_id),
        SUPPORTED_CHAIN_KEY,
        attestor.public_key,
        attestor.signature
    ));
    progress_to_block(5);
    attestor
}

#[test]
fn commit_attestation_should_error_on_non_empty_genesis_continuity_proof() {
    ExtBuilder.build_and_execute(|| {
        let attestor = setup_registered_attestor();

        // Below the bound (1 root), at the bound (`max(MaxCatchup, interval)` roots) and above
        // it: dispatch rejects all of them, so no outer call shape (e.g. a `Utility` wrapper,
        // which skips `PrevalidateAttestationCommit`) can store a genesis proof.
        let max_roots = (MaxCatchup::<Test>::get(SUPPORTED_CHAIN_KEY) as u64)
            .max(Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY));
        for roots in [1, max_roots, max_roots + 1] {
            assert_err!(
                Attestation::commit_attestation(
                    attestor.attestor_origin.clone(),
                    genesis_attestation_with_proof(&attestor, roots),
                ),
                Error::<Test>::OversizedContinuityProof
            );
        }
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);
    })
}

#[test]
fn commit_attestation_should_accept_genesis_with_empty_continuity_proof() {
    ExtBuilder.build_and_execute(|| {
        let attestor = setup_registered_attestor();
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            genesis_attestation_with_proof(&attestor, 0),
        ));
    })
}

#[test]
fn commit_attestation_should_accept_continuity_proof_at_max_catchup_boundary() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis_digest) = setup_attestor_with_genesis();

        // Exactly at the bound: a 29-root proof against `max_roots = max(29, 10) = 29` must
        // pass the size gate and finalize.
        MaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 29);

        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            30,
            Some(genesis_digest),
            None,
        );
        assert_eq!(attestation.continuity_proof.len(), 29);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin,
            attestation
        ));
    })
}

#[test]
fn commit_attestation_should_accept_steady_state_proof_when_max_catchup_below_interval() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis_digest) = setup_attestor_with_genesis();

        // `MaxCatchup` configured below the attestation interval (10): the `max(interval)`
        // floor must keep steady-state proofs (`interval - 1` = 9 roots) admissible.
        MaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);

        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(genesis_digest),
            None,
        );
        assert_eq!(attestation.continuity_proof.len(), 9);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin,
            attestation
        ));
    })
}

#[test]
fn commit_attestation_should_error_on_invalid_prev_digest() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // commit a good one first
        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number: 10,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: None,
        };

        let mut signatures = Vec::new();
        for attestor in vec![attestor.clone()].iter() {
            let signature = attestor.sign(&attestation.serialize());
            let bls_sig = bls_signatures::Signature::from_bytes(&signature[..])
                .expect("Failed to create signature");

            signatures.push(bls_sig);
        }
        // sign
        let aggregated_signature = aggregate(&signatures).expect("Failed to aggregate signatures");

        let continuity_proof =
            construct_fragment(attestation_1.prev_digest(), RangeInclusive::new(1, 9));

        let attestation_2 = SignedAttestation {
            attestation,
            signature: aggregated_signature.as_bytes()[..]
                .try_into()
                .expect("Failed to convert to array"),
            attestors: vec![attestor.clone()]
                .iter()
                .map(|a| a.attestor_id)
                .collect::<Vec<_>>(),
            continuity_proof,
        };

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_2.clone()),
            Error::<Test>::InvalidAttestationPrevDigest
        );
    })
}

#[test]
fn commit_attestation_should_error_on_invalid_continuity_head() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // commit a good one first
        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number: 10,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: Some(attestation_1.digest()),
        };

        let mut signatures = Vec::new();
        for attestor in vec![attestor.clone()].iter() {
            let signature = attestor.sign(&attestation.serialize());
            let bls_sig = bls_signatures::Signature::from_bytes(&signature[..])
                .expect("Failed to create signature");

            signatures.push(bls_sig);
        }
        // sign
        let aggregated_signature = aggregate(&signatures).expect("Failed to aggregate signatures");

        let continuity_proof = construct_fragment(Some(H256::random()), RangeInclusive::new(1, 9));

        let attestation_2 = SignedAttestation {
            attestation,
            signature: aggregated_signature.as_bytes()[..]
                .try_into()
                .expect("Failed to convert to array"),
            attestors: vec![attestor.clone()]
                .iter()
                .map(|a| a.attestor_id)
                .collect::<Vec<_>>(),
            continuity_proof,
        };

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_2.clone()),
            Error::<Test>::InvalidAttestationContinuityProofTail
        );
    })
}

#[test]
fn commit_attestation_should_error_on_invalid_continuity_block() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // commit a good one first
        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        // Create a correct continuity proof fragment
        let correct_fragment =
            construct_fragment(Some(attestation_1.digest()), RangeInclusive::new(1, 9));
        let start_block = 1u64;
        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number: 10,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: Some(correct_fragment.compute_continuity_digest(start_block)),
        };

        let mut signatures = Vec::new();
        for attestor in vec![attestor.clone()].iter() {
            let signature = attestor.sign(&attestation.serialize());
            let bls_sig = bls_signatures::Signature::from_bytes(&signature[..])
                .expect("Failed to create signature");

            signatures.push(bls_sig);
        }
        let aggregated_signature = aggregate(&signatures).expect("Failed to aggregate signatures");

        // Create a proof with correct tail but wrong roots in the middle
        // This will cause the final reconstructed digest to not match the attestation's prev_digest
        let mut invalid_blocks = correct_fragment.to_blocks(start_block);
        if let Some(block) = invalid_blocks.get_mut(4) {
            *block = Block::new_from_prev_digest(
                block.block_number,
                H256::from([1; 32]), // Wrong root instead of zero
                block.prev_digest,
            );
        }
        let continuity_proof = ContinuityProof::from_blocks(invalid_blocks);

        let attestation_2 = SignedAttestation {
            attestation,
            signature: aggregated_signature.as_bytes()[..]
                .try_into()
                .expect("Failed to convert to array"),
            attestors: vec![attestor.clone()]
                .iter()
                .map(|a| a.attestor_id)
                .collect::<Vec<_>>(),
            continuity_proof,
        };

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_2.clone()),
            Error::<Test>::InvalidAttestationContinuityProofHead
        );
    })
}

// Regression: a continuity proof whose tail resolves to block 0 used to compute
// `tail_block_number - 1`, underflowing (panic under overflow-checks). It must now be
// rejected cleanly as an invalid tail.
#[test]
fn commit_attestation_should_reject_continuity_proof_tail_at_block_zero() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // Commit the genesis attestation (header 0) so its digest is a known finalized tail.
        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        // Craft a proof with roots.len() == header_number, so
        // start_block_number = header_number - roots.len() = 0. The tail links to the genesis
        // attestation, so validation reaches the `tail_block_number - 1` site with tail == 0.
        let header_number = 10u64;
        let continuity_proof = construct_fragment(
            Some(attestation_1.digest()),
            RangeInclusive::new(1, header_number),
        );
        assert_eq!(continuity_proof.len() as u64, header_number);
        assert_eq!(
            continuity_proof.start_block_number(header_number),
            0,
            "tail block number must be 0 to exercise the underflow guard"
        );

        let start_block = continuity_proof.start_block_number(header_number);
        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: Some(continuity_proof.compute_continuity_digest(start_block)),
        };

        let attestation_2 =
            bls_sign_attestation(vec![attestor.clone()], attestation, continuity_proof);

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_2),
            Error::<Test>::InvalidAttestationContinuityProofTail
        );
    })
}

#[test]
fn commit_attestation_should_error_on_invalid_continuity_genesis_block() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );
        assert_eq!(Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY), None);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // // commit a good one first
        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);

        // Create a correct continuity proof fragment
        let correct_fragment = construct_fragment(Some(H256::random()), RangeInclusive::new(0, 9));
        let start_block = 0u64;
        let attestation = AttestationPrimitive {
            chain_key: SUPPORTED_CHAIN_KEY,
            header_number: 10,
            header_hash: H256::random(),
            root: H256::from([0; 32]),
            prev_digest: Some(correct_fragment.compute_continuity_digest(start_block)),
        };

        let mut signatures = Vec::new();
        for attestor in vec![attestor.clone()].iter() {
            let signature = attestor.sign(&attestation.serialize());
            let bls_sig = bls_signatures::Signature::from_bytes(&signature[..])
                .expect("Failed to create signature");

            signatures.push(bls_sig);
        }
        let aggregated_signature = aggregate(&signatures).expect("Failed to aggregate signatures");

        let continuity_proof = correct_fragment;

        let attestation_2 = SignedAttestation {
            attestation,
            signature: aggregated_signature.as_bytes()[..]
                .try_into()
                .expect("Failed to convert to array"),
            attestors: vec![attestor.clone()]
                .iter()
                .map(|a| a.attestor_id)
                .collect::<Vec<_>>(),
            continuity_proof,
        };

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1
        ));

        assert_err!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation_2),
            Error::<Test>::InvalidAttestationContinuityProofTail
        );
    })
}

#[test]
fn commit_attestation_should_error_when_unsigned() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation = create_signed_attestation(vec![attestor], 1, 1, None, None);

        assert_noop!(
            Attestation::commit_attestation(RuntimeOrigin::none(), attestation),
            BadOrigin
        );
    })
}

#[test]
fn commit_attestation_should_error_when_signed_by_root() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation = create_signed_attestation(vec![attestor], 1, 1, None, None);

        assert_noop!(
            Attestation::commit_attestation(RuntimeOrigin::root(), attestation),
            BadOrigin
        );
    })
}

#[test]
fn commit_attestation_should_error_when_signed_by_non_active_attestor() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        let attestation = create_signed_attestation(vec![attestor], 1, 1, None, None);

        progress_to_block(5);

        let attestor_2 = Attestor::new(STASH_2, ATTESTOR_2);

        // We expect the first attestor to be active
        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        // But the second attestor is not registered/active
        assert!(!ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_2));

        assert_noop!(
            Attestation::commit_attestation(attestor_2.attestor_origin, attestation),
            Error::<Test>::AttestorNotActive
        );
    })
}

/// [`PaysFee`] for `commit_attestation` must not treat an empty `attestors` payload as fee-free
/// (vacuous `Iterator::all`), otherwise non-attestors could queue zero-fee spam extrinsics.
#[test]
fn commit_attestation_dispatch_info_charges_fee_when_attestors_payload_empty() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let mut attestation =
            create_signed_attestation(vec![attestor], SUPPORTED_CHAIN_KEY, 0, None, None);
        attestation.attestors.clear();

        let info = Call::<Test>::commit_attestation { attestation }.get_dispatch_info();
        assert_eq!(info.pays_fee, Pays::Yes);
    })
}

/// Pre-dispatch fee classification must not depend on `attestation.attestors` matching
/// [`ActiveAttestors`] (call args are attacker-controlled; only the signer is authoritative).
#[test]
fn commit_attestation_dispatch_info_charges_fee_even_when_payload_attestors_are_all_active() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        let attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert!(
            !attestation.attestors.is_empty()
                && attestation
                    .attestors
                    .iter()
                    .all(|a| ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(a)),
            "test expects payload attestors to be a subset of active attestors"
        );

        let info = Call::<Test>::commit_attestation { attestation }.get_dispatch_info();
        assert_eq!(info.pays_fee, Pays::Yes);
    })
}

#[test]
fn commit_attestation_success_post_dispatch_info_waives_fee() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);

        let post_info = Attestation::commit_attestation(attestor.attestor_origin, attestation)
            .expect("active attestor should commit successfully");

        assert_eq!(post_info.pays_fee, Pays::No);
        assert_eq!(post_info.actual_weight, None);
    })
}

#[test]
fn commit_attestation_inactive_signer_error_keeps_default_post_dispatch_pays_fee() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        let attestation = create_signed_attestation(vec![attestor], 1, 1, None, None);

        progress_to_block(5);

        let attestor_2 = Attestor::new(STASH_2, ATTESTOR_2);

        let err = Attestation::commit_attestation(attestor_2.attestor_origin, attestation)
            .expect_err("inactive signer must not commit");

        assert_eq!(err.post_info.pays_fee, Pays::Yes);
    })
}

#[test]
fn validate_attestation_should_error_when_chain_is_not_supported() {
    ExtBuilder.build_and_execute(|| {
        let chain_key = 2;

        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation = create_signed_attestation(vec![attestor], chain_key, 1, None, None);

        let result = Attestation::validate_attestation(attestation.chain_key(), &attestation);
        assert_err!(result, Error::<Test>::ChainNotSupported);
    })
}

#[test]
fn commit_attestation_should_error_when_submitting_duplicate_attestation() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation_1 = create_signed_attestation(vec![attestor.clone()], 1, 0, None, None);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        // Should error when trying to submit the same attestation again
        let result = Attestation::validate_attestation(attestation_1.chain_key(), &attestation_1);
        assert_err!(result, Error::<Test>::AttestationExists);

        let attestation_2 = create_signed_attestation(
            vec![attestor.clone()],
            1,
            10,
            Some(attestation_1.digest()),
            None,
        );

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin,
            attestation_2.clone()
        ));

        // Should error when trying to submit the same attestation again
        let result = Attestation::validate_attestation(attestation_2.chain_key(), &attestation_2);
        assert_err!(result, Error::<Test>::AttestationExists);
    })
}

#[test]
fn validate_attestation_should_error_when_it_cannot_validate_the_attestation() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation = create_signed_attestation(vec![attestor], 1, 10, None, None);

        // note: not calling register_attestor() will cause the validation to fail
        let result = Attestation::validate_attestation(attestation.chain_key(), &attestation);
        assert_err!(result, Error::<Test>::MajorityNotReached);
    })
}

#[test]
fn validate_attestation_should_error_when_signed_by_more_attestors() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // The active set must be larger than the signer set for the threshold to be unmet: the
        // quorum is `2/3+1` of `|ActiveAttestors|`, so with a lone active attestor it would be 1
        // and the duplicate listing would never be tested. Two active
        // attestors put the quorum at 2, which the deduplicated single signer cannot reach.
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 2);

        // 1 registered & active, 2 signed
        let attestation =
            create_signed_attestation(vec![attestor.clone(), attestor], 1, 0, None, None);

        let result = Attestation::validate_attestation(attestation.chain_key(), &attestation);
        assert_err!(result, Error::<Test>::MajorityNotReached);
    })
}

#[test]
fn validate_attestation_should_error_when_majority_not_reached() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // Three active attestors put the quorum at 3; only one of them signs below.
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 3);

        let attestation = create_signed_attestation(vec![attestor], 1, 10, None, None);

        let result = Attestation::validate_attestation(attestation.chain_key(), &attestation);
        assert_err!(result, Error::<Test>::MajorityNotReached);
    })
}

/// A `TargetSampleSize` above the active-attestor count must not block attestation.
///
/// This is the liveness bug that deriving the quorum from `|ActiveAttestors|` fixes. When the
/// threshold was derived from the target alone, any chain whose target exceeded its active count
/// had an unreachable quorum: every `commit_attestation` failed `MajorityNotReached` and
/// attestation for that chain stopped permanently, with no way back short of governance lowering
/// the target. The local testnet spec ships `target_sample_size: 9`, which needed 7 active
/// attestors, so this was reachable in a shipped configuration.
///
/// Same setup as [`validate_attestation_should_error_when_majority_not_reached`] above, minus the
/// padding and with a target of 44: one active attestor, and its own attestation is a valid
/// quorum despite the target sitting far above the active set.
#[test]
fn target_sample_size_above_active_set_does_not_block_attestation() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::set_target_sample_size(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            44
        ));

        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        assert_eq!(
            ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).len(),
            1,
            "precondition: the target (44) must exceed the active set"
        );
        assert_eq!(Attestation::quorum_threshold(SUPPORTED_CHAIN_KEY), 1);

        // Genesis height (0) so the continuity check accepts an empty proof — this test isolates
        // the threshold path.
        let attestation =
            create_signed_attestation(vec![attestor], SUPPORTED_CHAIN_KEY, 0, None, None);

        assert_ok!(Attestation::validate_attestation(
            attestation.chain_key(),
            &attestation
        ));
    })
}

/// A `TargetSampleSize` **below** the active-attestor count must not lower the quorum.
///
/// The mirror of [`target_sample_size_above_active_set_does_not_block_attestation`], and the
/// regression for the committee/threshold mismatch: when the quorum was `2/3+1` of
/// `min(|ActiveAttestors|, TargetSampleSize)`, a target below the active count pulled the
/// threshold down with it, so a minority of the set signers are drawn from was a valid quorum.
/// Two disjoint such groups could then attest conflicting roots at one height.
///
/// The target is set to 2 against 4 active attestors, which separates the two formulas: the old
/// one put the threshold at `2/3*2+1 = 2`, the current one puts it at `2/3*4+1 = 3`. The two
/// signers below therefore passed before the fix and must fail now — the mock's default target
/// of 1 would not have told these apart.
#[test]
fn target_sample_size_below_active_set_does_not_lower_the_quorum() {
    ExtBuilder.build_and_execute(|| {
        let attestor_a = Attestor::new(STASH_1, ATTESTOR_1);
        let attestor_b = Attestor::new(STASH_2, ATTESTOR_2);

        // Before the progression: `set_target_sample_size` only stages `PendingTargetSampleSize`,
        // and the epoch hook is what writes it through to `TargetSampleSize`.
        assert_ok!(Attestation::set_target_sample_size(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            2
        ));

        for attestor in [&attestor_a, &attestor_b] {
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature
            ));
        }

        progress_to_block(5);

        // Four active attestors against a target of 2.
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 4);

        assert_eq!(
            Attestation::target_sample_size(SUPPORTED_CHAIN_KEY),
            2,
            "precondition: the staged target must have been applied by the epoch hook"
        );
        assert_eq!(
            ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).len(),
            4,
            "precondition: the target (2) must sit below the active set"
        );
        assert_eq!(
            Attestation::quorum_threshold(SUPPORTED_CHAIN_KEY),
            3,
            "the threshold must track the active set, not the lower target"
        );

        // Genesis height (0) so the continuity check accepts an empty proof — this isolates the
        // threshold path. These two signers cleared the old target-derived threshold of 2.
        let attestation = create_signed_attestation(
            vec![attestor_a, attestor_b],
            SUPPORTED_CHAIN_KEY,
            0,
            None,
            None,
        );
        assert_err!(
            Attestation::validate_attestation(attestation.chain_key(), &attestation),
            Error::<Test>::MajorityNotReached
        );
    })
}

#[test]
fn submitting_attestation_chain_works() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            0
        );

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        let digest = attestation_1.digest();

        let attestation_2 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(digest),
            None,
        );

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_2.clone()
        ));

        // Only second attestation should have been added to a queue
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            1
        );
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).back(),
            Some(&attestation_2.digest())
        );
        // Attestation_1 became a checkpoint but it is kept in until it reaches the front of AttestationRetentionQueue
        assert_eq!(
            Attestation::attestations(SUPPORTED_CHAIN_KEY, attestation_1.digest()),
            Some(attestation_1)
        );
        assert_eq!(
            Attestation::attestations(SUPPORTED_CHAIN_KEY, attestation_2.digest()),
            Some(attestation_2)
        );
    })
}

#[test]
fn test_attestation_submission_fails_if_threshold_not_met() {
    ExtBuilder.build_and_execute(|| {
        // Set target sample size to 3
        assert_ok!(Attestation::set_target_sample_size(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            3
        ));

        let attestor_1 = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor_1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_1.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor_1.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor_1.public_key,
            attestor_1.signature
        ));

        progress_to_block(5);

        // Three active attestors against a target of 3: the cap does not bind, so the quorum is
        // 3. Only `attestor_1` signs, so the threshold is genuinely unmet. (Raising the target
        // alone would not do it — the target is a cap, and a lone active attestor is its own
        // quorum.)
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 3);

        // Should fail: one signer against a quorum of 3.
        let attestation =
            create_signed_attestation(vec![attestor_1.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        let result = Attestation::validate_attestation(SUPPORTED_CHAIN_KEY, &attestation);
        assert_err!(result, Error::<Test>::MajorityNotReached);
    })
}

#[test]
fn test_signing() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);

        let message = att.public_key;
        let signature = att.sign(message[..].try_into().unwrap());
        assert!(att.private_key().public_key().verify(
            bls_signatures::Signature::from_bytes(&signature[..]).unwrap(),
            message
        ));
    })
}

#[test]
fn creating_checkpoint_works() {
    ExtBuilder.build_and_execute(|| {
        // Setup almost two full checkpoints of attestations, so that
        // the next attestation submitted triggers checkpoint creation.
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let att_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        progress_to_block(5);
        let mut last_digest: Option<H256> = None;
        let mut checkpoint_attestation: Option<SignedAttestation<H256, u64>> = None;
        // Since chekpoint creation triggers at (att_interval * att_per_check * 2) + 1,
        // wee need create the initial genesis attestation plus (att_per_check * 2 + 1)
        for i in 0..(att_per_check * 2 + 2) as usize {
            let attestation_header_number = att_interval * i as u64;
            let fragment_start = attestation_header_number.saturating_sub(att_interval) + 1;
            let fragment = construct_fragment(
                last_digest,
                RangeInclusive::new(fragment_start, attestation_header_number.saturating_sub(1)),
            );

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                att_interval * i as u64,
                last_digest,
                Some(fragment),
            );
            System::set_block_number(System::block_number() + 1);
            last_digest = Some(attestation.digest());
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone()
            ));

            match i {
                i if i == att_per_check as usize => {
                    // End of first checkpoint interval
                    checkpoint_attestation = Some(attestation);
                }
                _ => (),
            }
        }

        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            att_per_check as usize + 1
        );

        let unwrapped_att =
            checkpoint_attestation.expect("Should have been filled to Some in loop.");
        let resulting_checkpoint = AttestationCheckpoint {
            block_number: unwrapped_att.header_number(),
            digest: unwrapped_att.digest(),
        };
        System::assert_last_event(
            crate::Event::CheckpointReached(SUPPORTED_CHAIN_KEY, resulting_checkpoint.clone())
                .into(),
        );
        assert_eq!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, resulting_checkpoint.block_number),
            Some(resulting_checkpoint.digest)
        );
        assert_eq!(
            Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY),
            Some(resulting_checkpoint)
        );
    })
}

#[test]
fn creating_checkpoint_works_at_expected_intervals() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let att_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(att_interval, 10);
        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        assert_eq!(att_per_check, 10);
        // The unaligned heights below (13, 23, ...) need an attestation interval of 1; keep the
        // checkpoint width at the default 10 * 10 = 100 that the assertions rely on.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 100);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        let mut last_digest: Option<H256>;
        let mut checkpoint: Option<AttestationCheckpoint> = None;

        progress_to_block(5);

        // Initial genesis attestation
        let attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation.clone(),
        ));
        last_digest = Some(attestation.digest());

        // Now we create a second attestation with a different number than the expected interval
        let fragment = construct_fragment(last_digest, RangeInclusive::new(1, 12));
        let attestation_for_block_13 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            13,
            last_digest,
            Some(fragment),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_for_block_13.clone()
        ));
        last_digest = Some(attestation_for_block_13.digest());

        // Since right now we have attestations up to block 13, we need to create 19 attestations to trigger
        // checkpoint creation:
        // (1 + 13 + (10 * 18)) = 194 < ((100 * 2) + 1) - At the 18th attestation, no checkpoint yet
        // (1 + 13 + (10 * 19)) = 204 > ((100 * 2) + 1) - At the 19th attestation, checkpoint creation should trigger
        for i in 0..19 {
            let attestation_header_number =
                (att_interval * (i + 1) as u64) + attestation_for_block_13.header_number();
            let fragment_start = attestation_header_number.saturating_sub(att_interval) + 1;
            let fragment = construct_fragment(
                last_digest,
                RangeInclusive::new(fragment_start, attestation_header_number.saturating_sub(1)),
            );

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                attestation_header_number,
                last_digest,
                Some(fragment),
            );
            System::set_block_number(System::block_number() + 1);
            last_digest = Some(attestation.digest());
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone(),
            ));

            if i == 8 {
                // In the 8th attestation the header will be at 93, so no checkpoint yet
                // But in the 9th the header will be at 103, so the checkpoint's header is going to be
                // contained in this attestation's continuity proof

                // The checkpoint should be exactly at block 100 (digest computed from roots)
                let start = attestation
                    .continuity_proof
                    .start_block_number(attestation.header_number());
                let blocks = attestation.continuity_proof.to_blocks(start);
                let mut prev_digest = attestation.continuity_proof.lower_endpoint_digest;
                let mut checkpoint_digest = None;
                for b in blocks.iter() {
                    let digest = attestor_primitives::block::Block::hash_payload(
                        &b.block_number,
                        &b.root,
                        &prev_digest,
                    );
                    if b.block_number == 100 {
                        checkpoint_digest = Some(digest);
                        break;
                    }
                    prev_digest = digest;
                }
                assert!(checkpoint_digest.is_some());

                checkpoint = Some(AttestationCheckpoint {
                    block_number: 100,
                    digest: checkpoint_digest.unwrap(),
                });
            }
        }

        // We should have left 11 attestations in the checkpointing queue.
        // attestations 0 and 1 should have been completely consumed and after that
        // we should have consumed attestations 2 to 8 fully and attestation 9 partially,
        // leaving attestations 10 to 19 in the queue.
        assert_eq!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
            11
        );

        // Verify that the front attestation in the queue is the one at header 103
        let queue = Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY);
        let front_attestation = queue
            .front()
            .and_then(|digest| Attestation::attestations(SUPPORTED_CHAIN_KEY, *digest))
            .expect("Front attestation should exist in storage.");
        assert_eq!(front_attestation.header_number(), 103);

        let resulting_checkpoint = checkpoint.expect("Checkpoint should have been set in loop.");
        System::assert_last_event(
            crate::Event::CheckpointReached(SUPPORTED_CHAIN_KEY, resulting_checkpoint.clone())
                .into(),
        );
        assert_eq!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, resulting_checkpoint.block_number),
            Some(resulting_checkpoint.digest)
        );
        assert_eq!(
            Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY),
            Some(resulting_checkpoint.clone())
        );
        // Assert that the checkpoint is at block 100
        assert_eq!(resulting_checkpoint.block_number, 100);
    })
}

#[test]
fn create_checkpoints_from_continuity_proof_with_500_blocks() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let att_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        let checkpoint_width = att_interval * att_per_check as u64;
        assert_eq!(att_interval, 10);
        assert_eq!(att_per_check, 10);
        assert_eq!(checkpoint_width, 100);
        // Header 501 is off the default interval of 10; use interval 1 with the same width of 100.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 100);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));
        progress_to_block(5);

        // Genesis attestation (block 0)
        let genesis_attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            genesis_attestation.clone(),
        ));

        let fragment = construct_fragment(
            Some(genesis_attestation.digest()),
            RangeInclusive::new(1, 500),
        );
        let attestation_500 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            501,
            Some(genesis_attestation.digest()),
            Some(fragment),
        );
        assert_eq!(attestation_500.continuity_proof.len(), 500);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_500.clone(),
        ));

        let expected_checkpoint_blocks = [100u64, 200, 300, 400, 500];
        for &block_num in &expected_checkpoint_blocks {
            let digest = Attestation::checkpoints(SUPPORTED_CHAIN_KEY, block_num);
            assert!(
                digest.is_some(),
                "Checkpoint at block {block_num} should exist"
            );
        }

        // The head (501) is off the width grid, so it is checkpointed as well.
        let last_checkpoint = Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY)
            .expect("Last checkpoint should exist");
        assert_eq!(last_checkpoint.block_number, 501);

        // Verify checkpoint digests match the continuity proof (digests are computed from roots)
        let start = attestation_500
            .continuity_proof
            .start_block_number(attestation_500.header_number());
        for &block_num in &expected_checkpoint_blocks {
            let stored_digest = Attestation::checkpoints(SUPPORTED_CHAIN_KEY, block_num).unwrap();
            let digest = attestation_500
                .continuity_proof
                .digest_for_block(start, block_num)
                .expect("block in proof");
            assert_eq!(stored_digest, digest);
        }
    })
}

#[test]
fn create_checkpoints_from_continuity_proof_clears_checkpointing_queues() {
    // When the catch-up path creates checkpoints, any stale entries in CheckpointingQueues
    // should be cleared since LastCheckpoint has been advanced past them.
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let checkpoint_width = 100u64; // att_interval=10 * att_per_check=10

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));
        progress_to_block(5);

        // Genesis attestation
        let genesis_attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            genesis_attestation.clone(),
        ));

        // Commit a small attestation that goes through the legacy path and populates CheckpointingQueues
        let fragment_small = construct_fragment(
            Some(genesis_attestation.digest()),
            RangeInclusive::new(1, 9),
        );
        let small_attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(genesis_attestation.digest()),
            Some(fragment_small),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            small_attestation.clone(),
        ));

        // Verify CheckpointingQueues has entries
        let queue = CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(
            !queue.is_empty(),
            "CheckpointingQueues should have entries from legacy path"
        );

        // Now commit a large attestation that triggers the catch-up path (2+ checkpoint widths)
        let fragment_big = construct_fragment(
            Some(small_attestation.digest()),
            RangeInclusive::new(11, 499),
        );
        let big_attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            500,
            Some(small_attestation.digest()),
            Some(fragment_big),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            big_attestation.clone(),
        ));

        // CheckpointingQueues should be cleared after catch-up
        let queue = CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(
            queue.is_empty(),
            "CheckpointingQueues should be cleared after catch-up path"
        );

        // Checkpoints should exist
        assert!(Attestation::checkpoints(SUPPORTED_CHAIN_KEY, checkpoint_width).is_some());
    })
}

#[test]
fn create_checkpoints_from_continuity_proof_below_threshold_uses_legacy_path() {
    // When proof spans less than 2 checkpoint intervals, the legacy queue-based path should be used.
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));
        progress_to_block(5);

        // Genesis attestation
        let genesis_attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            genesis_attestation.clone(),
        ));

        // Attestation with proof spanning less than 2*checkpoint_width (< 200 blocks)
        // This should use the legacy path and add to CheckpointingQueues
        let fragment = construct_fragment(
            Some(genesis_attestation.digest()),
            RangeInclusive::new(1, 149),
        );
        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            150,
            Some(genesis_attestation.digest()),
            Some(fragment),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation.clone(),
        ));

        // Should use legacy path — CheckpointingQueues should have entries
        let queue = CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(
            !queue.is_empty(),
            "Legacy path should populate CheckpointingQueues"
        );
    })
}

#[test]
fn create_checkpoints_from_continuity_proof_at_exact_boundary() {
    // When header_number falls exactly on a checkpoint boundary, it should still be created.
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let checkpoint_width = 100u64;

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));
        progress_to_block(5);

        // Genesis attestation
        let genesis_attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            genesis_attestation.clone(),
        ));

        // Attestation at exactly block 300 (a checkpoint boundary) with 299 blocks of continuity
        // (blocks 1-299). The proof has 299 blocks >= 2*checkpoint_width (200), triggering catch-up.
        let fragment = construct_fragment(
            Some(genesis_attestation.digest()),
            RangeInclusive::new(1, 299),
        );
        let attestation_300 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            300,
            Some(genesis_attestation.digest()),
            Some(fragment),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_300.clone(),
        ));

        // Checkpoint at 100 should exist (from continuity proof block)
        assert!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, checkpoint_width).is_some(),
            "Checkpoint at block 100 should exist"
        );

        // Checkpoint at 200 should exist (from continuity proof block)
        assert!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, 2 * checkpoint_width).is_some(),
            "Checkpoint at block 200 should exist"
        );

        // Checkpoint at 300 should exist (from continuity proof block)
        assert!(
            Attestation::checkpoints(SUPPORTED_CHAIN_KEY, 3 * checkpoint_width).is_some(),
            "Checkpoint at block 300 should exist"
        );

        let last_checkpoint = Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY)
            .expect("Last checkpoint should exist");
        assert_eq!(last_checkpoint.block_number, 300);
    })
}

#[test]
fn create_checkpoints_from_continuity_proof_with_unaligned_last_attestation() {
    // Regression test (devnet crash 2026-02-26): when the latest on-chain attestation
    // is NOT aligned to a checkpoint boundary, the next large attestation's continuity
    // proof starts mid-interval. Checkpoint boundaries that fall in the gap between
    // the last checkpoint and the proof start must be resolved from previously queued
    // attestations (in CheckpointingQueues) rather than erroring.
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let att_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);
        let checkpoint_width = att_interval * att_per_check as u64;
        assert_eq!(checkpoint_width, 100);

        // Set up: last checkpoint at block 200, with queued attestations covering
        // blocks 201–391 in the CheckpointingQueues. The catch-up attestation's
        // continuity proof starts at 392, so checkpoint target 300 must be
        // resolved from the queued attestations.
        let forced_checkpoint = AttestationCheckpoint {
            block_number: 200,
            digest: Digest::default(),
        };
        LastCheckpoint::<Test>::insert(SUPPORTED_CHAIN_KEY, &forced_checkpoint);

        // Create queued attestations covering blocks 201–390 (19 attestations of
        // 10 blocks each: 201-210, 211-220, ..., 381-390), then one for 391.
        let mut prev_digest = Digest::default();
        let mut queue: sp_std::collections::vec_deque::VecDeque<Digest> =
            sp_std::collections::vec_deque::VecDeque::new();

        for i in 0..19u64 {
            let start = 201 + i * att_interval;
            let end = start + att_interval - 1;
            let fragment = construct_fragment(Some(prev_digest), RangeInclusive::new(start, end));
            let att = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                end + 1,
                Some(prev_digest),
                Some(fragment),
            );
            let digest = att.digest();
            Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, digest, att);
            queue.push_back(digest);
            prev_digest = digest;
        }

        // One more attestation for block 391 (non-aligned)
        let fragment_391 = construct_fragment(Some(prev_digest), RangeInclusive::new(391, 391));
        let att_391 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            392,
            Some(prev_digest),
            Some(fragment_391),
        );
        let att_391_digest = att_391.digest();
        Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, att_391_digest, att_391);
        queue.push_back(att_391_digest);
        prev_digest = att_391_digest;

        CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queue);

        // Build the large catch-up attestation: proof covering blocks 392–891.
        let fragment_catchup = construct_fragment(Some(prev_digest), RangeInclusive::new(392, 891));
        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            892,
            Some(prev_digest),
            Some(fragment_catchup),
        );
        let attestation_digest = attestation.digest();

        // Without the fix this returns Err(CheckpointCreationError) because it
        // can't find block 300 in the current proof (which starts at 392).
        // With the fix, block 300's digest is resolved from the queued attestations.
        assert_ok!(Attestation::create_checkpoints_from_continuity_proof(
            SUPPORTED_CHAIN_KEY,
            &attestation,
            attestation_digest,
        ));

        for &block_num in &[300u64, 400, 500, 600, 700, 800] {
            assert!(
                Attestation::checkpoints(SUPPORTED_CHAIN_KEY, block_num).is_some(),
                "Checkpoint at block {block_num} should exist"
            );
        }

        // The head (892) is off the width grid, so it is checkpointed as well.
        let last_cp =
            Attestation::last_checkpoint(SUPPORTED_CHAIN_KEY).expect("should have last checkpoint");
        assert_eq!(last_cp.block_number, 892);
        assert_eq!(last_cp.digest, attestation_digest);

        // CheckpointingQueues should be cleared — all queued attestations were consumed
        assert!(
            Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).is_empty(),
            "CheckpointingQueues should be empty after catch-up"
        );

        // All queued attestation digests + the catch-up attestation are added to
        // AttestationRemovalQueues. With retention_duration=10, older entries get
        // pruned by remove_attestations, leaving at most 10 in the queue.
        let removal_queue = AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(
            !removal_queue.is_empty(),
            "Removal queue should not be empty"
        );
        assert!(
            removal_queue.contains(&attestation_digest),
            "Catch-up attestation digest should be in removal queue"
        );

        // Verify the checkpoint at 300 has the correct digest — it should match
        // the block at height 300 from one of the queued attestations' continuity
        // proofs (attestation covering 291-300 contains block 300).
        let checkpoint_300_digest = Attestation::checkpoints(SUPPORTED_CHAIN_KEY, 300).unwrap();
        // The 10th queued attestation covers blocks 291-300 (i=9: start=291, end=300).
        // Its continuity proof's last block (300) should match.
        assert_ne!(
            checkpoint_300_digest,
            Digest::default(),
            "Checkpoint 300 digest should be a real value, not default"
        );
    })
}

#[test]
fn create_checkpoints_from_continuity_proof_adds_to_removal_queue() {
    // Attestation should be added to removal queue when catch-up checkpoints are created.
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));
        progress_to_block(5);

        // Genesis attestation
        let genesis_attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            genesis_attestation.clone(),
        ));

        // Large attestation triggering catch-up
        let fragment = construct_fragment(
            Some(genesis_attestation.digest()),
            RangeInclusive::new(1, 499),
        );
        let attestation_500 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            500,
            Some(genesis_attestation.digest()),
            Some(fragment),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_500.clone(),
        ));

        // Removal queue should contain the attestation digest
        let removal_queue = AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(
            removal_queue.contains(&attestation_500.digest()),
            "Attestation digest should be in removal queue"
        );
    })
}

#[test]
fn creating_checkpoint_purges_attestations_in_removal_queue() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints_in_retention = 1;
        let checkpoints_to_create = checkpoints_in_retention + 2;
        // Setup state.
        // 3 checkpoints worth of attestations
        // 2 checkpoints worth recorded in checkpointing queue
        // 1 checkpoint worth recorded in removal queue
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let att_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        let att_per_check = Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY);

        // For this test we assume default values, where attestations per checkpoint == retention duration
        assert_eq!(
            att_per_check * checkpoints_in_retention,
            Attestation::attestation_retention_duration(SUPPORTED_CHAIN_KEY)
        );

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        progress_to_block(5);

        let mut last_digest: Option<H256> = None;
        let mut removed_by_checkpoint: Vec<H256> = Vec::new();
        let mut kept_after_checkpoint: Vec<SignedAttestation<H256, u64>> = Vec::new();

        for i in 0..((att_per_check * checkpoints_to_create + 1) + 1) {
            let attestation_header_number = att_interval * i as u64;
            let fragment_start = attestation_header_number.saturating_sub(att_interval) + 1;
            let fragment = construct_fragment(
                last_digest,
                RangeInclusive::new(fragment_start, attestation_header_number.saturating_sub(1)),
            );

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                att_interval * i as u64,
                last_digest,
                Some(fragment),
            );
            System::set_block_number(System::block_number() + 1);
            last_digest = Some(attestation.digest());

            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone()
            ));

            match i {
                i if i < att_per_check + 1 => {
                    // First 10 attestations added to the AttestationRemovalQueue should be purged after last checkpoint
                    // with default values.
                    removed_by_checkpoint.push(attestation.digest());
                }
                _ => {
                    // All attestations condensed in current checkpoint are kept for AttestationRetentionDuration
                    kept_after_checkpoint.push(attestation);
                }
            }
        }

        assert_eq!(
            Attestation::attestation_removal_queue(SUPPORTED_CHAIN_KEY).len(),
            (att_per_check * checkpoints_in_retention) as usize
        );

        for removed_digest in removed_by_checkpoint {
            assert_eq!(
                Attestation::attestations(SUPPORTED_CHAIN_KEY, removed_digest),
                None
            );
        }

        for kept_attestation in kept_after_checkpoint {
            assert_eq!(
                Attestation::attestations(SUPPORTED_CHAIN_KEY, kept_attestation.digest()),
                Some(kept_attestation)
            )
        }
    })
}

#[test]
fn checkpointing_rolls_back_storage_changes_if_checkpointing_queue_does_not_match_attestations_map()
{
    ExtBuilder.build_and_execute(|| {
        // Setup almost two full checkpoints of attestations, so that
        // the next attestation submitted triggers checkpoint creation.
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        let att_interval = Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY);
        let att_per_check =
            Attestation::attestation_checkpoint_interval(SUPPORTED_CHAIN_KEY) as u64;

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let (attestations, mut last_digest) =
            create_checkpoint(att_per_check, None, vec![attestor.clone()]);

        // Inserts a garbage checkpointing queue entry without corresponding
        // attestations entry. We break checkpointing part way through,
        // requiring that all previous state changes be rolled back.
        CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |queue| {
            queue.push_back([0u8; 32].into());
        });

        // Trigger checkpointing by adding one more full interval of attestations
        for i in (att_per_check)..(att_per_check * 2) {
            let attestation_header_number = att_interval * i;
            let fragment_start = attestation_header_number.saturating_sub(att_interval) + 1;
            let fragment = construct_fragment(
                last_digest,
                RangeInclusive::new(fragment_start, attestation_header_number.saturating_sub(1)),
            );

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                attestation_header_number,
                last_digest,
                Some(fragment),
            );
            System::set_block_number(System::block_number() + 1);
            last_digest = Some(attestation.digest());

            // Final attestation
            if i == att_per_check * 2 {
                // Before committing final attestation, queue should contain 2
                // checkpoints worth of attestations - 1
                assert_eq!(
                    Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
                    (att_per_check * 2 - 1) as usize
                );

                assert_ok!(Attestation::commit_attestation(
                    attestor.attestor_origin.clone(),
                    attestation.clone()
                ));

                // The final attestation should have been successfully added to
                // the queue, and then any removals from the queue due to
                // checkpointing should have been rolled back.
                assert_eq!(
                    Attestation::checkpointing_queues(SUPPORTED_CHAIN_KEY).len(),
                    (att_per_check * 2) as usize
                );

                // Check that no attestations are missing from storage
                for attestation in &attestations {
                    assert_eq!(
                        Attestation::attestations(SUPPORTED_CHAIN_KEY, attestation.digest()),
                        Some(attestation.clone())
                    );
                }
            } else {
                // No checkpointing this pass
                assert_ok!(Attestation::commit_attestation(
                    attestor.attestor_origin.clone(),
                    attestation.clone()
                ));
            }
        }
    })
}

#[test]
fn removing_attestor_and_unbonding_staked_funds_work() {
    ExtBuilder.build_and_execute(|| {
        // register attestor
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        let min_bond_requirement = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);

        // Unregister attestor
        assert_ok!(Attestation::unregister_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));

        let att = Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1);
        assert!(att.is_none());

        // We are still staked
        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);

        // Get balance locks
        let locks = Balances::locks(&STASH_1);
        assert_eq!(locks.len(), 1);

        let locked_balance = Attestation::get_locked_balance(&attestor.stash_id);
        assert_eq!(locked_balance, min_bond_requirement);

        // Progress to block 50
        progress_to_block(50);

        // Withdraw unbonded
        assert_ok!(Attestation::withdraw_unbonded(attestor.stash));

        // We are no longer staked
        let ledger = Ledger::<Test>::get(STASH_1);
        // Ledger is nuked
        assert!(ledger.is_none());

        // Get balance locks
        let locks = Balances::locks(&STASH_1);
        assert_eq!(locks.len(), 0);

        let locked_balance = Attestation::get_locked_balance(&attestor.stash_id);
        assert_eq!(locked_balance, 0);

        System::assert_last_event(
            crate::Event::Withdrawn {
                stash: STASH_1,
                amount: 100_000_000_000_000_000_000,
            }
            .into(),
        );
    });
}

#[test]
fn withdrawing_unbonded_from_non_unregistered_attestors_fails() {
    ExtBuilder.build_and_execute(|| {
        // register attestor
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        let min_bond_requirement = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);

        // Get balance locks
        let locks = Balances::locks(&STASH_1);
        assert_eq!(locks.len(), 1);

        // Progress to block 50
        progress_to_block(50);

        // Try to withdraw unbonded
        // Should do nothing since the attestor is not unregistered
        assert_ok!(Attestation::withdraw_unbonded(attestor.stash));

        // Get balance locks
        let locks = Balances::locks(&STASH_1);
        assert_eq!(locks.len(), 1);

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);
    });
}

#[test]
fn removing_attestor_and_withdrawing_fails_if_not_waited_long_enough() {
    ExtBuilder.build_and_execute(|| {
        // register attestor
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        let min_bond_requirement = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);

        // Unregister attestor
        assert_ok!(Attestation::unregister_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));

        let att = Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1);
        assert!(att.is_none());

        // We are still staked
        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);

        // Get balance locks
        let locks = Balances::locks(&STASH_1);
        assert_eq!(locks.len(), 1);

        // Progress to block 5
        progress_to_block(5);

        // Withdraw unbonded
        // Unbonding period is 2 eras, we are at era 1 so we should not be able to withdraw
        assert_ok!(Attestation::withdraw_unbonded(attestor.stash));

        // We are still staked
        let ledger = Ledger::<Test>::get(STASH_1);
        assert!(ledger.is_some());
        let ledger = ledger.unwrap();
        assert_eq!(ledger.stash, STASH_1);
        // The total staked amount should be equal to the min bond requirement
        assert_eq!(ledger.total_staked, min_bond_requirement);
        assert_eq!(ledger.unlocking.len(), 1);
        assert_eq!(ledger.unlocking[0].era, 3);
    });
}

#[test]
fn unregistering_attestor_which_is_not_yours_fails() {
    ExtBuilder.build_and_execute(|| {
        // register attestor
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_noop!(
            Attestation::unregister_attestor(
                RuntimeOrigin::signed(STASH_2),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id
            ),
            Error::<Test>::NotYourAttestor
        );
    });
}

#[test]
fn unregistering_non_existant_attestor_fails() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::unregister_attestor(
                RuntimeOrigin::signed(STASH_1),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ),
            Error::<Test>::AddressNotAttestor
        );
    });
}

fn current_era() -> u32 {
    pallet_staking::CurrentEra::<Test>::get().unwrap_or(0)
}

/// Replace the stash's unlocking queue with `(value, era)` chunks, keeping `total_staked` and the
/// bond lock consistent with them.
fn set_unlocking_chunks(stash: AccountId, chunks: Vec<(u128, u32)>) {
    let mut ledger = Ledger::<Test>::get(stash).expect("stash has a ledger");
    ledger.total_staked = ledger.active + chunks.iter().map(|(value, _)| value).sum::<u128>();
    ledger.unlocking = BoundedVec::try_from(
        chunks
            .into_iter()
            .map(|(value, era)| crate::ledger::UnlockChunk { value, era })
            .collect::<Vec<_>>(),
    )
    .expect("within MaxUnlockingChunks");
    ledger.update().expect("ledger update");
}

/// A stash whose unlocking queue is at `MaxUnlockingChunks`, at an era late enough for chunks to
/// have matured. `pending` is how many chunks at the back are still locked (eras below the
/// `BondingDuration` horizon of a new unbond, so they never merge with it); the rest have matured.
/// Returns the current era.
fn stash_with_full_unlocking_queue(stash: AccountId, pending: usize) -> u32 {
    progress_to_block(120);
    let era = current_era();
    let max = <Test as Config>::MaxUnlockingChunks::get() as usize;
    assert!(era > max as u32, "need enough eras for matured chunks");

    let unit = u128::from(ONE_TENTH_CTC);
    let matured = max - pending;
    let chunks = (0..max)
        .map(|i| {
            if i < matured {
                (unit, era - (matured - i) as u32)
            } else {
                (unit, era + 1 + (i - matured) as u32 % 2)
            }
        })
        .collect();
    set_unlocking_chunks(stash, chunks);
    assert_eq!(
        Ledger::<Test>::get(stash).unwrap().unlocking.len(),
        max,
        "queue is full"
    );
    era
}

#[test]
fn unregistering_attestor_releases_matured_chunks_when_unlocking_is_full() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        let bond = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        // The last two chunks are still locked; the other eight have matured.
        let era = stash_with_full_unlocking_queue(STASH_1, 2);
        let max = <Test as Config>::MaxUnlockingChunks::get() as usize;
        let released = (max - 2) as u128 * u128::from(ONE_TENTH_CTC);

        assert_ok!(Attestation::unregister_attestor(
            attestor.stash,
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        // Only the matured chunks left the queue; the new unbond was appended behind the two
        // that are still locked.
        let ledger = Ledger::<Test>::get(STASH_1).unwrap();
        let pending = u128::from(ONE_TENTH_CTC);
        assert_eq!(
            ledger
                .unlocking
                .iter()
                .map(|chunk| (chunk.value, chunk.era))
                .collect::<Vec<_>>(),
            vec![
                (pending, era + 1),
                (pending, era + 2),
                (bond, era + <Test as Config>::BondingDuration::get()),
            ]
        );
        assert_eq!(ledger.active, 0);
        // What is still locked matches what the ledger accounts for.
        assert_eq!(ledger.total_staked, 2 * pending + bond);
        assert_eq!(
            Attestation::get_locked_balance(&STASH_1),
            ledger.total_staked
        );

        System::assert_has_event(
            crate::Event::Withdrawn {
                stash: STASH_1,
                amount: released,
            }
            .into(),
        );
        System::assert_has_event(
            crate::Event::Unbonded {
                stash: STASH_1,
                amount: bond,
            }
            .into(),
        );
    });
}

#[test]
fn unregistering_attestor_fails_when_unlocking_is_full_and_nothing_has_matured() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        let max = <Test as Config>::MaxUnlockingChunks::get() as usize;
        stash_with_full_unlocking_queue(STASH_1, max);

        // `assert_noop!` also proves nothing was persisted on the way to the error.
        assert_noop!(
            Attestation::unregister_attestor(
                attestor.stash,
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ),
            Error::<Test>::NoMoreChunks
        );
    });
}

#[test]
fn unregistering_attestor_merges_into_the_last_chunk_when_unlocking_is_full() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        let bond = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        // Full queue, nothing matured, but the last chunk already sits at the era this unbond
        // would get: it needs no extra slot.
        let max = <Test as Config>::MaxUnlockingChunks::get() as usize;
        let era = stash_with_full_unlocking_queue(STASH_1, max);
        let same_era = era + <Test as Config>::BondingDuration::get();
        let mut ledger = Ledger::<Test>::get(STASH_1).unwrap();
        ledger.unlocking.last_mut().unwrap().era = same_era;
        let last_before = ledger.unlocking.last().unwrap().value;
        ledger.update().unwrap();

        assert_ok!(Attestation::unregister_attestor(
            attestor.stash,
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        let ledger = Ledger::<Test>::get(STASH_1).unwrap();
        assert_eq!(ledger.unlocking.len(), max);
        let last = ledger.unlocking.last().unwrap();
        assert_eq!((last.value, last.era), (last_before + bond, same_era));
    });
}

// The devnet incident: kicking several attestors of one stash in a row, with a queue full of
// chunks nobody withdrew. The first kick releases the matured chunks; the rest share its era.
#[test]
fn kicking_several_attestors_of_a_stash_with_a_full_unlocking_queue_succeeds() {
    ExtBuilder.build_and_execute(|| {
        let first = Attestor::new(STASH_1, ATTESTOR_1);
        let second = Attestor::new(STASH_1, ATTESTOR_2);
        for attestor in [&first, &second] {
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));
        }
        let bond = Attestation::min_bond_requirement(SUPPORTED_CHAIN_KEY);

        let era = stash_with_full_unlocking_queue(STASH_1, 0);

        for attestor in [&first, &second] {
            assert_ok!(Attestation::kick_active_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
                true
            ));
            assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, attestor.attestor_id).is_none());
        }

        // Every matured chunk is gone; both unbonds share one chunk.
        let ledger = Ledger::<Test>::get(STASH_1).unwrap();
        assert_eq!(
            ledger
                .unlocking
                .iter()
                .map(|chunk| (chunk.value, chunk.era))
                .collect::<Vec<_>>(),
            vec![(2 * bond, era + <Test as Config>::BondingDuration::get())]
        );
    });
}

#[test]
fn chilled_attestor_cannot_commit_attestation() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        // Toggle to active
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        // Toggle to chilled
        assert_ok!(Attestation::chill(
            RuntimeOrigin::signed(STASH_1,),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));

        progress_to_block(5);

        let target_sample_size = Attestation::target_sample_size(SUPPORTED_CHAIN_KEY);
        assert!(target_sample_size > 0);

        let attestation = create_signed_attestation(vec![attestor.clone()], 1, 10, None, None);

        let result = Attestation::validate_attestation(attestation.chain_key(), &attestation);
        assert_err!(result, Error::<Test>::MajorityNotReached);
    });
}

/// After an attestor chills + unregisters, the threshold-counted set (active) and the
/// BLS-aggregated set must agree. Pre-fix, the precompile counted active-only for threshold
/// but aggregated everyone listed in the raw attestor vec (including the retired entry whose
/// key was still resolvable via `RetiredAttestorBlsKeys`), letting an attestation with a
/// post-retirement signer pass aggregate verification while the threshold check was satisfied
/// only by the remaining active attestors. The fix gathers keys from the active eligible set,
/// so an attestation listing a retired attestor as a co-signer now falls below threshold.
#[test]
fn validate_attestation_rejects_when_co_signer_is_retired() {
    ExtBuilder.build_and_execute(|| {
        let attestor_a = Attestor::new(STASH_1, ATTESTOR_1);
        let attestor_b = Attestor::new(STASH_2, ATTESTOR_2);

        // Threshold = 2 so a single remaining active attestor cannot satisfy quorum on its own.
        TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 2u32);

        assert_ok!(Attestation::register_attestor(
            attestor_a.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_a.attestor_id,
        ));
        assert_ok!(Attestation::register_attestor(
            attestor_b.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_b.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor_a.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor_a.public_key,
            attestor_a.signature
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor_b.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor_b.public_key,
            attestor_b.signature
        ));

        progress_to_block(5);

        let attestation = create_signed_attestation(
            vec![attestor_a.clone(), attestor_b.clone()],
            SUPPORTED_CHAIN_KEY,
            0,
            None,
            None,
        );

        assert_ok!(Attestation::chill(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            attestor_a.attestor_id
        ));
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
        assert_ok!(Attestation::unregister_attestor(
            attestor_a.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_a.attestor_id
        ));

        assert!(!Attestation::attestor_is_registered(
            SUPPORTED_CHAIN_KEY,
            &ATTESTOR_1
        ));
        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        // `attestor_a`'s retirement leaves `attestor_b` as the only active attestor, and the
        // quorum is `2/3+1` of `|ActiveAttestors|` — a one-member set
        // would put it at 1 and `attestor_b` would satisfy it alone, masking the regression this
        // test guards. Pad the active set back to 2 (post-election, so the election cannot
        // overwrite it) to keep the quorum at 2.
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 2);

        // With `attestor_a` retired, only `attestor_b` remains in the active eligible set,
        // which is below the threshold of 2.
        assert_err!(
            Attestation::validate_attestation(attestation.chain_key(), &attestation),
            Error::<Test>::MajorityNotReached
        );
    });
}

/// Same scenario as [`validate_attestation_rejects_when_co_signer_is_retired`], but exercises the
/// full `commit_attestation` extrinsic.
#[test]
fn commit_attestation_rejects_when_co_signer_is_retired() {
    ExtBuilder.build_and_execute(|| {
        TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 2u32);
        let attestor_a = Attestor::new(STASH_1, ATTESTOR_1);
        let attestor_b = Attestor::new(STASH_2, ATTESTOR_2);

        assert_ok!(Attestation::register_attestor(
            attestor_a.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_a.attestor_id,
        ));
        assert_ok!(Attestation::register_attestor(
            attestor_b.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_b.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor_a.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor_a.public_key,
            attestor_a.signature
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor_b.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor_b.public_key,
            attestor_b.signature
        ));

        progress_to_block(5);

        let attestation = create_signed_attestation(
            vec![attestor_a.clone(), attestor_b.clone()],
            SUPPORTED_CHAIN_KEY,
            0,
            None,
            None,
        );

        assert_ok!(Attestation::chill(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            attestor_a.attestor_id
        ));
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
        assert_ok!(Attestation::unregister_attestor(
            attestor_a.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor_a.attestor_id
        ));

        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        // `attestor_a`'s retirement leaves `attestor_b` as the only active attestor, and the
        // quorum is `2/3+1` of `|ActiveAttestors|` — a one-member set
        // would put it at 1 and `attestor_b` would satisfy it alone, masking the regression this
        // test guards. Pad the active set back to 2 (post-election, so the election cannot
        // overwrite it) to keep the quorum at 2.
        pad_active_attestors(SUPPORTED_CHAIN_KEY, 2);

        assert_err!(
            Attestation::commit_attestation(
                attestor_b.attestor_origin.clone(),
                attestation.clone()
            ),
            Error::<Test>::MajorityNotReached
        );

        assert!(Attestation::attestations(SUPPORTED_CHAIN_KEY, attestation.digest()).is_none());
    });
}

/// Voluntary `chill` from active keeps the controller in `ActiveAttestors` until the next election
/// (same era-boundary semantics as `Waiting` → `Active`).
#[test]
fn voluntary_chill_keeps_attestor_in_active_set_until_next_election() {
    ExtBuilder.build_and_execute(|| {
        let att = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            att.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(att.attestor_id),
            SUPPORTED_CHAIN_KEY,
            att.public_key,
            att.signature
        ));

        progress_to_block(5);

        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        assert_ok!(Attestation::chill(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            att.attestor_id
        ));

        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        assert!(!ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));
    });
}

/// After unbond completes and the stash withdraws, retired BLS material must be purged from
/// `RetiredAttestorBlsKeys` / `RetiredAttestorKeysByStash`.
#[test]
fn retired_bls_key_storage_cleared_after_full_unbond_withdraw() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        assert_ok!(Attestation::chill(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));
        assert_ok!(Attestation::unregister_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));

        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        progress_to_block(50);

        assert_ok!(Attestation::withdraw_unbonded(attestor.stash));

        assert!(!crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!crate::RetiredAttestorKeysByStash::<Test>::contains_key(
            STASH_1
        ));
    });
}

/// If this stash's index lists another stash's retired controller, `purge_retired_bls_keys_for_stash`
/// must only drop the dangling index pair — never delete the [`RetiredAttestorBlsKeys`] row.
#[test]
fn purge_retired_bls_does_not_remove_other_stash_bls_row_on_index_mismatch() {
    ExtBuilder.build_and_execute(|| {
        let a1 = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(a1.attestor_id),
            SUPPORTED_CHAIN_KEY,
            a1.public_key,
            a1.signature
        ));
        assert_ok!(Attestation::chill(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id
        ));
        assert_ok!(Attestation::unregister_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id
        ));

        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let a2 = Attestor::new(STASH_2, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            a2.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a2.attestor_id
        ));

        crate::RetiredAttestorKeysByStash::<Test>::mutate(STASH_2, |vec| {
            vec.try_push((SUPPORTED_CHAIN_KEY, ATTESTOR_1)).unwrap();
        });

        progress_to_block(50);

        assert_ok!(Attestation::withdraw_unbonded(RuntimeOrigin::signed(
            STASH_2
        )));

        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!crate::RetiredAttestorKeysByStash::<Test>::contains_key(
            STASH_2
        ));
        assert!(crate::RetiredAttestorKeysByStash::<Test>::get(STASH_1)
            .iter()
            .any(|(k, id)| *k == SUPPORTED_CHAIN_KEY && *id == ATTESTOR_1));
    });
}

/// A different stash must not be able to clear (and thereby prematurely release) the retired
/// BLS-key protection another stash created by unregistering its controller. `register_attestor`
/// accepts an arbitrary `attestor_id`, so this would otherwise be a cross-stash griefing primitive.
#[test]
fn register_attestor_cannot_clear_another_stashs_retired_bls_protection() {
    ExtBuilder.build_and_execute(|| {
        let a1 = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(a1.attestor_id),
            SUPPORTED_CHAIN_KEY,
            a1.public_key,
            a1.signature
        ));
        assert_ok!(Attestation::chill(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id
        ));
        assert_ok!(Attestation::unregister_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id
        ));

        // STASH_1 retired ATTESTOR_1: its BLS key is claimed and protected until unbond elapses.
        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert_eq!(
            BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, a1.public_key),
            Some(ATTESTOR_1)
        );

        // A different stash registering the same controller must be rejected, leaving the
        // retired protection (BLS row + key claim) intact.
        assert_err!(
            Attestation::register_attestor(
                RuntimeOrigin::signed(STASH_2),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1,
            ),
            Error::<Test>::ControllerRetiredByAnotherStash
        );
        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert_eq!(
            BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, a1.public_key),
            Some(ATTESTOR_1)
        );

        // The owning stash may still re-register its own controller, clearing its own protection.
        assert_ok!(Attestation::register_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1,
        ));
        assert!(!crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!BlsKeyOwner::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            a1.public_key
        ));
    });
}

/// Companion to `register_attestor_cannot_clear_another_stashs_retired_bls_protection`: the
/// protection is only meant to persist *until the retiring stash's unbond delay elapses*. Once
/// STASH_1 has unbonded and withdrawn — purging its retired BLS row and releasing the key claim —
/// a different stash must be able to register that same controller and reclaim the same BLS key.
#[test]
fn register_attestor_succeeds_after_another_stashs_unbond_delay_elapses() {
    ExtBuilder.build_and_execute(|| {
        let a1 = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(a1.attestor_id),
            SUPPORTED_CHAIN_KEY,
            a1.public_key,
            a1.signature
        ));
        assert_ok!(Attestation::chill(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id
        ));
        assert_ok!(Attestation::unregister_attestor(
            a1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            a1.attestor_id
        ));

        // STASH_1 retired ATTESTOR_1: protection in place while the unbond delay is pending.
        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert_eq!(
            BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, a1.public_key),
            Some(ATTESTOR_1)
        );

        // Advance past the bonding duration and let STASH_1 withdraw, purging the retired row and
        // releasing the BLS-key claim.
        progress_to_block(50);
        assert_ok!(Attestation::withdraw_unbonded(a1.stash.clone()));

        assert!(!crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(!BlsKeyOwner::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            a1.public_key
        ));

        // With the protection lapsed, a different stash can now register the same controller.
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_2),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1,
        ));

        // ...and reclaim the very same BLS key that STASH_1 had retired.
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            a1.public_key,
            a1.signature
        ));
        assert_eq!(
            BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, a1.public_key),
            Some(ATTESTOR_1)
        );
    });
}

#[test]
fn on_supported_chain_removed_clears_retired_attestor_keys_by_stash() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        assert_ok!(Attestation::chill(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));
        assert_ok!(Attestation::unregister_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));

        assert!(!crate::RetiredAttestorKeysByStash::<Test>::get(STASH_1).is_empty());

        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false
        ));

        assert!(!crate::RetiredAttestorKeysByStash::<Test>::contains_key(
            STASH_1
        ));
    });
}

#[test]
fn withdraw_unbonded_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::withdraw_unbonded(RuntimeOrigin::none()),
            BadOrigin
        );
    })
}

#[test]
fn withdraw_unbonded_should_error_when_signer_is_not_a_stash() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::withdraw_unbonded(RuntimeOrigin::signed(STASH_1)),
            Error::<Test>::NotStash
        );
    })
}

#[test]
fn on_supported_chain_removed_cleans_up_storage_and_chills_attestors() {
    ExtBuilder.build_and_execute(|| {
        let dummy_val: u32 = 5000;

        // Set up attestors to be chilled
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        let attestor2 = Attestor::new(STASH_1, ATTESTOR_2);
        assert_ok!(Attestation::register_attestor(
            attestor2.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor2.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor2.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor2.public_key,
            attestor2.signature
        ));

        // Set up all storage items we want to remove:
        ActiveAttestors::<Test>::insert(SUPPORTED_CHAIN_KEY, vec![ATTESTOR_1]);
        Invulnerables::<Test>::insert(SUPPORTED_CHAIN_KEY, ATTESTOR_1, true);
        MaxAttestors::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val);
        MaxInvulnerables::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val);

        // Fill in attestations, checkpointing queue, and last digest
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let max_attestations =
            AttestationCheckpointInterval::<Test>::get(SUPPORTED_CHAIN_KEY) * 2 + 1; // +1 because very first attestation is kept
        for i in 0..max_attestations {
            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                (i * 10) as u64,
                None,
                None,
            );
            Attestations::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                attestation.digest(),
                attestation.clone(),
            );

            if i != 0 {
                // Very first attestation never goes in a checkpointing queue
                let mut queue = CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
                queue.push_back(attestation.digest());
                CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queue);

                // Insert checkpoint
                let checkpoint = AttestationCheckpoint {
                    block_number: i as u64, // Mimic gap between checkpoint blocks
                    digest: attestation.digest(),
                };
                Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, i as u64, attestation.digest());
                LastCheckpoint::<Test>::insert(SUPPORTED_CHAIN_KEY, checkpoint);
            }
            if i == max_attestations - 1 {
                LastDigest::<Test>::insert(
                    SUPPORTED_CHAIN_KEY,
                    (attestation.header_number(), attestation.digest()),
                );
            }
        }

        PendingTargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val);
        TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val);
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val as u64);
        PendingAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val as u64);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, dummy_val);

        // Remove supported chain
        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true
        ));

        // Check that attestor 1 is chilled
        assert_eq!(
            Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor.attestor_id)
                .unwrap()
                .status,
            AttestorStatus::Idle
        );
        // Check that attestor 2 is chilled
        assert_eq!(
            Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor2.attestor_id)
                .unwrap()
                .status,
            AttestorStatus::Idle
        );

        // Check that storage items have been cleared
        assert_eq!(
            ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY),
            Vec::<mock::AccountId>::new()
        );
        assert_eq!(
            Invulnerables::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            0
        );
        assert_eq!(
            MaxAttestors::<Test>::get(SUPPORTED_CHAIN_KEY),
            <Test as Config>::MaxAttestationNodes::get()
        );
        assert_eq!(
            MaxInvulnerables::<Test>::get(SUPPORTED_CHAIN_KEY),
            <Test as Config>::MaxAttestationNodes::get()
        );
        assert_eq!(
            Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            0
        );
        assert_eq!(
            CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY),
            Vec::<Digest>::new()
        );
        assert_eq!(LastDigest::<Test>::get(SUPPORTED_CHAIN_KEY), None);
        assert_eq!(
            PendingTargetSampleSize::<Test>::get(SUPPORTED_CHAIN_KEY),
            None
        );
        assert_eq!(
            TargetSampleSize::<Test>::get(SUPPORTED_CHAIN_KEY),
            <Test as Config>::DefaultTargetSampleSize::get()
        );
        assert_eq!(
            ChainAttestationInterval::<Test>::get(SUPPORTED_CHAIN_KEY),
            <Test as Config>::DefaultAttestationInterval::get()
        );
        assert_eq!(
            PendingAttestationInterval::<Test>::get(SUPPORTED_CHAIN_KEY),
            None
        );
        assert_eq!(
            AttestationCheckpointInterval::<Test>::get(SUPPORTED_CHAIN_KEY),
            <Test as Config>::DefaultAttestationsPerCheckpoint::get()
        );
        assert_eq!(LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY), None);

        System::assert_has_event(
            crate::Event::ClearedStorageForRemovedChain(SUPPORTED_CHAIN_KEY).into(),
        );
    })
}

#[test]
fn on_supported_chain_removed_clears_evm_address_maps() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        let digest = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof, address) = evm_registration_proof(7, &digest);
        assert_ok!(Attestation::set_attestor_evm_address(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            address,
            proof
        ));
        // Populated before removal (the attestor stays registered — only the chain goes away).
        assert!(AttestorEvmAddress::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert!(EvmAddressOwner::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            address
        ));

        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true
        ));

        // Both maps' prefixes for the removed chain must be gone (mirrors BlsKeyOwner), so a
        // re-added chain reusing this EVM key isn't blocked by a stale uniqueness entry.
        assert_eq!(
            AttestorEvmAddress::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            0
        );
        assert_eq!(
            EvmAddressOwner::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            0
        );

        // And a still-running proposer must NOT be able to re-fill the maps for the removed chain:
        // the Idle `Attestors` row survives removal, but `set_attestor_evm_address` now rejects an
        // unsupported chain (bugbot), so the cleared uniqueness entries can't be recreated.
        assert_noop!(
            Attestation::set_attestor_evm_address(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                address,
                proof
            ),
            Error::<Test>::ChainNotSupported
        );
        assert_eq!(
            AttestorEvmAddress::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            0
        );
    })
}

// Repeated calls to clear_prefix within the same block do not stack. For this reason
// we need to commit storage overlays to backend storage between calls to clear_prefix.
// In doing so, we simulate the committing of changes at the end of a block.
#[extend::ext]
impl TestExternalities {
    fn run<F: FnOnce() -> R, R>(&mut self, f: F) -> R {
        let res = self.execute_with(f);
        self.commit_all().unwrap();
        res
    }
    fn then_run(&mut self, f: impl FnOnce()) -> &mut TestExternalities {
        self.run(f);
        self
    }
}

#[test]
fn on_supported_chain_removed_cleans_up_checkpoints() {
    let added_checkpoints = MAX_CHECKPOINTS_CLEARED_PER_BLOCK * 2 + 10;
    let mut test_ext = ExtBuilder.build();
    test_ext
        .then_run(|| {
            for i in 0..added_checkpoints {
                let checkpoint_digest = H256::from(&sp_io::hashing::blake2_256(&[i]));
                let checkpoint = AttestationCheckpoint {
                    block_number: i as u64 * 100, // Mimic gap between checkpoint blocks
                    digest: checkpoint_digest,
                };
                crate::Checkpoints::<Test>::insert(
                    SUPPORTED_CHAIN_KEY,
                    checkpoint.block_number,
                    checkpoint_digest,
                );
                let pivot = Pallet::<Test>::compute_block_index_for(checkpoint.block_number);
                CheckpointBuckets::<Test>::insert(
                    (SUPPORTED_CHAIN_KEY, pivot, checkpoint.block_number),
                    (),
                );
            }
            System::set_block_number(1);
            Timestamp::set_timestamp(1);

            assert_eq!(
                Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize * 2 + 10
            );
            assert_eq!(
                CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize * 2 + 10
            )
        })
        .then_run(|| {
            // Remove supported chain
            assert_ok!(SupportedChains::remove_chain(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                true
            ));

            assert_eq!(
                Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize + 10
            );
            assert_eq!(
                CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize + 10
            )
        })
        .then_run(|| {
            progress_to_block(2);

            assert_eq!(
                Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                10
            );
            assert_eq!(
                CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                10
            )
        })
        .run(|| {
            progress_to_block(3);

            assert_eq!(
                Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                0
            );
            assert_eq!(
                CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                0
            );
            assert_eq!(
                CheckpointClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY),
                None
            );
            assert_eq!(
                BucketClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY),
                None
            );

            System::assert_last_event(crate::Event::CheckpointsCleared(SUPPORTED_CHAIN_KEY).into());
        })
}

/// Regression test: `on_supported_chain_removed` used to discard the leftover `clear_prefix`
/// cursor outright, stranding rows under the removed chain key. It now persists a cursor and
/// drains it via `on_init_clear_attestations`, like `Checkpoints`/`CheckpointBuckets` above.
#[test]
fn on_supported_chain_removed_defers_excess_attestations_to_a_cursor() {
    let attestation_count = MAX_ATTESTATIONS_CLEARED_PER_BLOCK * 2 + 10;
    let mut test_ext = ExtBuilder.build();
    let attestor = Attestor::new(STASH_1, ATTESTOR_1);
    test_ext
        .then_run(|| {
            for i in 0..attestation_count as u64 {
                let a = create_signed_attestation(
                    Vec::from([attestor.clone()]),
                    SUPPORTED_CHAIN_KEY,
                    i * 10,
                    None,
                    None,
                );
                Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a.clone());
            }
            System::set_block_number(1);
            Timestamp::set_timestamp(1);

            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                attestation_count as usize
            );
        })
        .then_run(|| {
            assert_ok!(SupportedChains::remove_chain(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false
            ));

            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                attestation_count as usize - MAX_ATTESTATIONS_CLEARED_PER_BLOCK as usize
            );
            assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());
        })
        .then_run(|| {
            progress_to_block(2);

            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                10
            );
            assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());
        })
        .run(|| {
            progress_to_block(3);

            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                0
            );
            assert_eq!(
                AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY),
                None
            );
        })
}

/// Attestors, retired keys, BLS key owners and invulnerables scale with retained state, so a
/// chain removal clears at most `MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK` of them per block, drains
/// the rest from `on_initialize`, and leaves other chains' state alone.
#[test]
fn on_supported_chain_removed_bounds_attestor_state_cleanup_per_block() {
    let count = MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK * 2 + 10;
    let other_chain = SUPPORTED_CHAIN_KEY + 1;
    let survivor = ACTIVE_ATTESTOR_FILLER_BASE;
    let stash_of = |i: u64| ACTIVE_ATTESTOR_FILLER_BASE + 10_000 + i % 20;
    let row = |stash| attestor_primitives::Attestor {
        bls_public_key: None,
        status: AttestorStatus::Active,
        stash,
    };

    // Everything the cleanup still has to do for the removed chain.
    let pending = || -> u32 {
        let not_idle = Attestors::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY)
            .filter(|(_, a)| a.status != AttestorStatus::Idle)
            .count();
        (not_idle
            + crate::RetiredAttestorBlsKeys::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count()
            + BlsKeyOwner::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count()
            + Invulnerables::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count()
            + AttestorEvmAddress::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count()
            + EvmAddressOwner::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count()) as u32
    };
    let chilled_events = || {
        System::events()
            .iter()
            .filter(|r| {
                matches!(
                    &r.event,
                    RuntimeEvent::Attestation(crate::Event::AttestorChilled(ck, _))
                        if *ck == SUPPORTED_CHAIN_KEY
                )
            })
            .count() as u32
    };

    // `run` commits between steps, as a block boundary would: `clear_prefix` only bounds the
    // keys it deletes from the backend, so rows still sitting in the overlay would skew it.
    let mut ext = ExtBuilder.build();
    ext.run(|| {
        System::set_block_number(1);
        Timestamp::set_timestamp(1);

        for i in 0..u64::from(count) {
            let id = ACTIVE_ATTESTOR_FILLER_BASE + i;
            let stash = stash_of(i);
            let bls_public_key = [i as u8; 48];
            Attestors::<Test>::insert(SUPPORTED_CHAIN_KEY, id, row(stash));
            crate::RetiredAttestorBlsKeys::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                id,
                crate::RetiredAttestorBlsKeyEntry {
                    bls_public_key,
                    purge_at_era: 100,
                    stash,
                },
            );
            crate::RetiredAttestorKeysByStash::<Test>::mutate(stash, |pairs| {
                pairs.try_push((SUPPORTED_CHAIN_KEY, id)).unwrap();
            });
            BlsKeyOwner::<Test>::insert(SUPPORTED_CHAIN_KEY, bls_public_key, id);
            Invulnerables::<Test>::insert(SUPPORTED_CHAIN_KEY, id, true);
            let address = sp_core::H160::from_low_u64_be(id);
            AttestorEvmAddress::<Test>::insert(SUPPORTED_CHAIN_KEY, id, address);
            EvmAddressOwner::<Test>::insert(SUPPORTED_CHAIN_KEY, address, id);
        }

        // Same shapes under another chain, sharing a stash with the removed chain's rows.
        Attestors::<Test>::insert(other_chain, survivor, row(stash_of(0)));
        crate::RetiredAttestorBlsKeys::<Test>::insert(
            other_chain,
            survivor,
            crate::RetiredAttestorBlsKeyEntry {
                bls_public_key: [0xAA; 48],
                purge_at_era: 100,
                stash: stash_of(0),
            },
        );
        crate::RetiredAttestorKeysByStash::<Test>::mutate(stash_of(0), |pairs| {
            pairs.try_push((other_chain, survivor)).unwrap();
        });
        BlsKeyOwner::<Test>::insert(other_chain, [0xAA; 48], survivor);
        Invulnerables::<Test>::insert(other_chain, survivor, true);
        let address = sp_core::H160::from_low_u64_be(survivor);
        AttestorEvmAddress::<Test>::insert(other_chain, survivor, address);
        EvmAddressOwner::<Test>::insert(other_chain, address, survivor);
    });

    // Genesis already seeds some state for this chain.
    let total = ext.run(pending);
    assert!(total >= count * 6);
    let attestor_rows =
        ext.run(|| Attestors::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u32);

    // The extrinsic only gets a single batch's worth of work.
    let (mut chilled, mut remaining) = ext.run(|| {
        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false
        ));
        assert!(matches!(
            RemovedChainCleanup::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(RemovedChainCleanupPhase::ChillAttestors(Some(_)))
        ));
        (chilled_events(), pending())
    });
    assert!(total - remaining <= MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK);

    // 6 phases * `count` items at 40 per block, plus slack for phases that only learn they are
    // done on the following block.
    let mut block = 1;
    while ext.run(|| RemovedChainCleanup::<Test>::contains_key(SUPPORTED_CHAIN_KEY)) {
        block += 1;
        assert!(block < 30, "cleanup did not converge");

        let (now, events) = ext.run(|| {
            progress_to_block(block);
            (pending(), chilled_events())
        });
        assert!(remaining - now <= MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK);
        remaining = now;
        chilled += events;
    }

    assert_eq!(remaining, 0);
    assert_eq!(chilled, attestor_rows);

    ext.run(|| {
        assert!(Attestors::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY)
            .all(|(_, a)| a.status == AttestorStatus::Idle));

        // No stash keeps an emptied index entry, and the other chain's pair is the only one left.
        let leftovers: Vec<_> = crate::RetiredAttestorKeysByStash::<Test>::iter().collect();
        assert_eq!(leftovers.len(), 1);
        assert_eq!(leftovers[0].0, stash_of(0));
        assert_eq!(leftovers[0].1.to_vec(), vec![(other_chain, survivor)]);

        assert_eq!(
            Attestors::<Test>::get(other_chain, survivor).map(|a| a.status),
            Some(AttestorStatus::Active)
        );
        assert!(crate::RetiredAttestorBlsKeys::<Test>::contains_key(
            other_chain,
            survivor
        ));
        assert!(BlsKeyOwner::<Test>::contains_key(other_chain, [0xAA; 48]));
        assert!(Invulnerables::<Test>::contains_key(other_chain, survivor));
        assert!(AttestorEvmAddress::<Test>::contains_key(
            other_chain,
            survivor
        ));
        assert!(EvmAddressOwner::<Test>::contains_key(
            other_chain,
            sp_core::H160::from_low_u64_be(survivor)
        ));
    });
}

/// With little retained state, the first batch finishes the whole cleanup and leaves no
/// bookkeeping behind.
#[test]
fn on_supported_chain_removed_leaves_no_cleanup_state_when_nothing_is_retained() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false
        ));

        assert!(!RemovedChainCleanup::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY
        ));
    });
}

/// Kick cooldowns of a removed chain are cleared in bounded batches, and another chain's are left.
#[test]
fn removed_chain_cleanup_drops_kick_cooldowns_of_that_chain_only() {
    let other_chain: ChainKey = 42;
    let rows = u64::from(MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK) * 2 + 5;
    let remaining = || KickedAttestors::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64;

    // `run` commits between steps, as a block boundary would: `clear_prefix` only bounds the
    // keys it deletes from the backend, so rows still sitting in the overlay would skew it.
    let mut ext = ExtBuilder.build();
    ext.run(|| {
        System::set_block_number(1);
        for i in 0..rows {
            KickedAttestors::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                ACTIVE_ATTESTOR_FILLER_BASE + i,
                50,
            );
        }
        KickedAttestors::<Test>::insert(other_chain, ATTESTOR_1, 50);
    });

    ext.run(|| {
        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false
        ));
    });
    let mut left = ext.run(remaining);
    assert!(left > 0 && rows - left <= u64::from(MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK));

    let mut block = 1;
    while ext.run(|| RemovedChainCleanup::<Test>::contains_key(SUPPORTED_CHAIN_KEY)) {
        block += 1;
        assert!(block < 30, "cleanup did not converge");
        let now = ext.run(|| {
            progress_to_block(block);
            remaining()
        });
        assert!(left - now <= u64::from(MAX_REMOVAL_CLEANUP_ITEMS_PER_BLOCK));
        left = now;
    }

    ext.run(|| {
        assert_eq!(remaining(), 0);
        assert!(KickedAttestors::<Test>::contains_key(
            other_chain,
            ATTESTOR_1
        ));
    });
}

/// `remove_chain` charges for the listener's capped work instead of a flat guess, so the
/// declared weight must at least cover the listener's own worst case.
#[test]
fn remove_chain_weight_covers_the_chain_removal_listener() {
    ExtBuilder.build_and_execute(|| {
        let listener =
            <Attestation as ChainRemovalListenerWeight>::on_supported_chain_removed_weight();
        let call = pallet_supported_chains::Call::<Test>::remove_chain {
            chain_key: SUPPORTED_CHAIN_KEY,
            remove_checkpoints: true,
        };

        assert!(listener.ref_time() > 0);
        assert!(call.get_dispatch_info().call_weight.all_gte(listener));
    });
}

/// A removed chain's cleanup may already be past a phase, so `attest` and `register_invulnerable`
/// must not write fresh rows for it.
#[test]
fn attest_and_register_invulnerable_are_rejected_for_a_removed_chain() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false
        ));

        assert_noop!(
            Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature
            ),
            Error::<Test>::ChainNotSupported
        );
        assert_noop!(
            Attestation::register_invulnerable(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_2
            ),
            Error::<Test>::ChainNotSupported
        );
    });
}

/// Regression test: a draining cursor clears `Attestations` in unpredictable (hash) order, so a
/// new row accepted mid-drain could be collaterally deleted. `commit_attestation` must reject
/// while a cursor is active and resume once it's gone.
#[test]
fn commit_attestation_blocked_while_attestation_cursor_draining() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        let attestation_2 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(attestation_1.digest()),
            None,
        );

        // Simulate a cursor left draining by a `revert_to` or chain removal.
        AttestationClearingCursors::<Test>::insert(SUPPORTED_CHAIN_KEY, Vec::from([0u8; 4]));

        assert_noop!(
            Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation_2.clone()
            ),
            Error::<Test>::AttestationCleanupInProgress
        );

        AttestationClearingCursors::<Test>::remove(SUPPORTED_CHAIN_KEY);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_2
        ));
    })
}

/// Regression test: checkpoint buckets have no generation tag, so pruning still pending for a
/// bucket would delete a checkpoint created there after the revert. `commit_attestation` must
/// reject while `CheckpointPruningStates` is set and resume once it's gone.
#[test]
fn commit_attestation_blocked_while_checkpoint_pruning_pending() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));

        let attestation_2 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            11,
            Some(attestation_1.digest()),
            None,
        );

        // Simulate buckets left to prune by a `revert_to`.
        CheckpointPruningStates::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            CheckpointPruningState {
                stop_height: 5 * CHECKPOINT_BUCKET_SIZE,
                next_pivot: CHECKPOINT_BUCKET_SIZE,
            },
        );

        assert_noop!(
            Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation_2.clone()
            ),
            Error::<Test>::AttestationCleanupInProgress
        );

        CheckpointPruningStates::<Test>::remove(SUPPORTED_CHAIN_KEY);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_2
        ));
    })
}

/// End-to-end: a real `revert_to` blocks commits while its checkpoint pruning drains, and commits
/// resume once `on_initialize` has finished it.
#[test]
fn commit_attestation_rejected_after_revert_until_checkpoint_pruning_drains() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));
        progress_to_block(5);

        let attestation_1 =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_1.clone()
        ));
        let attestation_2 = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            11,
            Some(attestation_1.digest()),
            None,
        );

        // Revert anchor at height 0, with a later checkpoint a few buckets up so pruning has work.
        let revert_height = 0;
        let stale_height = 3 * CHECKPOINT_BUCKET_SIZE;
        insert_checkpoint_and_bucket_entry::<Test>(
            SUPPORTED_CHAIN_KEY,
            revert_height,
            attestation_1.digest(),
        );
        let stale_digest = H256::from(&sp_io::hashing::blake2_256(&[1u8]));
        insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, stale_height, stale_digest);
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: stale_height,
                digest: stale_digest,
            },
        );

        assert_ok!(Attestation::revert_to(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            revert_height
        ));
        assert!(CheckpointPruningStates::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY
        ));

        // Revert already cleared `Attestations`, so only the pruning state can be blocking here.
        assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_none());
        assert_noop!(
            Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation_2.clone()
            ),
            Error::<Test>::AttestationCleanupInProgress
        );

        let mut guard = 0u64;
        while CheckpointPruningStates::<Test>::contains_key(SUPPORTED_CHAIN_KEY) {
            progress_to_block(System::block_number() + 1);
            guard += 1;
            assert!(guard < 256, "pruning did not drain in a reasonable window");
        }
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, stale_height),
            None
        );

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation_2
        ));
    })
}

/// Regression test: `get`/`contains_digest` used to trust whatever a draining cursor hadn't
/// reached yet, even though it's pre-revert garbage on its way out.
#[test]
fn get_and_contains_digest_treat_leftover_attestations_as_stale_while_cursor_draining() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation =
            create_signed_attestation(vec![attestor], SUPPORTED_CHAIN_KEY, 0, None, None);
        let digest = attestation.digest();
        Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, digest, attestation.clone());

        assert_eq!(
            Attestation::get(SUPPORTED_CHAIN_KEY, digest),
            Some(attestation)
        );
        assert!(Attestation::contains_digest(SUPPORTED_CHAIN_KEY, digest, 0));

        AttestationClearingCursors::<Test>::insert(SUPPORTED_CHAIN_KEY, Vec::from([0u8; 4]));

        // Still physically present, but no longer trusted while cleanup is draining.
        assert!(Attestations::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            digest
        ));
        assert_eq!(Attestation::get(SUPPORTED_CHAIN_KEY, digest), None);
        assert!(!Attestation::contains_digest(
            SUPPORTED_CHAIN_KEY,
            digest,
            0
        ));
    })
}

/// Regression test: `contains_digest`'s checkpoint fallback used to read `Checkpoints` raw, so
/// a stale post-revert checkpoint in a pivot that pruning hadn't reached yet was reported as
/// on-chain.
#[test]
fn contains_digest_treats_unpruned_checkpoints_as_stale_while_pruning_pending() {
    ExtBuilder.build_and_execute(|| {
        // Below `next_pivot`: already pruned (or the revert bucket itself), so trusted.
        let stable_height = CHECKPOINT_BUCKET_SIZE / 2;
        let stable_digest = H256::repeat_byte(1);
        // At or above `next_pivot`: still waiting to be pruned.
        let stale_height = 2 * CHECKPOINT_BUCKET_SIZE + 500;
        let stale_digest = H256::repeat_byte(2);
        Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, stable_height, stable_digest);
        Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, stale_height, stale_digest);

        assert!(Attestation::contains_digest(
            SUPPORTED_CHAIN_KEY,
            stable_digest,
            stable_height
        ));
        assert!(Attestation::contains_digest(
            SUPPORTED_CHAIN_KEY,
            stale_digest,
            stale_height
        ));

        // Simulate buckets left to prune by a `revert_to`.
        CheckpointPruningStates::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            CheckpointPruningState {
                stop_height: 5 * CHECKPOINT_BUCKET_SIZE,
                next_pivot: CHECKPOINT_BUCKET_SIZE,
            },
        );

        // Still physically present, but no longer trusted while pruning is pending.
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, stale_height),
            Some(stale_digest)
        );
        assert!(!Attestation::contains_digest(
            SUPPORTED_CHAIN_KEY,
            stale_digest,
            stale_height
        ));
        assert!(Attestation::contains_digest(
            SUPPORTED_CHAIN_KEY,
            stable_digest,
            stable_height
        ));

        CheckpointPruningStates::<Test>::remove(SUPPORTED_CHAIN_KEY);

        assert!(Attestation::contains_digest(
            SUPPORTED_CHAIN_KEY,
            stale_digest,
            stale_height
        ));
    })
}

/// Regression test: chain keys are never reused (they come from a monotonic counter), so an
/// attestation-cleanup cursor draining for one chain must not affect registering — or
/// immediately committing on — an unrelated one.
#[test]
fn register_chain_unaffected_by_unrelated_chain_attestation_cursor() {
    ExtBuilder.build_and_execute(|| {
        AttestationClearingCursors::<Test>::insert(SUPPORTED_CHAIN_KEY, Vec::from([0u8; 4]));

        assert_ok!(SupportedChains::register_chain(
            RuntimeOrigin::root(),
            SOURCE_CHAIN_ID + 1,
            "Other".to_string(),
            None,
            None,
            None,
            None,
            None,
            None,
            ChainEncodingVersion::V1,
            None,
        ));
        let new_chain_key =
            <<Test as Config>::SupportedChains as SupportedChainsProvider>::supported_chains()
                .into_iter()
                .find(|k| *k != SUPPORTED_CHAIN_KEY)
                .expect("second chain registered");

        assert!(AttestationClearingCursors::<Test>::get(new_chain_key).is_none());
        assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());

        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        register_and_attest(new_chain_key, &attestor);
        progress_to_block(5);

        let attestation =
            create_signed_attestation(vec![attestor.clone()], new_chain_key, 0, None, None);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation
        ));
    })
}

#[test]
fn unregister_attestor_still_works_after_removing_that_attestors_chain() {
    ExtBuilder.build_and_execute(|| {
        // Set up attestor
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        // Check that attestor 1 is present and active
        assert_eq!(
            Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor.attestor_id)
                .unwrap()
                .status,
            AttestorStatus::Waiting
        );

        // Remove supported chain
        assert_ok!(SupportedChains::remove_chain(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true
        ));

        // Check that attestor 1 is present but inactive
        assert_eq!(
            Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor.attestor_id)
                .unwrap()
                .status,
            AttestorStatus::Idle
        );

        assert_ok!(Attestation::unregister_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id
        ));

        assert_eq!(
            Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor.attestor_id),
            None
        );
    })
}

#[test]
fn batch_attestations_adding_one_on_duplicates_fails() {
    ExtBuilder.build_and_execute(|| {
        let attestor1 = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor1.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor1.attestor_id,
        ));

        // Toggle to active
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor1.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor1.public_key,
            attestor1.signature
        ));

        let attestor2 = Attestor::new(STASH_1, ATTESTOR_2);

        assert_ok!(Attestation::register_attestor(
            attestor2.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor2.attestor_id,
        ));

        // Toggle to active
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor2.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor2.public_key,
            attestor2.signature
        ));

        // We attested the previous block
        let attestation_block = System::block_number() - 1;

        progress_to_block(5);

        let attestation1 = create_signed_attestation(
            vec![attestor1.clone(), attestor2.clone()],
            SUPPORTED_CHAIN_KEY,
            0,
            None,
            None,
        );
        let attestation2 = create_signed_attestation(
            vec![attestor1.clone(), attestor2.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(attestation1.digest()),
            None,
        );

        assert_ok!(Attestation::commit_attestation(
            attestor1.attestor_origin.clone(),
            attestation1.clone()
        ));

        assert_ok!(Attestation::commit_attestation(
            attestor1.attestor_origin.clone(),
            attestation2.clone()
        ));

        // Checkpoint is created for the first attestation
        let checkpoint_digest =
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, attestation_block).unwrap();
        assert_eq!(checkpoint_digest, attestation1.digest());

        // Checkpoint buckets contains reference to checkpoint
        assert!(CheckpointBuckets::<Test>::contains_key((
            SUPPORTED_CHAIN_KEY,
            0,
            attestation_block
        )));

        let attestation3 = create_signed_attestation(
            vec![attestor1.clone(), attestor2.clone()],
            SUPPORTED_CHAIN_KEY,
            20,
            Some(attestation2.digest()),
            Some(construct_fragment(
                Some(attestation2.digest()),
                RangeInclusive::new(11, 19),
            )),
        );

        // Duplicate attestation1
        let result = Attestation::validate_attestation(attestation1.chain_key(), &attestation1);
        assert_err!(result, Error::<Test>::AttestationExists);

        // Duplicate attestation2
        let result = Attestation::validate_attestation(attestation2.chain_key(), &attestation2);
        assert_err!(result, Error::<Test>::AttestationExists);

        // Add a new attestation
        let result = Attestation::validate_attestation(attestation3.chain_key(), &attestation3);
        assert_ok!(result);
    });
}

#[test]
fn setting_attestation_chain_genesis_block_number_works() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number = 1000;

        assert_ok!(Attestation::set_attestation_chain_genesis_block_number(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            genesis_block_number
        ));

        let result = Attestation::attestation_chain_genesis_block_number(SUPPORTED_CHAIN_KEY);
        assert_eq!(result, genesis_block_number);
    });
}

#[test]
fn setting_attestation_chain_genesis_block_number_should_work_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number = 1000;

        assert_ok!(Attestation::set_attestation_chain_genesis_block_number(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            genesis_block_number
        ));

        let result = Attestation::attestation_chain_genesis_block_number(SUPPORTED_CHAIN_KEY);
        assert_eq!(result, genesis_block_number);
    });
}

#[test]
fn default_attestation_chain_genesis_block_number_works() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number =
            <Test as Config>::DefaultAttestationChainGenesisBlockNumber::get();

        let result = Attestation::attestation_chain_genesis_block_number(SUPPORTED_CHAIN_KEY);
        assert_eq!(result, genesis_block_number);
    });
}

#[test]
fn set_attestation_chain_genesis_block_number_should_fail_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number = 1000;

        assert_noop!(
            Attestation::set_attestation_chain_genesis_block_number(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                genesis_block_number
            ),
            BadOrigin
        );
    });
}

#[test]
fn set_attestation_chain_genesis_block_number_should_fail_when_chain_not_supported() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number = 1000;

        // Attempt to set genesis block number for an unsupported chain
        assert_noop!(
            Attestation::set_attestation_chain_genesis_block_number(
                RuntimeOrigin::root(),
                123123, // Unsupported chain key
                genesis_block_number
            ),
            Error::<Test>::ChainNotSupported
        );
    });
}

#[test]
fn set_attestation_chain_genesis_block_number_should_fail_when_attestations_exist() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number = 1000;
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        // Register attestor and make them active
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        // Set genesis block number first
        AttestationChainGenesisBlockNumber::<Test>::insert(SUPPORTED_CHAIN_KEY, 0);

        // Create and commit an attestation
        let attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin,
            attestation.clone()
        ));

        // Verify attestation exists
        assert!(Attestations::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            attestation.digest()
        ));

        // Attempt to set genesis block number when attestations exist
        assert_noop!(
            Attestation::set_attestation_chain_genesis_block_number(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                genesis_block_number
            ),
            Error::<Test>::AttestationsAlreadyExist
        );
    });
}

#[test]
fn set_attestation_chain_genesis_block_number_should_fail_when_checkpoints_exist() {
    ExtBuilder.build_and_execute(|| {
        let genesis_block_number = 1000;

        // Manually insert a checkpoint
        let checkpoint_digest = H256::from([1; 32]);
        let checkpoint_block_number = 100;
        Checkpoints::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            checkpoint_block_number,
            checkpoint_digest,
        );

        // Verify checkpoint exists
        assert!(Checkpoints::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            checkpoint_block_number
        ));

        // Attempt to set genesis block number when checkpoints exist
        assert_noop!(
            Attestation::set_attestation_chain_genesis_block_number(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                genesis_block_number
            ),
            Error::<Test>::AttestationsAlreadyExist
        );
    });
}

#[test]
fn commit_attestation_should_fail_when_genesis_block_number_is_not_correct() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        // Toggle to active
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);

        // Set genesis block number to a different value
        AttestationChainGenesisBlockNumber::<Test>::insert(SUPPORTED_CHAIN_KEY, 2000);

        // Attempt to commit the attestation
        assert_noop!(
            Attestation::commit_attestation(attestor.attestor_origin, attestation.clone()),
            Error::<Test>::InvalidAttestationPrevDigest
        );
    });
}

#[test]
fn commit_attestation_should_succeed_when_genesis_block_number_is_correct() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        // Toggle to active
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature
        ));

        progress_to_block(5);

        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10000,
            None,
            Some(ContinuityProof::default()),
        );

        // Set genesis block number to the correct value
        AttestationChainGenesisBlockNumber::<Test>::insert(SUPPORTED_CHAIN_KEY, 10000);

        // Attempt to commit the attestation
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin,
            attestation.clone()
        ));
    });
}

#[cfg(test)]
mod set_election_policy {
    use super::*;

    #[test]
    fn set_election_policy_should_error_when_not_signed() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::set_election_policy(
                    RuntimeOrigin::none(),
                    SUPPORTED_CHAIN_KEY,
                    AttestorElectionPolicy::DeniedToAll
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn set_election_policy_should_error_when_not_signed_by_operator_nor_root() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::set_election_policy(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    AttestorElectionPolicy::DeniedToAll
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn set_election_policy_should_update_storage_and_emit_event() {
        ExtBuilder.build_and_execute(|| {
            let initial_policy = Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY);
            assert_eq!(initial_policy, AttestorElectionPolicy::OpenToAny);

            assert_ok!(Attestation::set_election_policy(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                AttestorElectionPolicy::DeniedToAll
            ));

            let updated_policy = Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY);
            assert_eq!(updated_policy, AttestorElectionPolicy::DeniedToAll);

            System::assert_last_event(
                crate::Event::ChangedElectionPolicy(
                    SUPPORTED_CHAIN_KEY,
                    AttestorElectionPolicy::DeniedToAll,
                )
                .into(),
            );
        })
    }

    #[test]
    fn set_election_policy_should_succed_when_signed_by_operator() {
        ExtBuilder.build_and_execute(|| {
            let initial_policy = Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY);
            assert_eq!(initial_policy, AttestorElectionPolicy::OpenToAny);

            assert_ok!(Attestation::set_election_policy(
                RuntimeOrigin::signed(ALICE),
                SUPPORTED_CHAIN_KEY,
                AttestorElectionPolicy::DeniedToAll
            ));

            let updated_policy = Attestation::chain_election_policy(SUPPORTED_CHAIN_KEY);
            assert_eq!(updated_policy, AttestorElectionPolicy::DeniedToAll);

            System::assert_last_event(
                crate::Event::ChangedElectionPolicy(
                    SUPPORTED_CHAIN_KEY,
                    AttestorElectionPolicy::DeniedToAll,
                )
                .into(),
            );
        })
    }
}

#[cfg(test)]
mod authorize_attestor {
    use super::*;

    #[test]
    fn authorize_attestor_should_error_when_not_signed() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::authorize_attestor(
                    RuntimeOrigin::none(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn authorize_attestor_should_error_when_not_signed_by_operator_nor_root() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::authorize_attestor(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn authorize_attestor_should_error_when_chain_is_not_supported() {
        ExtBuilder.build_and_execute(|| {
            let unsupported_chain_key = 999;
            assert_noop!(
                Attestation::authorize_attestor(
                    RuntimeOrigin::root(),
                    unsupported_chain_key,
                    ATTESTOR_1
                ),
                Error::<Test>::ChainNotSupported
            );
        })
    }

    #[test]
    fn authorize_attestor_should_succeed_before_attestor_is_registered() {
        ExtBuilder.build_and_execute(|| {
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
            assert!(AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
        })
    }

    #[test]
    fn authorize_attestor_should_error_when_attestor_already_authorized() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Authorize the attestor
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Try to authorize the same attestor again - should fail
            assert_noop!(
                Attestation::authorize_attestor(
                    RuntimeOrigin::root(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1
                ),
                Error::<Test>::AttestorAlreadyAuthorized
            );
        })
    }

    #[test]
    fn authorize_attestor_should_update_storage_and_emit_event() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Check that attestor is not yet authorized
            assert!(!AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Authorize the attestor
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that attestor is now authorized
            assert!(AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that the event was emitted
            System::assert_last_event(
                crate::Event::AuthorizedAttestorAdded(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }

    #[test]
    fn authorize_attestor_should_succeed_when_signed_by_operator() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Authorize the attestor with Alice's signature
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::signed(ALICE),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that attestor is now authorized
            assert!(AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that the event was emitted
            System::assert_last_event(
                crate::Event::AuthorizedAttestorAdded(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }
}

#[cfg(test)]
mod removed_authorized_attestor {
    use super::*;

    fn force_election() {
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
    }

    fn authorize_only(attestor_id: AccountId) {
        assert_ok!(Attestation::set_election_policy(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            AttestorElectionPolicy::AuthorizedOnly
        ));
        assert_ok!(Attestation::authorize_attestor(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            attestor_id
        ));
    }

    fn remove_authorization(attestor_id: AccountId) {
        assert_ok!(Attestation::remove_authorized_attestor(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            attestor_id
        ));
    }

    #[test]
    fn removing_authorization_chills_a_waiting_attestor_under_authorized_only() {
        ExtBuilder.build_and_execute(|| {
            authorize_only(ATTESTOR_1);
            register_and_attest(SUPPORTED_CHAIN_KEY, &Attestor::new(STASH_1, ATTESTOR_1));
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Waiting)
            );

            remove_authorization(ATTESTOR_1);

            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Idle)
            );
            System::assert_has_event(
                crate::Event::AttestorChilled(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }

    #[test]
    fn removing_authorization_chills_an_active_attestor_at_the_next_election() {
        ExtBuilder.build_and_execute(|| {
            authorize_only(ATTESTOR_1);
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);
            progress_to_block(5);
            assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));

            remove_authorization(ATTESTOR_1);
            // The committee only changes at an election.
            assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Leaving)
            );

            force_election();

            assert!(!Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Idle)
            );
            System::assert_has_event(
                crate::Event::AttestorChilled(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );

            // Attesting again does not bring it back.
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature
            ));
            force_election();
            assert!(!Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Waiting)
            );
        })
    }

    #[test]
    fn removing_authorization_keeps_a_sitting_attestor_under_open_to_any() {
        ExtBuilder.build_and_execute(|| {
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
            register_and_attest(SUPPORTED_CHAIN_KEY, &Attestor::new(STASH_1, ATTESTOR_1));
            progress_to_block(5);
            assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));

            remove_authorization(ATTESTOR_1);
            force_election();

            assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
        })
    }

    #[test]
    fn removing_authorization_leaves_an_idle_attestor_alone() {
        ExtBuilder.build_and_execute(|| {
            authorize_only(ATTESTOR_1);
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            remove_authorization(ATTESTOR_1);

            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Idle)
            );
            assert!(!System::events().iter().any(|record| matches!(
                &record.event,
                RuntimeEvent::Attestation(crate::Event::AttestorChilled(..))
            )));
        })
    }

    #[test]
    fn switching_to_authorized_only_leaves_sitting_attestors_alone() {
        ExtBuilder.build_and_execute(|| {
            register_and_attest(SUPPORTED_CHAIN_KEY, &Attestor::new(STASH_1, ATTESTOR_1));
            register_and_attest(SUPPORTED_CHAIN_KEY, &Attestor::new(STASH_2, ATTESTOR_2));
            progress_to_block(5);

            authorize_only(ATTESTOR_2);
            force_election();

            assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_1));
            assert!(Attestation::is_attestor(SUPPORTED_CHAIN_KEY, &ATTESTOR_2));
        })
    }

    #[test]
    fn removed_authorized_attestor_should_error_when_not_signed() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::remove_authorized_attestor(
                    RuntimeOrigin::none(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn removed_authorized_attestor_should_error_when_not_signed_by_operator_nor_root() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::remove_authorized_attestor(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn removed_authorized_attestor_should_error_when_attestor_not_authorized() {
        ExtBuilder.build_and_execute(|| {
            // Try to remove authorization for an attestor that was never authorized
            assert_noop!(
                Attestation::remove_authorized_attestor(
                    RuntimeOrigin::root(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1
                ),
                Error::<Test>::AttestorNotAuthorized
            );
        })
    }

    #[test]
    fn removed_authorized_attestor_should_update_storage_and_emit_event() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Then authorize the attestor
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that attestor is authorized
            assert!(AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Remove the authorization
            assert_ok!(Attestation::remove_authorized_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that attestor is no longer authorized
            assert!(!AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that the event was emitted
            System::assert_last_event(
                crate::Event::AuthorizedAttestorRemoved(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }

    #[test]
    fn remove_authorized_attestor_should_succeed_when_signed_by_operator() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Then authorize the attestor
            assert_ok!(Attestation::authorize_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Remove the authorization with Alice's signature
            assert_ok!(Attestation::remove_authorized_attestor(
                RuntimeOrigin::signed(ALICE),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that attestor is no longer authorized
            assert!(!AuthorizedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));

            // Check that the event was emitted
            System::assert_last_event(
                crate::Event::AuthorizedAttestorRemoved(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }
}

#[cfg(test)]
mod kick_active_attestor {
    use super::*;

    #[test]
    fn kick_active_attestor_should_error_when_not_signed() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::kick_active_attestor(
                    RuntimeOrigin::none(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1,
                    false
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn kick_active_attestor_should_error_when_not_signed_by_operator_nor_root() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::kick_active_attestor(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1,
                    false
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn kick_active_attestor_should_error_when_address_is_not_attestor() {
        ExtBuilder.build_and_execute(|| {
            // Try to kick an attestor that doesn't exist
            assert_noop!(
                Attestation::kick_active_attestor(
                    RuntimeOrigin::root(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1,
                    false
                ),
                Error::<Test>::AddressNotAttestor
            );
        })
    }

    #[test]
    fn kick_active_attestor_should_chill_attestor() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Activate the attestor
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature
            ));

            progress_to_block(5);

            // Check that attestor is active
            let attestor_info = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
            assert_eq!(attestor_info.status, AttestorStatus::Active);

            assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

            // Kick the active attestor
            assert_ok!(Attestation::kick_active_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1,
                false
            ));

            // Check that attestor is now chilled
            let attestor_info = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
            assert_eq!(attestor_info.status, AttestorStatus::Idle);

            assert!(!ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_1));

            // Check that the chilled event was emitted
            System::assert_has_event(
                crate::Event::AttestorChilled(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }

    #[test]
    fn kick_active_attestor_should_unregister_attestor_when_flag_is_set() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Activate the attestor
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature
            ));

            progress_to_block(5);

            // Check that attestor is active
            let attestor_info = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
            assert_eq!(attestor_info.status, AttestorStatus::Active);

            // Kick the active attestor with unregister flag set to true
            assert_ok!(Attestation::kick_active_attestor(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1,
                true
            ));

            // Check that attestor is no longer registered
            assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_none());

            // Check that the unregistered event was emitted
            System::assert_has_event(
                crate::Event::AttestorUnregistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }

    #[test]
    fn kick_active_attestor_should_succeed_when_signed_by_operator() {
        ExtBuilder.build_and_execute(|| {
            // First, register an attestor
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            // Activate the attestor
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature
            ));

            progress_to_block(5);

            // Kick the active attestor with Alice's signature
            assert_ok!(Attestation::kick_active_attestor(
                RuntimeOrigin::signed(ALICE),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1,
                false
            ));

            // Check that attestor is now chilled
            let attestor_info = Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).unwrap();
            assert_eq!(attestor_info.status, AttestorStatus::Idle);

            // Check that the chilled event was emitted
            System::assert_has_event(
                crate::Event::AttestorChilled(SUPPORTED_CHAIN_KEY, ATTESTOR_1).into(),
            );
        })
    }

    fn kick(attestor_id: AccountId, unregister: bool) {
        assert_ok!(Attestation::kick_active_attestor(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            attestor_id,
            unregister
        ));
    }

    fn set_era(era: u32) {
        pallet_staking::CurrentEra::<Test>::put(era);
    }

    #[test]
    fn kicked_controller_cannot_attest_until_the_cooldown_ends() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);
            progress_to_block(5);

            kick(ATTESTOR_1, false);
            let until = current_era() + BondingDuration::get();
            assert_eq!(
                KickedAttestors::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
                Some(until)
            );

            let attest = || {
                Attestation::attest(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    attestor.public_key,
                    attestor.signature,
                )
            };
            assert_noop!(attest(), Error::<Test>::AttestorKicked);

            set_era(until - 1);
            assert_noop!(attest(), Error::<Test>::AttestorKicked);

            set_era(until);
            assert_ok!(attest());
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_1),
                Some(AttestorStatus::Waiting)
            );
            assert!(!KickedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
        })
    }

    #[test]
    fn kicked_and_unregistered_controller_cannot_register_again_until_the_cooldown_ends() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);
            progress_to_block(5);

            kick(ATTESTOR_1, true);
            assert!(Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_1).is_none());
            let until = current_era() + BondingDuration::get();

            let register = || {
                Attestation::register_attestor(
                    attestor.stash.clone(),
                    SUPPORTED_CHAIN_KEY,
                    ATTESTOR_1,
                )
            };
            assert_noop!(register(), Error::<Test>::AttestorKicked);

            set_era(until - 1);
            assert_noop!(register(), Error::<Test>::AttestorKicked);

            set_era(until);
            assert_ok!(register());
            assert!(!KickedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
        })
    }

    #[test]
    fn kick_cooldown_only_holds_out_the_kicked_controller() {
        ExtBuilder.build_and_execute(|| {
            let kicked = Attestor::new(STASH_1, ATTESTOR_1);
            let sibling = Attestor::new(STASH_1, ATTESTOR_2);
            register_and_attest(SUPPORTED_CHAIN_KEY, &kicked);
            progress_to_block(5);

            kick(ATTESTOR_1, true);

            assert_ok!(Attestation::register_attestor(
                sibling.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_2,
            ));
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(ATTESTOR_2),
                SUPPORTED_CHAIN_KEY,
                sibling.public_key,
                sibling.signature
            ));
        })
    }

    #[test]
    fn kicking_an_idle_or_waiting_attestor_also_starts_the_cooldown() {
        ExtBuilder.build_and_execute(|| {
            let idle = Attestor::new(STASH_1, ATTESTOR_1);
            let waiting = Attestor::new(STASH_2, ATTESTOR_2);
            assert_ok!(Attestation::register_attestor(
                idle.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
            register_and_attest(SUPPORTED_CHAIN_KEY, &waiting);
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_2),
                Some(AttestorStatus::Waiting)
            );

            kick(ATTESTOR_1, false);
            kick(ATTESTOR_2, false);

            let until = current_era() + BondingDuration::get();
            for id in [ATTESTOR_1, ATTESTOR_2] {
                assert_eq!(
                    KickedAttestors::<Test>::get(SUPPORTED_CHAIN_KEY, id),
                    Some(until)
                );
            }
            assert_eq!(
                Attestation::attestor_status(SUPPORTED_CHAIN_KEY, &ATTESTOR_2),
                Some(AttestorStatus::Idle)
            );
        })
    }

    #[test]
    fn an_elapsed_cooldown_row_survives_a_failing_attempt() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            let other = Attestor::new(STASH_2, ATTESTOR_2);
            register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);
            kick(ATTESTOR_1, false);
            let until = current_era() + BondingDuration::get();
            set_era(until);

            // A proof minted for another controller fails after the cooldown check.
            assert_noop!(
                Attestation::attest(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    attestor.public_key,
                    other.signature
                ),
                Error::<Test>::InvalidProofOfPossession
            );
            assert_eq!(
                KickedAttestors::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
                Some(until)
            );
        })
    }

    #[test]
    fn kick_on_a_removed_chain_leaves_no_cooldown_row() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);
            progress_to_block(5);
            assert_ok!(SupportedChains::remove_chain(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false
            ));

            kick(ATTESTOR_1, false);

            assert!(!KickedAttestors::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_1
            ));
        })
    }
}

#[cfg(test)]
mod revert_to {
    use super::*;

    #[test]
    fn revert_to_should_appropriately_remove_storage_entries_and_emit_event() {
        ExtBuilder.build_and_execute(|| {
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();

            let revert_height: u64 = 1_500;
            let pivot = Pallet::<Test>::compute_block_index_for(revert_height);
            let checkpoint_interval =
                AttestationCheckpointInterval::<Test>::get(SUPPORTED_CHAIN_KEY);
            let retention_duration = AttestationRetentionDuration::<Test>::get(SUPPORTED_CHAIN_KEY);

            let attestor = Attestor::new(STASH_1, ATTESTOR_1);

            // We model the following for attestations:
            // 1. 2 checkpoints - 1 of attestations in checkpointing queue
            // 2. Retention duration of attestations in removal queue
            let attestations_to_remove = (checkpoint_interval * 2 - 1 + retention_duration) as u64;

            for i in 0..(attestations_to_remove) {
                let a = create_signed_attestation(
                    Vec::from([attestor.clone()]),
                    SUPPORTED_CHAIN_KEY,
                    i * 10, // We don't need attestations to be at realistic heights
                    None,
                    None,
                );

                Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a.clone());

                // mimic checkpointing queue with 2 checkpoints - 1 worth of entries
                if i < (attestations_to_remove - retention_duration as u64) {
                    CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |q| {
                        q.push_back(a.digest())
                    });
                }

                // mimic removal queue
                if i >= (attestations_to_remove - retention_duration as u64) {
                    AttestationRemovalQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |q| {
                        q.push_back(a.digest())
                    });
                }

                // Set LastDigest
                if i == (attestations_to_remove) - 1 {
                    LastDigest::<Test>::insert(
                        SUPPORTED_CHAIN_KEY,
                        (a.header_number(), a.digest()),
                    );
                }
            }

            // Ensure revert target checkpoint exists
            let revert_digest =
                H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                revert_height,
                revert_digest,
            );

            // Also set a LastCheckpoint so that pruning state can be properly established within `revert_to`
            let last_height = revert_height + CHECKPOINT_BUCKET_SIZE;
            let last_digest = H256::from(&sp_io::hashing::blake2_256(
                &(revert_height + CHECKPOINT_BUCKET_SIZE).to_be_bytes(),
            ));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                last_height,
                last_digest,
            );
            LastCheckpoint::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                AttestationCheckpoint {
                    block_number: last_height,
                    digest: last_digest,
                },
            );

            // Inserting several checkpoints in the same bucket as our revert checkpoint at greater heights.
            // These should all be removed.
            let max_in_bucket_above: u64 = pivot + CHECKPOINT_BUCKET_SIZE - 1;
            for height in (revert_height + 1)..=max_in_bucket_above {
                let digest = H256::from(&sp_io::hashing::blake2_256(&height.to_be_bytes()));
                insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, height, digest);
            }

            assert_eq!(
                CheckpointBuckets::<Test>::iter_key_prefix((SUPPORTED_CHAIN_KEY, pivot)).count()
                    as u64,
                1 + max_in_bucket_above - revert_height
            );

            // Total checkpoint count for chain. Should include LastCheckpoint, which isn't in the same bucket as the others
            assert_eq!(
                Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64,
                2 + max_in_bucket_above - revert_height
            );

            // all attestations inserted
            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64,
                attestations_to_remove
            );

            // queues filled as intended
            assert_eq!(
                CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).len() as u32,
                checkpoint_interval * 2 - 1
            );
            assert_eq!(
                AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY).len() as u32,
                retention_duration
            );
            // Last checkpoint set
            assert_eq!(
                LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
                Some(AttestationCheckpoint {
                    block_number: revert_height + CHECKPOINT_BUCKET_SIZE,
                    digest: last_digest,
                })
            );

            // Initiate reversion
            assert_ok!(Attestation::revert_to(
                root_origin,
                SUPPORTED_CHAIN_KEY,
                revert_height
            ));

            // Assert checkpoints total = 2 (one from outside bucket + revert_checkpoint)
            assert_eq!(
                Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64,
                2
            );
            // Assert that revert bucket now only contains revert checkpoint
            assert_eq!(
                CheckpointBuckets::<Test>::iter_key_prefix((SUPPORTED_CHAIN_KEY, pivot)).count()
                    as u64,
                1
            );
            // Assert attestations are cleared
            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64,
                0
            );
            // Assert queues are cleared
            assert_eq!(
                CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).len() as u32,
                0
            );
            assert_eq!(
                AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY).len() as u32,
                0
            );
            // Assert LastCheckpoint changed
            assert_eq!(
                LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
                Some(AttestationCheckpoint {
                    block_number: revert_height,
                    digest: revert_digest,
                })
            );
            // Assert LastDigest changed
            assert_eq!(
                LastDigest::<Test>::get(SUPPORTED_CHAIN_KEY),
                Some((revert_height, revert_digest))
            );
            // Assert CheckpointPruningState set to start of next bucket with stop height LastCheckpoint_prior
            assert_eq!(
                CheckpointPruningStates::<Test>::get(SUPPORTED_CHAIN_KEY),
                Some(CheckpointPruningState {
                    stop_height: last_height,
                    next_pivot: pivot.saturating_add(CHECKPOINT_BUCKET_SIZE)
                })
            );

            // Check that revert event was emitted
            System::assert_has_event(
                crate::Event::RevertedAttestationChainTo {
                    chain_key: SUPPORTED_CHAIN_KEY,
                    checkpoint_height: revert_height,
                    checkpoint_digest: revert_digest,
                }
                .into(),
            );
        })
    }

    /// Regression test for ATTESTOR-V2-009: after a revert the finalized anchor is *checkpoint*
    /// backed — `last_digest()` names a digest that has no `Attestations` entry, because
    /// `do_revert_to` clears every stored attestation and repoints `LastDigest` at the surviving
    /// checkpoint.
    ///
    /// The attestor resumes from that anchor directly (`startup::fetch_start_point`) and must
    /// **not** resolve it through `Attestations`. It used to, which made this perfectly valid
    /// state look impossible: startup failed deterministically on every boot, so a supervisor
    /// crash-looped the whole fleet after an emergency revert until an operator intervened.
    /// If this invariant ever changes, that startup path needs review.
    #[test]
    fn revert_to_leaves_a_checkpoint_backed_anchor_with_no_attestation_entry() {
        ExtBuilder.build_and_execute(|| {
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();
            let revert_height: u64 = 1_500;
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);

            // A few stored attestations, with `LastDigest` pointing at the newest — the ordinary
            // attestation-backed anchor as it looks before a revert.
            let mut newest = None;
            for i in 0..3u64 {
                let a = create_signed_attestation(
                    Vec::from([attestor.clone()]),
                    SUPPORTED_CHAIN_KEY,
                    i * 10,
                    None,
                    None,
                );
                Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a.clone());
                CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |q| {
                    q.push_back(a.digest())
                });
                newest = Some(a);
            }
            let newest = newest.expect("seeded three attestations");
            LastDigest::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                (newest.header_number(), newest.digest()),
            );

            // Revert target, plus a `LastCheckpoint` so `do_revert_to` can establish pruning state.
            let revert_digest =
                H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                revert_height,
                revert_digest,
            );
            let last_height = revert_height + CHECKPOINT_BUCKET_SIZE;
            let last_cp_digest =
                H256::from(&sp_io::hashing::blake2_256(&last_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                last_height,
                last_cp_digest,
            );
            LastCheckpoint::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                AttestationCheckpoint {
                    block_number: last_height,
                    digest: last_cp_digest,
                },
            );

            // Before the revert the anchor resolves through `Attestations`, as startup assumed.
            assert_eq!(
                Pallet::<Test>::last_digest(SUPPORTED_CHAIN_KEY),
                Some(newest.digest())
            );
            assert!(Attestations::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                newest.digest()
            ));

            assert_ok!(Attestation::revert_to(
                root_origin,
                SUPPORTED_CHAIN_KEY,
                revert_height
            ));

            // The anchor now names the revert checkpoint...
            assert_eq!(
                LastDigest::<Test>::get(SUPPORTED_CHAIN_KEY),
                Some((revert_height, revert_digest))
            );
            assert_eq!(
                Pallet::<Test>::last_digest(SUPPORTED_CHAIN_KEY),
                Some(revert_digest)
            );
            // ...and every attestation is gone, so that anchor is deliberately NOT resolvable
            // through `Attestations`. This is the state that used to break attestor startup.
            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                0
            );
            assert!(!Attestations::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                revert_digest
            ));
        })
    }

    /// Regression test: during the narrow checkpoint-cycle window the chain can briefly retain
    /// `2 * checkpoint_interval + retention_duration` attestations (one more checkpoint's worth
    /// than steady state). `do_revert_to` must clear that peak in one go — with the previous
    /// bound of `2 * checkpoint_interval - 1 + retention_duration`, `clear_prefix` left a cursor
    /// and the transactional revert aborted with `TooManyAttestations`, delaying emergency reorg
    /// recovery exactly when it was needed.
    #[test]
    fn revert_to_succeeds_at_peak_attestation_count() {
        ExtBuilder.build_and_execute(|| {
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();

            let revert_height: u64 = 1_500;
            let checkpoint_interval =
                AttestationCheckpointInterval::<Test>::get(SUPPORTED_CHAIN_KEY);
            let retention_duration = AttestationRetentionDuration::<Test>::get(SUPPORTED_CHAIN_KEY);

            let attestor = Attestor::new(STASH_1, ATTESTOR_1);

            // Peak state: two full checkpoints' worth still queued plus the retention window.
            let peak_attestations = (checkpoint_interval * 2 + retention_duration) as u64;

            for i in 0..peak_attestations {
                let a = create_signed_attestation(
                    Vec::from([attestor.clone()]),
                    SUPPORTED_CHAIN_KEY,
                    i * 10,
                    None,
                    None,
                );
                Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a.clone());
                if i == peak_attestations - 1 {
                    LastDigest::<Test>::insert(
                        SUPPORTED_CHAIN_KEY,
                        (a.header_number(), a.digest()),
                    );
                }
            }
            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64,
                peak_attestations
            );

            // Revert target checkpoint + a LastCheckpoint so pruning state can be established.
            let revert_digest =
                H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                revert_height,
                revert_digest,
            );
            let last_height = revert_height + CHECKPOINT_BUCKET_SIZE;
            let last_digest = H256::from(&sp_io::hashing::blake2_256(&last_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                last_height,
                last_digest,
            );
            LastCheckpoint::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                AttestationCheckpoint {
                    block_number: last_height,
                    digest: last_digest,
                },
            );

            // The peak-state clear must complete: no TooManyAttestations abort.
            assert_ok!(Attestation::revert_to(
                root_origin,
                SUPPORTED_CHAIN_KEY,
                revert_height
            ));
            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count() as u64,
                0
            );
        })
    }

    #[test]
    fn revert_to_should_fail_for_invalid_revert_height() {
        ExtBuilder.build_and_execute(|| {
            let revert_height: u64 = 1_500;
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();

            assert_noop!(
                Attestation::revert_to(root_origin, SUPPORTED_CHAIN_KEY, revert_height),
                Error::<Test>::NoSuchCheckpoint
            );
        })
    }

    #[test]
    fn revert_to_should_fail_if_no_last_checkpoint_set() {
        ExtBuilder.build_and_execute(|| {
            let revert_height: u64 = 1_500;
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();

            // Need to avoid NoSuchCheckpoint error
            let revert_digest =
                H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
            Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, revert_height, revert_digest);

            assert_noop!(
                Attestation::revert_to(root_origin, SUPPORTED_CHAIN_KEY, revert_height),
                Error::<Test>::LastCheckpointNotSet
            );
        })
    }

    /// Regression test: a leftover `clear_prefix` cursor used to abort the whole
    /// `#[transactional]` revert with `TooManyAttestations`, permanently blocking emergency
    /// reorg recovery on retry. The checkpoint anchor update now always succeeds and any
    /// leftover attestation rows drain over the following blocks instead.
    #[test]
    fn revert_to_defers_excess_attestations_to_an_on_initialize_cursor() {
        let attestation_count = MAX_ATTESTATIONS_CLEARED_PER_BLOCK * 2 + 10;
        let mut test_ext = ExtBuilder.build();
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let revert_height: u64 = 1_500;

        test_ext
            .then_run(|| {
                for i in 0..attestation_count as u64 {
                    let a = create_signed_attestation(
                        Vec::from([attestor.clone()]),
                        SUPPORTED_CHAIN_KEY,
                        i * 10, // We don't need attestations to be at realistic heights
                        None,
                        None,
                    );
                    Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a.clone());
                }
                System::set_block_number(1);
                Timestamp::set_timestamp(1);

                assert_eq!(
                    Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    attestation_count as usize
                );
            })
            .then_run(|| {
                // Revert target checkpoint + a LastCheckpoint so pruning state can be established.
                let revert_digest =
                    H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
                insert_checkpoint_and_bucket_entry::<Test>(
                    SUPPORTED_CHAIN_KEY,
                    revert_height,
                    revert_digest,
                );
                let last_height = revert_height + CHECKPOINT_BUCKET_SIZE;
                let last_digest =
                    H256::from(&sp_io::hashing::blake2_256(&last_height.to_be_bytes()));
                insert_checkpoint_and_bucket_entry::<Test>(
                    SUPPORTED_CHAIN_KEY,
                    last_height,
                    last_digest,
                );
                LastCheckpoint::<Test>::insert(
                    SUPPORTED_CHAIN_KEY,
                    AttestationCheckpoint {
                        block_number: last_height,
                        digest: last_digest,
                    },
                );

                let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();
                assert_ok!(Attestation::revert_to(
                    root_origin,
                    SUPPORTED_CHAIN_KEY,
                    revert_height
                ));

                // Only the first fixed batch cleared synchronously ...
                assert_eq!(
                    Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    attestation_count as usize - MAX_ATTESTATIONS_CLEARED_PER_BLOCK as usize
                );
                // ... and the anchor updated regardless of the leftover attestations.
                assert_eq!(
                    LastDigest::<Test>::get(SUPPORTED_CHAIN_KEY),
                    Some((revert_height, revert_digest))
                );
                assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());
            })
            .then_run(|| {
                progress_to_block(2);

                assert_eq!(
                    Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    10
                );
                assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());
            })
            .run(|| {
                progress_to_block(3);

                assert_eq!(
                    Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    0
                );
                assert_eq!(
                    AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY),
                    None
                );
            })
    }

    #[test]
    fn revert_to_should_fail_if_there_is_an_ongoing_reversion() {
        ExtBuilder.build_and_execute(|| {
            let revert_height: u64 = 1_500;
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();

            // Ensure revert target checkpoint exists
            let revert_digest =
                H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                revert_height,
                revert_digest,
            );

            // Also set a LastCheckpoint so that pruning state can be properly established within `revert_to`
            let last_height = revert_height + CHECKPOINT_BUCKET_SIZE;
            let last_digest = H256::from(&sp_io::hashing::blake2_256(
                &(revert_height + CHECKPOINT_BUCKET_SIZE).to_be_bytes(),
            ));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                last_height,
                last_digest,
            );
            LastCheckpoint::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                AttestationCheckpoint {
                    block_number: last_height,
                    digest: last_digest,
                },
            );

            // Initiate first reversion
            assert_ok!(Attestation::revert_to(
                root_origin.clone(),
                SUPPORTED_CHAIN_KEY,
                revert_height
            ));

            // Try second reversion while checkpoints not done clearing from first
            assert_noop!(
                Attestation::revert_to(root_origin, SUPPORTED_CHAIN_KEY, revert_height),
                Error::<Test>::TriedToRevertDuringOngoingReversion
            );
        });
    }

    /// `CheckpointPruningStates` and `AttestationClearingCursors` drain independently, so a
    /// second `revert_to` must stay blocked as long as *either* is still active — not just
    /// `CheckpointPruningStates`.
    #[test]
    fn revert_to_should_fail_if_attestation_cursor_still_draining_even_after_checkpoint_pruning_finished(
    ) {
        // Two rounds of clearing (the synchronous batch plus one `on_initialize` batch) still
        // leaves a cursor, since a backlog that fits in two batches would finish after one.
        let attestation_count = MAX_ATTESTATIONS_CLEARED_PER_BLOCK * 2 + 10;
        let mut test_ext = ExtBuilder.build();
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // Revert straight to the last checkpoint: nothing sits above it, so bucket pruning has
        // no work to do and `CheckpointPruningStates` clears on the very next block.
        let revert_height: u64 = 1_500;

        test_ext
            .then_run(|| {
                for i in 0..attestation_count as u64 {
                    let a = create_signed_attestation(
                        Vec::from([attestor.clone()]),
                        SUPPORTED_CHAIN_KEY,
                        i * 10,
                        None,
                        None,
                    );
                    Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a.clone());
                }

                let revert_digest =
                    H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
                insert_checkpoint_and_bucket_entry::<Test>(
                    SUPPORTED_CHAIN_KEY,
                    revert_height,
                    revert_digest,
                );
                LastCheckpoint::<Test>::insert(
                    SUPPORTED_CHAIN_KEY,
                    AttestationCheckpoint {
                        block_number: revert_height,
                        digest: revert_digest,
                    },
                );
                System::set_block_number(1);
                Timestamp::set_timestamp(1);
            })
            .then_run(|| {
                let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();
                assert_ok!(Attestation::revert_to(
                    root_origin,
                    SUPPORTED_CHAIN_KEY,
                    revert_height
                ));
                assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());
            })
            .run(|| {
                progress_to_block(2);

                // Checkpoint pruning had nothing above the revert height to do, so it's done ...
                assert_eq!(
                    CheckpointPruningStates::<Test>::get(SUPPORTED_CHAIN_KEY),
                    None
                );
                // ... but the attestation backlog needed a second batch and is still draining.
                assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());

                let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();
                assert_noop!(
                    Attestation::revert_to(root_origin, SUPPORTED_CHAIN_KEY, revert_height),
                    Error::<Test>::TriedToRevertDuringOngoingReversion
                );
            })
    }

    #[test]
    fn revert_to_should_fail_if_chain_is_unsupported() {
        ExtBuilder.build_and_execute(|| {
            let root_origin = <Test as frame_system::Config>::RuntimeOrigin::root();
            let revert_height: u64 = 1_500;
            // Initiate reversion
            assert_noop!(
                Attestation::revert_to(
                    root_origin,
                    1000, // Unsupported chain key
                    revert_height
                ),
                Error::<Test>::ChainNotSupported
            );
        });
    }

    #[test]
    fn revert_to_should_fail_if_unsigned() {
        ExtBuilder.build_and_execute(|| {
            let revert_height: u64 = 1_500;
            // Initiate reversion
            assert_noop!(
                Attestation::revert_to(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, revert_height),
                BadOrigin
            );
        });
    }

    #[test]
    fn revert_to_should_fail_if_origin_is_not_root_or_operator() {
        ExtBuilder.build_and_execute(|| {
            let revert_height: u64 = 1_500;
            // Initiate reversion
            assert_noop!(
                Attestation::revert_to(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    revert_height
                ),
                BadOrigin
            );
        });
    }

    #[test]
    fn revert_to_should_succeed_with_operator_origin() {
        ExtBuilder.build_and_execute(|| {
            let revert_height: u64 = 1_500;

            // Ensure revert target checkpoint exists
            let revert_digest =
                H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                revert_height,
                revert_digest,
            );

            // Also set a LastCheckpoint so that pruning state can be properly established within `revert_to`
            let last_height = revert_height + CHECKPOINT_BUCKET_SIZE;
            let last_digest = H256::from(&sp_io::hashing::blake2_256(
                &(revert_height + CHECKPOINT_BUCKET_SIZE).to_be_bytes(),
            ));
            insert_checkpoint_and_bucket_entry::<Test>(
                SUPPORTED_CHAIN_KEY,
                last_height,
                last_digest,
            );
            LastCheckpoint::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                AttestationCheckpoint {
                    block_number: last_height,
                    digest: last_digest,
                },
            );

            // Initiate reversion
            assert_ok!(Attestation::revert_to(
                RuntimeOrigin::signed(ALICE),
                SUPPORTED_CHAIN_KEY,
                revert_height
            ));
        });
    }

    #[test]
    fn revert_to_triggers_multi_block_checkpoint_removal_via_on_initialize() {
        let revert_height: u64 = 0;
        let added_checkpoints = MAX_CHECKPOINTS_CLEARED_PER_BLOCK * 2 + 10;
        let mut test_ext = ExtBuilder.build();
        test_ext
            .then_run(|| {
                // Ensure revert target checkpoint exists
                let revert_digest =
                    H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
                insert_checkpoint_and_bucket_entry::<Test>(
                    SUPPORTED_CHAIN_KEY,
                    revert_height,
                    revert_digest,
                );

                // We don't want the other checkpoints to be removed in our initial `revert_to` call
                // So we need them in different buckets than our revert checkpoint.
                let start_height = revert_height + CHECKPOINT_BUCKET_SIZE;

                for i in 0..added_checkpoints {
                    let checkpoint_digest = H256::from(&sp_io::hashing::blake2_256(&[i]));
                    let checkpoint = AttestationCheckpoint {
                        block_number: start_height + (i as u64) * 100, // Mimic gap between checkpoint blocks
                        digest: checkpoint_digest,
                    };
                    insert_checkpoint_and_bucket_entry::<Test>(
                        SUPPORTED_CHAIN_KEY,
                        checkpoint.block_number,
                        checkpoint.digest,
                    );

                    if i == added_checkpoints - 1 {
                        LastCheckpoint::<Test>::insert(SUPPORTED_CHAIN_KEY, checkpoint);
                    }
                }
                System::set_block_number(1);
                Timestamp::set_timestamp(1);

                assert_eq!(
                    Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize * 2 + 11
                );
                assert_eq!(
                    CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                    MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize * 2 + 11
                )
            })
            .then_run(|| {
                // Initiate reversion
                assert_ok!(Attestation::revert_to(
                    RuntimeOrigin::root(),
                    SUPPORTED_CHAIN_KEY,
                    revert_height
                ));
                assert_eq!(
                    Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize * 2 + 11
                );
                assert_eq!(
                    CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                    MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize * 2 + 11
                )
            })
            .then_run(|| {
                progress_to_block(2);

                assert_eq!(
                    Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize + 11
                );
                assert_eq!(
                    CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                    MAX_CHECKPOINTS_CLEARED_PER_BLOCK as usize + 11
                )
            })
            .then_run(|| {
                progress_to_block(3);

                assert_eq!(
                    Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    11
                );
                assert_eq!(
                    CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                    11
                )
            })
            .run(|| {
                progress_to_block(4);

                assert_eq!(
                    Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                    1
                );
                assert_eq!(
                    CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
                    1
                );
                assert_eq!(
                    CheckpointPruningStates::<Test>::get(SUPPORTED_CHAIN_KEY),
                    None
                );
            })
    }

    #[test]
    fn checkpoint_if_stable_gates_stale_pivots_during_revert_pruning_window() {
        // Repro: `do_revert_to` only synchronously prunes the bucket containing
        // `checkpoint_height`. Buckets at higher pivots stay populated until
        // `on_init_prune_checkpoints` drains them, MAX_CHECKPOINTS_CLEARED_PER_BLOCK
        // entries at a time. Consumers using `Checkpoints` as a trust anchor
        // (block-prover precompile) must not see those stale digests.
        //
        // `checkpoint_if_stable` gates per-pivot: heights whose pivot is `>=
        // state.next_pivot` are treated as untrusted (still potentially holding
        // stale post-revert digests), but heights in pivots already drained —
        // including the revert bucket itself, which `do_revert_to` cleaned
        // synchronously — remain readable so legitimate consumers are not
        // taken offline for the whole pruning window.
        let revert_height: u64 = 0;
        let added_checkpoints = MAX_CHECKPOINTS_CLEARED_PER_BLOCK * 2 + 10;
        let mut test_ext = ExtBuilder.build();
        test_ext
            .then_run(|| {
                // Revert target checkpoint at the anchor height.
                let revert_digest =
                    H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
                insert_checkpoint_and_bucket_entry::<Test>(
                    SUPPORTED_CHAIN_KEY,
                    revert_height,
                    revert_digest,
                );

                // Stash post-revert checkpoints in *higher* buckets so the
                // synchronous prune in `do_revert_to` does not touch them. This
                // models the bad-data window: these digests live in storage but
                // must not be trusted while async pruning is in flight.
                let start_height = revert_height + CHECKPOINT_BUCKET_SIZE;
                for i in 0..added_checkpoints {
                    let stale_digest = H256::from(&sp_io::hashing::blake2_256(&[i]));
                    let stale_height = start_height + (i as u64) * 100;
                    insert_checkpoint_and_bucket_entry::<Test>(
                        SUPPORTED_CHAIN_KEY,
                        stale_height,
                        stale_digest,
                    );
                    if i == added_checkpoints - 1 {
                        LastCheckpoint::<Test>::insert(
                            SUPPORTED_CHAIN_KEY,
                            AttestationCheckpoint {
                                block_number: stale_height,
                                digest: stale_digest,
                            },
                        );
                    }
                }
                System::set_block_number(1);
                Timestamp::set_timestamp(1);

                // Pre-revert: helper agrees with raw storage.
                assert_eq!(
                    Pallet::<Test>::checkpoint_if_stable(SUPPORTED_CHAIN_KEY, revert_height),
                    Some(revert_digest)
                );
                let sample_stale_height = start_height + 100;
                assert!(
                    Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, sample_stale_height).is_some()
                );
            })
            .then_run(|| {
                // Initiate reversion. Buckets above the revert pivot are NOT yet pruned.
                assert_ok!(Attestation::revert_to(
                    RuntimeOrigin::root(),
                    SUPPORTED_CHAIN_KEY,
                    revert_height
                ));
                assert!(CheckpointPruningStates::<Test>::contains_key(
                    SUPPORTED_CHAIN_KEY
                ));

                // Stale digests are still physically present in `Checkpoints`...
                let stale_height_above_revert = revert_height + CHECKPOINT_BUCKET_SIZE + 100;
                assert!(
                    Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, stale_height_above_revert,)
                        .is_some(),
                    "sanity: stale checkpoint must still be in storage during pruning window",
                );

                // ...and the helper gates them, because their pivot is `>=
                // state.next_pivot` (still pending async prune).
                let pruning_state =
                    CheckpointPruningStates::<Test>::get(SUPPORTED_CHAIN_KEY).unwrap();
                let stale_pivot =
                    Pallet::<Test>::compute_block_index_for(stale_height_above_revert);
                assert!(
                    stale_pivot >= pruning_state.next_pivot,
                    "sanity: stale height must live in a pivot at or above next_pivot",
                );
                assert_eq!(
                    Pallet::<Test>::checkpoint_if_stable(
                        SUPPORTED_CHAIN_KEY,
                        stale_height_above_revert,
                    ),
                    None,
                    "stale post-revert checkpoint must not be returned as a trust anchor",
                );

                // The revert anchor lives in the bucket `do_revert_to` cleaned
                // synchronously, so it is already safe to expose. Bucket-granular
                // gating keeps the precompile online for valid checkpoints during
                // the pruning window.
                let revert_digest =
                    H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
                let revert_pivot = Pallet::<Test>::compute_block_index_for(revert_height);
                assert!(
                    revert_pivot < pruning_state.next_pivot,
                    "sanity: revert anchor must live below next_pivot after revert",
                );
                assert_eq!(
                    Pallet::<Test>::checkpoint_if_stable(SUPPORTED_CHAIN_KEY, revert_height),
                    Some(revert_digest),
                    "revert anchor is in a sync-cleaned bucket and must stay readable",
                );
            })
            .then_run(|| {
                // Drain the pruning queue. Walk on_initialize until the state clears.
                let mut guard = 0u64;
                while CheckpointPruningStates::<Test>::contains_key(SUPPORTED_CHAIN_KEY) {
                    progress_to_block(System::block_number() + 1);
                    guard += 1;
                    assert!(guard < 256, "pruning did not drain in a reasonable window");
                }
            })
            .run(|| {
                // After pruning drains, the helper unblocks and surfaces the valid
                // post-revert checkpoint.
                let revert_digest =
                    H256::from(&sp_io::hashing::blake2_256(&revert_height.to_be_bytes()));
                assert_eq!(
                    Pallet::<Test>::checkpoint_if_stable(SUPPORTED_CHAIN_KEY, revert_height),
                    Some(revert_digest),
                );
                // And the stale entries are gone from raw storage too.
                let stale_height_above_revert = revert_height + CHECKPOINT_BUCKET_SIZE + 100;
                assert_eq!(
                    Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, stale_height_above_revert,),
                    None,
                );
            })
    }
}

#[test]
#[should_panic(expected = "InvalidBlsSignature")]
fn extract_agg_signature_should_fail_when_signature_is_invalid() {
    ExtBuilder.build_and_execute(|| {
        Attestation::extract_agg_signature(b"000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000").unwrap();
    })
}

#[test]
#[should_panic(expected = "InvalidBlsSignature")]
fn verify_agg_signature_should_error_when_no_active_attestors() {
    ExtBuilder.build_and_execute(|| {
        let attestor1 = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation = create_signed_attestation(vec![attestor1], 1, 1, None, None);

        let attestor2 = Attestor::new(STASH_2, ATTESTOR_2);

        let agg_signature = Attestation::extract_agg_signature(&attestation.signature).unwrap();
        let message = &attestation.attestation.serialize()[..];
        Attestation::verify_agg_signature(
            &agg_signature,
            message,
            PublicKey::from_bytes(&attestor2.public_key).expect("failed"),
        )
        .unwrap();
    })
}

#[test]
#[should_panic(expected = "InvalidAttestorFound")]
fn gather_attestor_public_keys_should_error_when_attestor_not_registered() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        Attestation::gather_attestor_public_keys(SUPPORTED_CHAIN_KEY, &[attestor.attestor_id])
            .unwrap();
    })
}

#[test]
#[should_panic(expected = "AttestorWithInvalidPublicKey")]
fn gather_attestor_public_keys_should_error_when_bls_pubkey_malformed() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        crate::Attestors::<Test>::mutate(
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
            |attestor_item| {
                attestor_item.as_mut().unwrap().bls_public_key =
                    Some(*b"000000000000000000000000000000000000000000000000");
            },
        );

        Attestation::gather_attestor_public_keys(SUPPORTED_CHAIN_KEY, &[attestor.attestor_id])
            .unwrap();
    })
}

#[test]
#[should_panic(expected = "AttestorWithInvalidPublicKey")]
fn gather_attestor_public_keys_should_error_when_bls_pubkey_is_none() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        crate::Attestors::<Test>::mutate(
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
            |attestor_item| {
                attestor_item.as_mut().unwrap().bls_public_key = None;
            },
        );

        Attestation::gather_attestor_public_keys(SUPPORTED_CHAIN_KEY, &[attestor.attestor_id])
            .unwrap();
    })
}

#[test]
fn import_checkpoints_works() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints: Vec<AttestationCheckpoint> = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [2u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 300,
                digest: [3u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.clone().try_into().unwrap()
        ));

        for checkpoint in checkpoints {
            let stored_digest =
                Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, checkpoint.block_number).unwrap();
            assert_eq!(stored_digest, checkpoint.digest);

            // Checkpoint buckets contains reference to checkpoint
            assert!(CheckpointBuckets::<Test>::contains_key((
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(checkpoint.block_number),
                checkpoint.block_number
            )));
        }
    });
}

#[test]
fn forward_patch_checkpoints_overwrites_and_keeps_higher_last_when_no_wipe() {
    ExtBuilder.build_and_execute(|| {
        let low_digest = H256::from([1u8; 32]);
        let high_digest = H256::from([3u8; 32]);
        let patched_low = H256::from([9u8; 32]);

        Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, 100u64, low_digest);
        CheckpointBuckets::<Test>::insert(
            (
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(100),
                100,
            ),
            (),
        );
        Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, 300u64, high_digest);
        CheckpointBuckets::<Test>::insert(
            (
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(300),
                300,
            ),
            (),
        );
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: 300,
                digest: high_digest,
            },
        );

        let patch = vec![AttestationCheckpoint {
            block_number: 100,
            digest: patched_low,
        }];
        assert_ok!(Attestation::forward_patch_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false,
            patch.try_into().unwrap(),
        ));

        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 100u64).unwrap(),
            patched_low
        );
        let last = LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).unwrap();
        assert_eq!(last.block_number, 300);
        assert_eq!(last.digest, high_digest);
    });
}

#[test]
fn forward_patch_checkpoints_wipe_suffix_updates_tip() {
    ExtBuilder.build_and_execute(|| {
        let d100 = H256::from([1u8; 32]);
        let d200_old = H256::from([2u8; 32]);
        let d250 = H256::from([5u8; 32]);
        let d300 = H256::from([3u8; 32]);

        for (h, d) in [(100u64, d100), (200u64, d200_old), (300u64, d300)] {
            Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, h, d);
            CheckpointBuckets::<Test>::insert(
                (
                    SUPPORTED_CHAIN_KEY,
                    Pallet::<Test>::compute_block_index_for(h),
                    h,
                ),
                (),
            );
        }
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: 300,
                digest: d300,
            },
        );

        let patch = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: d100,
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: d250,
            },
        ];
        assert_ok!(Attestation::forward_patch_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true,
            patch.try_into().unwrap(),
        ));

        assert!(Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 300u64).is_none());
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 200u64).unwrap(),
            d250
        );
        let last = LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).unwrap();
        assert_eq!(last.block_number, 200);
        assert_eq!(last.digest, d250);
    });
}

#[test]
fn forward_patch_checkpoints_suffix_wipe_many_checkpoints_at_once() {
    ExtBuilder.build_and_execute(|| {
        let batch_max = 100u64;
        let tip_digest = H256::from([7u8; 32]);

        Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, batch_max, H256::from([1u8; 32]));
        CheckpointBuckets::<Test>::insert(
            (
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(batch_max),
                batch_max,
            ),
            (),
        );

        for h in 101..=201u64 {
            Checkpoints::<Test>::insert(SUPPORTED_CHAIN_KEY, h, H256::from([2u8; 32]));
            CheckpointBuckets::<Test>::insert(
                (
                    SUPPORTED_CHAIN_KEY,
                    Pallet::<Test>::compute_block_index_for(h),
                    h,
                ),
                (),
            );
        }

        let patch = vec![AttestationCheckpoint {
            block_number: batch_max,
            digest: tip_digest,
        }];
        assert_ok!(Attestation::forward_patch_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true,
            patch.try_into().unwrap(),
        ));

        assert!(Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).all(|(h, _)| h <= batch_max));
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY)
                .unwrap()
                .block_number,
            batch_max
        );
    });
}

#[test]
fn forward_patch_wipe_suffix_drains_long_suffix_across_blocks() {
    ExtBuilder.build_and_execute(|| {
        let digest = |i: u64| H256::from_low_u64_be(i + 1);
        let batch_max = CHECKPOINT_BUCKET_SIZE + 500;
        // Well past the cap the single-dispatch wipe used to enforce.
        let buckets_above = 41u64;
        let per_bucket = 100u64;

        // History below the tip, and entries above it in the tip's own bucket.
        for h in (0..CHECKPOINT_BUCKET_SIZE).step_by(100) {
            insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, h, digest(h));
        }
        for h in [batch_max, batch_max + 100, batch_max + 200] {
            insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, h, digest(h));
        }
        let mut last_height = batch_max + 200;
        for bucket in 2..2 + buckets_above {
            for i in 0..per_bucket {
                last_height = bucket * CHECKPOINT_BUCKET_SIZE + i * 10;
                insert_checkpoint_and_bucket_entry::<Test>(
                    SUPPORTED_CHAIN_KEY,
                    last_height,
                    digest(last_height),
                );
            }
        }
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: last_height,
                digest: digest(last_height),
            },
        );

        let tip_digest = H256::from([9u8; 32]);
        let patch = vec![AttestationCheckpoint {
            block_number: batch_max,
            digest: tip_digest,
        }];
        assert_ok!(Attestation::forward_patch_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true,
            patch.clone().try_into().unwrap(),
        ));

        // The tip's bucket is cleaned synchronously; the rest is queued and still untrusted.
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, batch_max),
            Some(tip_digest)
        );
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, batch_max + 100),
            None
        );
        assert_eq!(
            CheckpointPruningStates::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(CheckpointPruningState {
                stop_height: last_height,
                next_pivot: 2 * CHECKPOINT_BUCKET_SIZE,
            })
        );
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY)
                .unwrap()
                .block_number,
            batch_max
        );
        assert!(Checkpoints::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY,
            last_height
        ));
        assert_eq!(
            Pallet::<Test>::checkpoint_if_stable(SUPPORTED_CHAIN_KEY, last_height),
            None
        );
        assert!(Pallet::<Test>::commit_blocked_by_cleanup(
            SUPPORTED_CHAIN_KEY
        ));
        assert_noop!(
            Attestation::forward_patch_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                true,
                patch.try_into().unwrap(),
            ),
            Error::<Test>::CheckpointMaintenanceInProgress,
        );

        let mut blocks = 0u64;
        while CheckpointPruningStates::<Test>::contains_key(SUPPORTED_CHAIN_KEY) {
            progress_to_block(System::block_number() + 1);
            blocks += 1;
            assert!(blocks < 512, "suffix did not drain in a reasonable window");
        }
        // 4100 entries at `MAX_CHECKPOINTS_CLEARED_PER_BLOCK` per block cannot fit in one.
        assert!(blocks > 100);

        assert!(Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).all(|(h, _)| h <= batch_max));
        assert_eq!(
            CheckpointBuckets::<Test>::iter_prefix((SUPPORTED_CHAIN_KEY,)).count(),
            Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count()
        );
        for h in (0..CHECKPOINT_BUCKET_SIZE).step_by(100) {
            assert_eq!(
                Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, h),
                Some(digest(h))
            );
        }
    });
}

#[test]
fn forward_patch_wipe_suffix_within_tip_bucket_queues_no_drain() {
    ExtBuilder.build_and_execute(|| {
        let digest = |i: u64| H256::from_low_u64_be(i + 1);
        for h in [100u64, 200, 300] {
            insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, h, digest(h));
        }
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: 300,
                digest: digest(300),
            },
        );

        let patch = vec![AttestationCheckpoint {
            block_number: 100,
            digest: digest(100),
        }];
        assert_ok!(Attestation::forward_patch_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            true,
            patch.try_into().unwrap(),
        ));

        assert!(CheckpointPruningStates::<Test>::get(SUPPORTED_CHAIN_KEY).is_none());
        assert!(!Pallet::<Test>::commit_blocked_by_cleanup(
            SUPPORTED_CHAIN_KEY
        ));
        assert_eq!(
            Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            1
        );
    });
}

#[test]
fn forward_patch_checkpoints_empty_patch_errors() {
    ExtBuilder.build_and_execute(|| {
        let empty: BoundedVec<AttestationCheckpoint, MaxCheckpointsImportedPerCall> =
            Vec::new().try_into().unwrap();
        assert_noop!(
            Attestation::forward_patch_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false,
                empty,
            ),
            Error::<Test>::EmptyCheckpointPatch,
        );
    });
}

#[test]
fn forward_patch_checkpoints_blocked_during_pruning() {
    ExtBuilder.build_and_execute(|| {
        CheckpointPruningStates::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            CheckpointPruningState {
                stop_height: 500,
                next_pivot: 1000,
            },
        );

        let patch = vec![AttestationCheckpoint {
            block_number: 50,
            digest: H256::from([4u8; 32]),
        }];
        assert_noop!(
            Attestation::forward_patch_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false,
                patch.try_into().unwrap(),
            ),
            Error::<Test>::CheckpointMaintenanceInProgress,
        );
    });
}

#[test]
fn forward_patch_checkpoints_blocked_while_attestation_cursor_draining() {
    ExtBuilder.build_and_execute(|| {
        // Simulates a `revert_to`/removal whose `Attestations` clear is still draining.
        AttestationClearingCursors::<Test>::insert(SUPPORTED_CHAIN_KEY, Vec::from([0u8; 4]));

        let patch = vec![AttestationCheckpoint {
            block_number: 50,
            digest: H256::from([4u8; 32]),
        }];
        assert_noop!(
            Attestation::forward_patch_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false,
                patch.try_into().unwrap(),
            ),
            Error::<Test>::CheckpointMaintenanceInProgress,
        );
    });
}

#[test]
fn forward_patch_clears_attestations_queues_and_last_digest() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let att =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 500, None, None);
        let digest = att.digest();
        Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, digest, att);
        LastDigest::<Test>::insert(SUPPORTED_CHAIN_KEY, (500u64, digest));
        let mut q = sp_std::collections::vec_deque::VecDeque::new();
        q.push_back(digest);
        CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, q);

        insert_checkpoint_and_bucket_entry::<Test>(
            SUPPORTED_CHAIN_KEY,
            100u64,
            H256::from([1u8; 32]),
        );
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: 100,
                digest: H256::from([1u8; 32]),
            },
        );

        let patch = vec![AttestationCheckpoint {
            block_number: 100,
            digest: H256::from([9u8; 32]),
        }];
        assert_ok!(Attestation::forward_patch_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            false,
            patch.try_into().unwrap(),
        ));

        assert!(Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY)
            .next()
            .is_none());
        assert!(LastDigest::<Test>::get(SUPPORTED_CHAIN_KEY).is_none());
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
    });
}

/// Seeds `count` attestation rows and runs a forward patch against committed backend storage,
/// where `clear_prefix` only bounds the work per commit (as it does between blocks).
fn forward_patch_with_attestations(count: u32, test_ext: &mut TestExternalities) {
    let attestor = Attestor::new(STASH_1, ATTESTOR_1);
    test_ext
        .then_run(|| {
            for i in 0..u64::from(count) {
                let a = create_signed_attestation(
                    vec![attestor.clone()],
                    SUPPORTED_CHAIN_KEY,
                    i * 10,
                    None,
                    None,
                );
                Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a);
            }
            System::set_block_number(1);
            Timestamp::set_timestamp(1);
        })
        .then_run(|| {
            let patch = vec![AttestationCheckpoint {
                block_number: 100,
                digest: H256::from([9u8; 32]),
            }];
            assert_ok!(Attestation::forward_patch_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false,
                patch.try_into().unwrap(),
            ));
        });
}

/// Regression test: the purge used to retry the same first batch within one dispatch, so any
/// chain with more rows than one batch failed and rolled back. It now clears one batch and
/// drains the rest across blocks through `AttestationClearingCursors`.
#[test]
fn forward_patch_drains_attestations_beyond_one_batch_across_blocks() {
    for count in [
        MAX_ATTESTATIONS_CLEARED_PER_BLOCK - 1,
        MAX_ATTESTATIONS_CLEARED_PER_BLOCK,
        MAX_ATTESTATIONS_CLEARED_PER_BLOCK + 1,
        // 128/129 are the batch size the ticketed repair used to fail at.
        129,
    ] {
        let mut test_ext = ExtBuilder.build();
        forward_patch_with_attestations(count, &mut test_ext);

        // Rows beyond the first batch survive the dispatch, behind a cursor.
        test_ext.then_run(|| {
            let remaining = Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count();
            assert_eq!(
                remaining,
                count.saturating_sub(MAX_ATTESTATIONS_CLEARED_PER_BLOCK) as usize,
                "count={count}"
            );
            assert_eq!(
                AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some(),
                remaining > 0,
                "count={count}"
            );
            // The repaired checkpoints are in place from the start.
            assert_eq!(
                Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 100),
                Some(H256::from([9u8; 32]))
            );
        });

        // Each block removes at most one batch until the cursor is gone.
        let blocks_to_drain = count.div_ceil(MAX_ATTESTATIONS_CLEARED_PER_BLOCK);
        for block in 0..u64::from(blocks_to_drain) {
            test_ext.run(|| progress_to_block(2 + block));
        }
        test_ext.run(|| {
            assert_eq!(
                Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
                0,
                "count={count}"
            );
            assert_eq!(
                AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY),
                None,
                "count={count}"
            );
            assert!(!Attestation::commit_blocked_by_cleanup(SUPPORTED_CHAIN_KEY));
        });
    }
}

/// While the leftover rows drain, a second repair and new commits are refused, and the stale
/// rows are not readable.
#[test]
fn forward_patch_is_blocked_while_its_own_attestation_drain_is_pending() {
    let count = MAX_ATTESTATIONS_CLEARED_PER_BLOCK * 2 + 10;
    let mut test_ext = ExtBuilder.build();
    forward_patch_with_attestations(count, &mut test_ext);

    test_ext.run(|| {
        assert!(AttestationClearingCursors::<Test>::get(SUPPORTED_CHAIN_KEY).is_some());
        assert!(Attestation::commit_blocked_by_cleanup(SUPPORTED_CHAIN_KEY));
        assert!(!Attestation::attestations_stable(SUPPORTED_CHAIN_KEY));

        let rows_before = Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count();
        let patch = vec![AttestationCheckpoint {
            block_number: 200,
            digest: H256::from([8u8; 32]),
        }];
        assert_noop!(
            Attestation::forward_patch_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                false,
                patch.try_into().unwrap(),
            ),
            Error::<Test>::CheckpointMaintenanceInProgress,
        );
        assert_eq!(
            Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            rows_before
        );
    });
}

#[test]
fn forward_patch_checkpoints_rejects_non_operator_without_clearing_attestations() {
    let mut test_ext = ExtBuilder.build();
    let attestor = Attestor::new(STASH_1, ATTESTOR_1);
    test_ext.run(|| {
        let a =
            create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
        Attestations::<Test>::insert(SUPPORTED_CHAIN_KEY, a.digest(), a);

        let patch = vec![AttestationCheckpoint {
            block_number: 100,
            digest: H256::from([9u8; 32]),
        }];
        assert_noop!(
            Attestation::forward_patch_checkpoints(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                false,
                patch.try_into().unwrap(),
            ),
            BadOrigin
        );
        assert_eq!(
            Attestations::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count(),
            1
        );
    });
}

#[test]
fn import_checkpoints_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints: Vec<AttestationCheckpoint> = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [2u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 300,
                digest: [3u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY,
            checkpoints.clone().try_into().unwrap()
        ));

        for checkpoint in checkpoints {
            let stored_digest =
                Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, checkpoint.block_number).unwrap();
            assert_eq!(stored_digest, checkpoint.digest);

            // Checkpoint buckets contains reference to checkpoint
            assert!(CheckpointBuckets::<Test>::contains_key((
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(checkpoint.block_number),
                checkpoint.block_number
            )));
        }
    });
}

#[test]
fn import_checkpoints_should_fail_when_not_signed_by_operator_nor_root() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints: Vec<AttestationCheckpoint> = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [2u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 300,
                digest: [3u8; 32].into(),
            },
        ];

        assert_noop!(
            Attestation::import_checkpoints(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                checkpoints.clone().try_into().unwrap()
            ),
            BadOrigin
        );
    });
}

#[test]
fn import_checkpoints_fails_when_chain_not_supported() {
    ExtBuilder.build_and_execute(|| {
        let unsupported_chain: ChainKey = 2;
        let checkpoints: Vec<AttestationCheckpoint> = vec![AttestationCheckpoint {
            block_number: 100,
            digest: [1u8; 32].into(),
        }];

        assert_noop!(
            Attestation::import_checkpoints(
                RuntimeOrigin::root(),
                unsupported_chain,
                checkpoints.try_into().unwrap()
            ),
            Error::<Test>::ChainNotSupported
        );
    });
}

#[test]
fn import_checkpoints_ignores_duplicate_digests() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints: Vec<AttestationCheckpoint> = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [2u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.clone().try_into().unwrap()
        ));

        for checkpoint in checkpoints {
            let stored_digest =
                Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, checkpoint.block_number).unwrap();
            assert_eq!(stored_digest, checkpoint.digest);

            // Checkpoint buckets contains reference to checkpoint
            assert!(CheckpointBuckets::<Test>::contains_key((
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(checkpoint.block_number),
                checkpoint.block_number
            )));
        }

        // Assert checkpoint total lengths
        let total_checkpoints = Checkpoints::<Test>::iter_prefix(SUPPORTED_CHAIN_KEY).count();
        assert_eq!(total_checkpoints, 2); // Only two unique digests
    });
}

#[test]
fn import_checkpoints_called_twice_works() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints1: Vec<AttestationCheckpoint> = vec![
            AttestationCheckpoint {
                block_number: 300,
                digest: [3u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 400,
                digest: [4u8; 32].into(),
            },
        ];

        let checkpoints2: Vec<AttestationCheckpoint> = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [2u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints1.clone().try_into().unwrap()
        ));

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints2.clone().try_into().unwrap()
        ));

        for checkpoint in checkpoints1.into_iter().chain(checkpoints2.into_iter()) {
            let stored_digest =
                Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, checkpoint.block_number).unwrap();
            assert_eq!(stored_digest, checkpoint.digest);

            // Checkpoint buckets contains reference to checkpoint
            assert!(CheckpointBuckets::<Test>::contains_key((
                SUPPORTED_CHAIN_KEY,
                Pallet::<Test>::compute_block_index_for(checkpoint.block_number),
                checkpoint.block_number
            )));
        }
    });
}

#[test]
fn import_checkpoints_fails_when_attestations_exist_but_no_checkpoints() {
    ExtBuilder.build_and_execute(|| {
        // Add an attestation without checkpoint
        LastDigest::<Test>::set(SUPPORTED_CHAIN_KEY, Some((50, [1u8; 32].into())));

        let checkpoints = vec![AttestationCheckpoint {
            block_number: 100,
            digest: [2u8; 32].into(),
        }];

        // Should fail because attestations exist but no checkpoints
        assert_err!(
            Attestation::import_checkpoints(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                checkpoints.try_into().unwrap()
            ),
            Error::<Test>::LastCheckpointNotSet
        );
    });
}

#[test]
fn import_checkpoints_only_allows_older_than_existing_checkpoint() {
    ExtBuilder.build_and_execute(|| {
        // Initial we should have no checkpoints
        assert_eq!(Checkpoints::<Test>::iter_keys().count(), 0);
        assert_eq!(LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY), None);

        // Set up existing checkpoint at block 100
        let existing_checkpoint = AttestationCheckpoint {
            block_number: 100,
            digest: [1u8; 32].into(),
        };
        insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, 100, [1u8; 32].into());
        LastCheckpoint::<Test>::insert(SUPPORTED_CHAIN_KEY, &existing_checkpoint);

        // Now we should have 1 checkpoint
        assert_eq!(Checkpoints::<Test>::iter_keys().count(), 1);
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(existing_checkpoint.clone())
        );

        let checkpoints = vec![
            AttestationCheckpoint {
                block_number: 50, // Should be imported (older)
                digest: [2u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 70, // Should be imported (older)
                digest: [3u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 150, // Should be skipped (newer)
                digest: [4u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.try_into().unwrap()
        ));

        // Now we should have 3 checkpoint
        assert_eq!(Checkpoints::<Test>::iter_keys().count(), 3);

        // Verify only the older checkpoint was imported
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 50));
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 70));
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 100));
        // The newer checkpoint should not be imported since it's newer than existing checkpoint at block 100
        assert!(!Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 150));

        // LastCheckpoint should remain unchanged
        let last_checkpoint = LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).unwrap();
        assert_eq!(last_checkpoint, existing_checkpoint);
    });
}

#[test]
fn import_checkpoints_with_attestations_and_existing_checkpoint_filters_correctly() {
    ExtBuilder.build_and_execute(|| {
        // Set up attestations and existing checkpoint
        LastDigest::<Test>::set(SUPPORTED_CHAIN_KEY, Some((200, [5u8; 32].into())));
        let existing_checkpoint = AttestationCheckpoint {
            block_number: 100,
            digest: [1u8; 32].into(),
        };
        insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, 100, [1u8; 32].into());
        LastCheckpoint::<Test>::insert(SUPPORTED_CHAIN_KEY, &existing_checkpoint);

        let checkpoints = vec![
            AttestationCheckpoint {
                block_number: 50, // Should be imported (older than existing checkpoint)
                digest: [2u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 150, // Should be skipped (newer than existing checkpoint)
                digest: [3u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.try_into().unwrap()
        ));

        // Verify filtering worked correctly
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 50));
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 100)); // existing
        assert!(!Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 150));
    });
}

#[test]
fn import_checkpoints_updates_last_checkpoint_when_newer_imported() {
    ExtBuilder.build_and_execute(|| {
        // Set up existing checkpoint at block 50
        let existing_checkpoint = AttestationCheckpoint {
            block_number: 50,
            digest: [1u8; 32].into(),
        };
        insert_checkpoint_and_bucket_entry::<Test>(SUPPORTED_CHAIN_KEY, 50, [1u8; 32].into());
        LastCheckpoint::<Test>::insert(SUPPORTED_CHAIN_KEY, &existing_checkpoint);

        let checkpoints = vec![AttestationCheckpoint {
            block_number: 25, // Older, should not update LastCheckpoint
            digest: [2u8; 32].into(),
        }];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.try_into().unwrap()
        ));

        // LastCheckpoint should remain unchanged since imported checkpoint is older
        let last_checkpoint = LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).unwrap();
        assert_eq!(last_checkpoint.block_number, 50);
        assert_eq!(last_checkpoint.digest, [1u8; 32].into());
    });
}

#[test]
fn import_checkpoints_allows_all_when_no_attestations_or_checkpoints() {
    ExtBuilder.build_and_execute(|| {
        // No attestations or checkpoints exist
        let checkpoints = vec![
            AttestationCheckpoint {
                block_number: 50,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 100,
                digest: [2u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [3u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.try_into().unwrap()
        ));

        // All checkpoints should be imported
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 50));
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 100));
        assert!(Checkpoints::<Test>::contains_key(SUPPORTED_CHAIN_KEY, 200));

        // LastCheckpoint should be set to highest block number
        let last_checkpoint = LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).unwrap();
        assert_eq!(last_checkpoint.block_number, 200);
    });
}

#[test]
fn import_checkpoints_emits_events_for_imported_checkpoints() {
    ExtBuilder.build_and_execute(|| {
        let checkpoints = vec![
            AttestationCheckpoint {
                block_number: 100,
                digest: [1u8; 32].into(),
            },
            AttestationCheckpoint {
                block_number: 200,
                digest: [2u8; 32].into(),
            },
        ];

        assert_ok!(Attestation::import_checkpoints(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            checkpoints.clone().try_into().unwrap()
        ));

        // Verify events were emitted for each imported checkpoint
        let events = System::events();
        let checkpoint_events: Vec<_> = events
            .iter()
            .filter_map(|record| {
                if let RuntimeEvent::Attestation(Event::CheckpointReached(chain_key, checkpoint)) =
                    &record.event
                {
                    if *chain_key == SUPPORTED_CHAIN_KEY {
                        Some(checkpoint.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();

        assert_eq!(checkpoint_events.len(), 2);
        assert!(checkpoint_events.contains(&checkpoints[0]));
        assert!(checkpoint_events.contains(&checkpoints[1]));
    });
}

#[test]
fn force_election_should_error_when_not_signed() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::force_election(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY),
            BadOrigin
        );
    })
}

#[test]
fn force_election_should_error_when_not_signed_by_operator_or_root() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::force_election(RuntimeOrigin::signed(ATTESTOR_1), SUPPORTED_CHAIN_KEY),
            BadOrigin
        );
    })
}

#[test]
fn force_election_should_emit_forced_election_event() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        System::assert_last_event(
            Event::ForcedElection {
                chain_key: SUPPORTED_CHAIN_KEY,
                epoch: RandomnessPallet::epoch_index(),
            }
            .into(),
        );
    })
}

#[test]
fn force_election_labels_events_with_the_current_epoch_index() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // Mock epochs are 3 slots; block 8 lands in epoch 2.
        progress_to_block(8);
        let epoch = RandomnessPallet::epoch_index();
        assert!(epoch >= 2, "test premise: at least two epochs passed");

        register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);
        System::reset_events();
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        System::assert_has_event(
            Event::AttestorsElected {
                epoch,
                chain_key: SUPPORTED_CHAIN_KEY,
                attestors: vec![ATTESTOR_1],
            }
            .into(),
        );
        System::assert_last_event(
            Event::ForcedElection {
                chain_key: SUPPORTED_CHAIN_KEY,
                epoch,
            }
            .into(),
        );
    });
}

#[test]
fn force_election_should_succeed_when_signed_by_operator() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::signed(ALICE),
            SUPPORTED_CHAIN_KEY
        ));
    });
}

#[test]
fn force_election_should_error_for_unsupported_chain() {
    ExtBuilder.build_and_execute(|| {
        assert_noop!(
            Attestation::force_election(RuntimeOrigin::root(), 999),
            Error::<Test>::ChainNotSupported
        );
    });
}

#[test]
fn force_election_should_elect_waiting_attestors() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);

        // Register and activate attestor
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));

        // Verify attestor is in Waiting status
        let attestor_info = Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor.attestor_id)
            .expect("Attestor should exist");
        assert_eq!(attestor_info.status, AttestorStatus::Waiting);

        // Force election
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        // Verify attestor is now Active
        let attestor_info = Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, attestor.attestor_id)
            .expect("Attestor should exist");
        assert_eq!(attestor_info.status, AttestorStatus::Active);

        // Verify attestor is in the active set
        let active_attestors = ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(active_attestors.contains(&attestor.attestor_id));
    })
}

#[test]
fn force_election_should_emit_attestors_elected_event() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // Forced elections are labelled with the current epoch index.
        let epoch = RandomnessPallet::epoch_index();

        // Register and activate attestor
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));

        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));

        // Force election
        assert_ok!(Attestation::force_election(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY));

        // Check that AttestorsElected event was emitted
        let events = System::events();
        let elected_event = events.iter().find(|e| {
            matches!(
                &e.event,
                RuntimeEvent::Attestation(crate::Event::AttestorsElected {
                    epoch: e,
                    chain_key,
                    attestors,
                }) if *e == epoch && *chain_key == SUPPORTED_CHAIN_KEY && attestors.contains(&attestor.attestor_id)
            )
        });
        assert!(elected_event.is_some(), "AttestorsElected event should be emitted");
    })
}

/// Count the `AttestorsElected` events currently in the system event buffer.
fn attestors_elected_events() -> usize {
    System::events()
        .iter()
        .filter(|e| {
            matches!(
                e.event,
                RuntimeEvent::Attestation(crate::Event::AttestorsElected { .. })
            )
        })
        .count()
}

fn register_and_attest(chain_key: ChainKey, attestor: &Attestor) {
    assert_ok!(Attestation::register_attestor(
        attestor.stash.clone(),
        chain_key,
        attestor.attestor_id,
    ));
    assert_ok!(Attestation::attest(
        RuntimeOrigin::signed(attestor.attestor_id),
        chain_key,
        attestor.public_key,
        // Minted for this chain: the pre-built `signature` is bound to `SUPPORTED_CHAIN_KEY`,
        // and this helper is also used to register on other chains.
        attestor.pop_for(chain_key, attestor.attestor_id),
    ));
}

#[test]
fn force_election_does_not_emit_attestors_elected_when_set_is_unchanged() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);

        // First election admits the Waiting attestor: the set changed, so the event fires.
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
        assert_eq!(attestors_elected_events(), 1);
        let active = ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert_eq!(active, vec![ATTESTOR_1]);

        // A second election with nothing to admit or retire is a no-op for the set: the
        // operator still gets `ForcedElection`, but no `AttestorsElected` heartbeat.
        System::reset_events();
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
        assert_eq!(attestors_elected_events(), 0);
        System::assert_last_event(
            Event::ForcedElection {
                chain_key: SUPPORTED_CHAIN_KEY,
                epoch: RandomnessPallet::epoch_index(),
            }
            .into(),
        );
        assert_eq!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY), active);
    });
}

#[test]
fn epoch_election_does_not_emit_attestors_elected_when_set_is_unchanged() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        register_and_attest(SUPPORTED_CHAIN_KEY, &attestor);

        // Mock epochs are `EpochDuration = 3` slots; block 5 lands in epoch 1.
        progress_to_block(5);
        assert_eq!(RandomnessPallet::epoch_index(), 1);
        System::assert_has_event(
            Event::AttestorsElected {
                epoch: 1,
                chain_key: SUPPORTED_CHAIN_KEY,
                attestors: vec![ATTESTOR_1],
            }
            .into(),
        );

        // Cross two more epoch boundaries with a steady fleet: no further election events.
        System::reset_events();
        progress_to_block(11);
        assert!(RandomnessPallet::epoch_index() >= 3);
        assert_eq!(attestors_elected_events(), 0);
        assert_eq!(
            ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY),
            vec![ATTESTOR_1]
        );

        // A change (voluntary chill retiring at the boundary) brings the event back.
        assert_ok!(Attestation::chill(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        System::reset_events();
        progress_to_block(14);
        assert_eq!(attestors_elected_events(), 1);
        assert!(ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
    });
}

#[test]
fn election_ignores_active_set_ordering_after_kick() {
    ExtBuilder.build_and_execute(|| {
        // Three attestors so a `swap_remove` of the first one visibly reorders the stored set.
        let attestors = [
            Attestor::new(STASH_1, ATTESTOR_1),
            Attestor::new(STASH_2, ATTESTOR_2),
            Attestor::new(STASH_3, ATTESTOR_3),
        ];
        for attestor in &attestors {
            register_and_attest(SUPPORTED_CHAIN_KEY, attestor);
        }
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
        let elected = ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert_eq!(elected.len(), 3);

        // Kick the attestor at the front: `remove_active_attestor_from_set` swap_removes it,
        // moving the last entry into its slot.
        let kicked = elected[0];
        assert_ok!(Attestation::kick_active_attestor(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            kicked,
            false,
        ));
        let after_kick = ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert_eq!(after_kick.len(), 2);
        assert!(!after_kick.contains(&kicked));

        // The next election yields the same two members in `iter_prefix` order. Membership is
        // unchanged, so it must be recognised as such even if the order differs.
        System::reset_events();
        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));
        assert_eq!(attestors_elected_events(), 0);
        assert_eq!(
            ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY),
            after_kick
        );
    });
}

#[test]
fn force_election_only_elects_for_the_given_chain() {
    ExtBuilder.build_and_execute(|| {
        // Register a second supported chain alongside the genesis one.
        assert_ok!(SupportedChains::register_chain(
            RuntimeOrigin::root(),
            SOURCE_CHAIN_ID + 1,
            "Other".to_string(),
            None,
            None,
            None,
            None,
            None,
            None,
            ChainEncodingVersion::V1,
            None,
        ));
        let other_chain_key =
            <<Test as Config>::SupportedChains as SupportedChainsProvider>::supported_chains()
                .into_iter()
                .find(|k| *k != SUPPORTED_CHAIN_KEY)
                .expect("second chain registered");

        let attestor_1 = Attestor::new(STASH_1, ATTESTOR_1);
        let attestor_2 = Attestor::new(STASH_2, ATTESTOR_2);
        register_and_attest(SUPPORTED_CHAIN_KEY, &attestor_1);
        register_and_attest(other_chain_key, &attestor_2);

        assert_ok!(Attestation::force_election(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY
        ));

        // Chain 1 elected its Waiting attestor...
        assert_eq!(
            ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY),
            vec![ATTESTOR_1]
        );
        assert_eq!(
            Attestors::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1)
                .unwrap()
                .status,
            AttestorStatus::Active
        );
        // ...while the other chain's attestor is still waiting for its own election.
        assert!(ActiveAttestors::<Test>::get(other_chain_key).is_empty());
        assert_eq!(
            Attestors::<Test>::get(other_chain_key, ATTESTOR_2)
                .unwrap()
                .status,
            AttestorStatus::Waiting
        );
        assert_eq!(attestors_elected_events(), 1);
        assert!(!System::events().iter().any(|e| matches!(
            &e.event,
            RuntimeEvent::Attestation(crate::Event::AttestorsElected { chain_key, .. })
                if *chain_key == other_chain_key
        )));
    });
}

#[cfg(test)]
mod set_max_catchup {
    use super::*;

    #[test]
    fn should_error_when_not_signed() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::set_max_catchup(RuntimeOrigin::none(), SUPPORTED_CHAIN_KEY, 10),
                BadOrigin
            );
        })
    }

    #[test]
    fn should_error_when_not_signed_by_operator_nor_root() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::set_max_catchup(
                    RuntimeOrigin::signed(ATTESTOR_1),
                    SUPPORTED_CHAIN_KEY,
                    10
                ),
                BadOrigin
            );
        })
    }

    #[test]
    fn should_error_with_value_zero() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::set_max_catchup(RuntimeOrigin::root(), SUPPORTED_CHAIN_KEY, 0),
                Error::<Test>::InvalidMaxCatchup
            );
        })
    }

    #[test]
    fn should_error_for_unsupported_chain() {
        ExtBuilder.build_and_execute(|| {
            let unsupported_chain_key = 999;
            assert_noop!(
                Attestation::set_max_catchup(RuntimeOrigin::root(), unsupported_chain_key, 10),
                Error::<Test>::ChainNotSupported
            );
        })
    }

    #[test]
    fn should_set_pending_value_and_emit_event() {
        ExtBuilder.build_and_execute(|| {
            let new_max_catchup = 20;

            assert_eq!(Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY), None);

            assert_ok!(Attestation::set_max_catchup(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_max_catchup
            ));

            assert_eq!(
                Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY),
                Some(new_max_catchup)
            );

            System::assert_last_event(
                crate::Event::PendingMaxCatchupSet(SUPPORTED_CHAIN_KEY, new_max_catchup).into(),
            );
        })
    }

    #[test]
    fn should_succeed_when_signed_by_operator() {
        ExtBuilder.build_and_execute(|| {
            let new_max_catchup = 20;

            assert_ok!(Attestation::set_max_catchup(
                RuntimeOrigin::signed(ALICE),
                SUPPORTED_CHAIN_KEY,
                new_max_catchup
            ));

            assert_eq!(
                Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY),
                Some(new_max_catchup)
            );
        })
    }

    #[test]
    fn should_not_change_active_value_immediately() {
        ExtBuilder.build_and_execute(|| {
            let current_max_catchup = Attestation::max_catchup(SUPPORTED_CHAIN_KEY);
            let new_max_catchup = 42;

            assert_ok!(Attestation::set_max_catchup(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_max_catchup
            ));

            // Active value should still be the default
            assert_eq!(
                Attestation::max_catchup(SUPPORTED_CHAIN_KEY),
                current_max_catchup
            );
        })
    }

    #[test]
    fn default_should_match_config() {
        ExtBuilder.build_and_execute(|| {
            assert_eq!(
                Attestation::max_catchup(SUPPORTED_CHAIN_KEY),
                <Test as crate::Config>::DefaultMaxCatchup::get()
            );
        })
    }

    #[test]
    fn pending_value_applied_on_epoch_change() {
        ExtBuilder.build_and_execute(|| {
            assert_eq!(<Test as pallet_babe::Config>::EpochDuration::get(), 3);

            // This sets the genesis slot to 6
            go_to_block(1, 6);

            assert_eq!(*Babe::genesis_slot(), 6);
            assert_eq!(*Babe::current_slot(), 6);
            assert_eq!(Babe::epoch_index(), 0);

            let new_max_catchup = 50;
            assert_ok!(Attestation::set_max_catchup(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_max_catchup
            ));

            let pending = Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY);
            assert_eq!(pending, Some(new_max_catchup));

            // Progress past epoch boundary
            progress_to_block(4);

            let applied = Attestation::max_catchup(SUPPORTED_CHAIN_KEY);
            assert_eq!(applied, new_max_catchup);

            let pending = Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY);
            assert_eq!(pending, None);

            // Verify event
            let all_events = <frame_system::Pallet<Test>>::events();
            let max_catchup_event = all_events
                .iter()
                .filter_map(|event| {
                    if let RuntimeEvent::Attestation(event) = &event.event {
                        Some(event)
                    } else {
                        None
                    }
                })
                .find(|e| matches!(e, Event::<Test>::MaxCatchupChanged(..)));
            assert_eq!(
                max_catchup_event,
                Some(&Event::<Test>::MaxCatchupChanged(
                    SUPPORTED_CHAIN_KEY,
                    new_max_catchup
                ))
            );
        });
    }

    #[test]
    fn cleaned_up_on_chain_removal() {
        ExtBuilder.build_and_execute(|| {
            // Set both active and pending values
            MaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 42);
            PendingMaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 99);

            assert_eq!(Attestation::max_catchup(SUPPORTED_CHAIN_KEY), 42);
            assert_eq!(
                Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY),
                Some(99)
            );

            // Remove the chain
            assert_ok!(SupportedChains::remove_chain(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                true
            ));

            // Both should be cleared (back to default / None)
            assert_eq!(
                Attestation::max_catchup(SUPPORTED_CHAIN_KEY),
                <Test as crate::Config>::DefaultMaxCatchup::get()
            );
            assert_eq!(Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY), None);
        })
    }
}

#[cfg(test)]
mod force_apply_updates {
    use super::*;

    #[test]
    fn should_error_when_not_signed() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::force_apply_updates(RuntimeOrigin::none()),
                BadOrigin
            );
        })
    }

    #[test]
    fn should_error_when_not_signed_by_operator_nor_root() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::force_apply_updates(RuntimeOrigin::signed(ATTESTOR_1)),
                BadOrigin
            );
        })
    }

    #[test]
    fn should_succeed_when_signed_by_operator() {
        ExtBuilder.build_and_execute(|| {
            assert_ok!(Attestation::force_apply_updates(RuntimeOrigin::signed(
                ALICE
            )));
        })
    }

    #[test]
    fn should_succeed_when_signed_by_root() {
        ExtBuilder.build_and_execute(|| {
            assert_ok!(Attestation::force_apply_updates(RuntimeOrigin::root()));
        })
    }

    #[test]
    fn should_apply_pending_attestation_interval() {
        ExtBuilder.build_and_execute(|| {
            let new_interval = 200u64;

            // Set pending interval
            assert_ok!(Attestation::set_chain_attestation_interval(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_interval
            ));

            // Value is still the default
            let default_interval = <Test as crate::Config>::DefaultAttestationInterval::get();
            assert_eq!(
                Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY),
                default_interval
            );

            // Force apply updates
            assert_ok!(Attestation::force_apply_updates(RuntimeOrigin::root()));

            // Interval should now be applied
            assert_eq!(
                Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY),
                new_interval
            );

            // Pending should be cleared
            assert_eq!(
                Attestation::pending_attestation_interval(SUPPORTED_CHAIN_KEY),
                None
            );

            // Check for events
            let events = System::events();
            let forced_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::ForcedUpdatesApplied)
                )
            });
            assert!(
                forced_event.is_some(),
                "ForcedUpdatesApplied event should be emitted"
            );

            let attestation_interval_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::AttestationIntervalChanged(
                        chain_key,
                        new_interval
                    )) if chain_key == SUPPORTED_CHAIN_KEY && new_interval == new_interval
                )
            });
            assert!(
                attestation_interval_event.is_some(),
                "AttestationIntervalChanged event should be emitted with correct values"
            );
        })
    }

    #[test]
    fn should_apply_pending_target_sample_size() {
        ExtBuilder.build_and_execute(|| {
            let new_size = 10u32;

            // Set pending target sample size
            assert_ok!(Attestation::set_target_sample_size(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_size
            ));

            // Value is still the default
            let default_size = <Test as crate::Config>::DefaultTargetSampleSize::get();
            assert_eq!(
                Attestation::target_sample_size(SUPPORTED_CHAIN_KEY),
                default_size
            );

            // Force apply updates
            assert_ok!(Attestation::force_apply_updates(RuntimeOrigin::root()));

            // Size should now be applied
            assert_eq!(
                Attestation::target_sample_size(SUPPORTED_CHAIN_KEY),
                new_size
            );

            // Pending should be cleared
            assert_eq!(
                Attestation::pending_target_sample_size(SUPPORTED_CHAIN_KEY),
                None
            );

            // Check for events
            let events = System::events();
            let forced_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::ForcedUpdatesApplied)
                )
            });
            assert!(
                forced_event.is_some(),
                "ForcedUpdatesApplied event should be emitted"
            );

            let target_sample_size_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::TargetSampleSizeChanged(
                        chain_key,
                        new_size
                    )) if chain_key == SUPPORTED_CHAIN_KEY && new_size == new_size
                )
            });
            assert!(
                target_sample_size_event.is_some(),
                "TargetSampleSizeChanged event should be emitted with correct values"
            );
        })
    }

    #[test]
    fn should_apply_pending_max_catchup() {
        ExtBuilder.build_and_execute(|| {
            let new_max_catchup = 50u32;

            // Set pending max catchup
            assert_ok!(Attestation::set_max_catchup(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY,
                new_max_catchup
            ));

            // Value is still the default
            let default_catchup = <Test as crate::Config>::DefaultMaxCatchup::get();
            assert_eq!(
                Attestation::max_catchup(SUPPORTED_CHAIN_KEY),
                default_catchup
            );

            // Force apply updates
            assert_ok!(Attestation::force_apply_updates(RuntimeOrigin::root()));

            // Max catchup should now be applied
            assert_eq!(
                Attestation::max_catchup(SUPPORTED_CHAIN_KEY),
                new_max_catchup
            );

            // Pending should be cleared
            assert_eq!(Attestation::pending_max_catchup(SUPPORTED_CHAIN_KEY), None);

            // Check for events
            let events = System::events();
            let forced_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::ForcedUpdatesApplied)
                )
            });
            assert!(
                forced_event.is_some(),
                "ForcedUpdatesApplied event should be emitted"
            );

            let max_catchup_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::MaxCatchupChanged(
                        chain_key,
                        new_max_catchup
                    )) if chain_key == SUPPORTED_CHAIN_KEY && new_max_catchup == new_max_catchup
                )
            });
            assert!(
                max_catchup_event.is_some(),
                "MaxCatchupChanged event should be emitted with correct values"
            );
        })
    }

    #[test]
    fn should_work_with_no_pending_updates() {
        ExtBuilder.build_and_execute(|| {
            // No pending values set - should still succeed
            assert_ok!(Attestation::force_apply_updates(RuntimeOrigin::root()));

            let events = System::events();
            assert_eq!(events.len(), 1, "Only one event should be emitted");

            // Check for the ForcedUpdatesApplied event
            let events = System::events();
            let forced_event = events.iter().find(|e| {
                matches!(
                    e.event,
                    RuntimeEvent::Attestation(Event::ForcedUpdatesApplied)
                )
            });
            assert!(
                forced_event.is_some(),
                "ForcedUpdatesApplied event should be emitted"
            );
        })
    }
}

#[cfg(test)]
mod migrate_attestors_count_v1_to_v2 {
    use super::*;
    use crate::migrations::MigrateAttestorsCountV1ToV2;
    use attestor_primitives::Attestor as AttestorRecord;
    use frame_support::traits::{GetStorageVersion, OnRuntimeUpgrade, StorageVersion};

    const OTHER_CHAIN_KEY: ChainKey = 42;

    fn insert_raw(chain_key: ChainKey, account: AccountId) {
        Attestors::<Test>::insert(
            chain_key,
            account,
            AttestorRecord {
                bls_public_key: None,
                status: AttestorStatus::Idle,
                stash: account,
            },
        );
    }

    #[test]
    fn populates_counts_from_existing_attestors_and_bumps_version() {
        ExtBuilder.build_and_execute(|| {
            // Simulate a pre-migration state: entries in `Attestors` exist but
            // `AttestorsCount` is empty and the on-chain version is still v1.
            StorageVersion::new(1).put::<Pallet<Test>>();
            let _ = AttestorsCount::<Test>::clear(u32::MAX, None);

            insert_raw(SUPPORTED_CHAIN_KEY, ATTESTOR_1);
            insert_raw(SUPPORTED_CHAIN_KEY, ATTESTOR_2);
            insert_raw(OTHER_CHAIN_KEY, ATTESTOR_3);

            assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 0);
            assert_eq!(AttestorsCount::<Test>::get(OTHER_CHAIN_KEY), 0);

            MigrateAttestorsCountV1ToV2::<Test>::on_runtime_upgrade();

            assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 2);
            assert_eq!(AttestorsCount::<Test>::get(OTHER_CHAIN_KEY), 1);
            assert_eq!(
                Pallet::<Test>::on_chain_storage_version(),
                StorageVersion::new(2)
            );
        })
    }

    #[test]
    fn is_a_noop_when_already_at_v2() {
        ExtBuilder.build_and_execute(|| {
            StorageVersion::new(2).put::<Pallet<Test>>();
            let _ = AttestorsCount::<Test>::clear(u32::MAX, None);
            insert_raw(SUPPORTED_CHAIN_KEY, ATTESTOR_1);

            MigrateAttestorsCountV1ToV2::<Test>::on_runtime_upgrade();

            // Counter must remain untouched because migration skipped.
            assert_eq!(AttestorsCount::<Test>::get(SUPPORTED_CHAIN_KEY), 0);
        })
    }
}

mod prevalidate_attestation_commit_extension {
    use super::*;
    use crate::extensions::PrevalidateAttestationCommit;
    use sp_runtime::traits::{TransactionExtension, TxBaseImplication};
    use sp_runtime::transaction_validity::{
        InvalidTransaction, TransactionSource, TransactionValidityError, ValidTransaction,
    };

    #[test]
    fn prevalidate_attestation_passes_for_unique() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);

            // Register and activate attestors
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));

            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature,
            ));

            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );

            let chain_key = attestation.chain_key();
            let digest = attestation.digest();

            assert!(
                ActiveAttestors::<Test>::get(chain_key).contains(&attestor.attestor_id),
                "precondition: signer must be an active attestor"
            );
            assert!(
                !Attestations::<Test>::contains_key(chain_key, digest),
                "precondition: attestation must not already be on-chain"
            );

            let call = RuntimeCall::Attestation(crate::Call::commit_attestation { attestation });
            let info = call.get_dispatch_info();

            let res = PrevalidateAttestationCommit::<Test>::new().validate(
                RuntimeOrigin::signed(attestor.attestor_id),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            );

            assert!(res.is_ok());
        })
    }

    /// Mirrors `validate_attestation`'s `AttestationCleanupInProgress` check: a doomed commit
    /// must be rejected at admission, before fees are charged, regardless of signer identity.
    #[test]
    fn prevalidate_rejects_commit_while_attestation_cursor_draining() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature,
            ));
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );
            let chain_key = attestation.chain_key();
            AttestationClearingCursors::<Test>::insert(chain_key, Vec::from([0u8; 4]));

            let call = RuntimeCall::Attestation(crate::Call::commit_attestation { attestation });
            let info = call.get_dispatch_info();

            // Rejected for the active attestor ...
            let active = PrevalidateAttestationCommit::<Test>::new().validate(
                RuntimeOrigin::signed(attestor.attestor_id),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            );
            assert_eq!(
                active.unwrap_err(),
                TransactionValidityError::Invalid(InvalidTransaction::Custom(
                    crate::extensions::ATTESTATION_CLEANUP_IN_PROGRESS_CODE
                ))
            );

            // ... and for a signer that isn't even an active attestor, unlike the other checks
            // below that only reject active signers.
            let inactive = PrevalidateAttestationCommit::<Test>::new().validate(
                RuntimeOrigin::signed(ATTESTOR_2),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            );
            assert_eq!(
                inactive.unwrap_err(),
                TransactionValidityError::Invalid(InvalidTransaction::Custom(
                    crate::extensions::ATTESTATION_CLEANUP_IN_PROGRESS_CODE
                ))
            );
        })
    }

    /// Same admission-time rejection while `CheckpointPruningStates` is still pending.
    #[test]
    fn prevalidate_rejects_commit_while_checkpoint_pruning_pending() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature,
            ));
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );
            CheckpointPruningStates::<Test>::insert(
                attestation.chain_key(),
                CheckpointPruningState {
                    stop_height: 5 * CHECKPOINT_BUCKET_SIZE,
                    next_pivot: CHECKPOINT_BUCKET_SIZE,
                },
            );

            let call = RuntimeCall::Attestation(crate::Call::commit_attestation { attestation });
            let info = call.get_dispatch_info();

            let res = PrevalidateAttestationCommit::<Test>::new().validate(
                RuntimeOrigin::signed(attestor.attestor_id),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            );
            assert_eq!(
                res.unwrap_err(),
                TransactionValidityError::Invalid(InvalidTransaction::Custom(
                    crate::extensions::ATTESTATION_CLEANUP_IN_PROGRESS_CODE
                ))
            );
        })
    }

    /// Regression test for ATTESTOR-V2-008: only *active attestors* get the shared
    /// `(chain_key, digest)` `provides` tag.
    ///
    /// The tag is derived purely from public chain data, so anyone can predict the digest honest
    /// attestors will produce next. Authorization is only checked in dispatch, so if prevalidation
    /// handed the tag out unconditionally, any funded account could reserve — or, with higher
    /// priority, evict — the single pool slot for that digest using a transaction guaranteed to
    /// fail, repeatedly delaying attestation progress. Both submissions below name the *same*
    /// digest; only the authorized one may claim the slot.
    #[test]
    fn prevalidate_tags_only_active_attestor_submissions() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);

            assert_ok!(Attestation::register_attestor(
                attestor.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor.attestor_id,
            ));
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor.public_key,
                attestor.signature,
            ));
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let attestation = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );
            let chain_key = attestation.chain_key();

            assert!(
                ActiveAttestors::<Test>::get(chain_key).contains(&attestor.attestor_id),
                "precondition: signer must be an active attestor"
            );
            assert!(
                !ActiveAttestors::<Test>::get(chain_key).contains(&ATTESTOR_2),
                "precondition: the impersonator must NOT be an active attestor"
            );

            let call = RuntimeCall::Attestation(crate::Call::commit_attestation {
                attestation: attestation.clone(),
            });
            let info = call.get_dispatch_info();

            // The legitimate attestor claims the slot for this digest.
            let authorized = PrevalidateAttestationCommit::<Test>::new()
                .validate(
                    RuntimeOrigin::signed(attestor.attestor_id),
                    &call,
                    &info,
                    0,
                    (),
                    &TxBaseImplication(call.clone()),
                    TransactionSource::External,
                )
                .expect("active attestor is admitted");
            assert!(
                !authorized.0.provides.is_empty(),
                "an active attestor must still claim the dedup slot"
            );

            // A non-attestor submitting the *same* attestation is admitted (it pays its fee in
            // dispatch) but must not be able to conflict with the submission above.
            let unauthorized = PrevalidateAttestationCommit::<Test>::new()
                .validate(
                    RuntimeOrigin::signed(ATTESTOR_2),
                    &call,
                    &info,
                    0,
                    (),
                    &TxBaseImplication(call.clone()),
                    TransactionSource::External,
                )
                .expect("non-active signers are still admitted, to pay fees in dispatch");
            assert!(
                unauthorized.0.provides.is_empty(),
                "an unauthorized submission must not claim the shared attestation slot"
            );

            // The two must not collide in the pool.
            assert!(
                authorized
                    .0
                    .provides
                    .iter()
                    .all(|tag| !unauthorized.0.provides.contains(tag)),
                "unauthorized submissions must not preempt the legitimate attestation's slot"
            );
        })
    }

    #[test]
    fn prevalidate_attestation_fails_duplicate() {
        ExtBuilder.build_and_execute(|| {
            let attestor_1 = Attestor::new(STASH_1, ATTESTOR_1);
            let attestor_2 = Attestor::new(STASH_2, ATTESTOR_2);

            // Register and activate attestors
            assert_ok!(Attestation::register_attestor(
                attestor_1.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor_1.attestor_id,
            ));
            assert_ok!(Attestation::register_attestor(
                attestor_2.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                attestor_2.attestor_id,
            ));

            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor_1.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor_1.public_key,
                attestor_1.signature,
            ));
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(attestor_2.attestor_id),
                SUPPORTED_CHAIN_KEY,
                attestor_2.public_key,
                attestor_2.signature,
            ));

            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            // Both signers: quorum is `2/3+1` of the *active* set, so two active attestors need
            // two signatures. This test is about duplicate rejection, not the threshold.
            let attestation = create_signed_attestation(
                vec![attestor_1.clone(), attestor_2.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );
            let chain_key = attestation.chain_key();
            let digest = attestation.digest();

            assert!(
                ActiveAttestors::<Test>::get(chain_key).contains(&attestor_1.attestor_id),
                "precondition: signer must be an active attestor"
            );
            assert!(
                !Attestations::<Test>::contains_key(chain_key, digest),
                "precondition: attestation must not already be on-chain"
            );

            // Simulates another attestor winning the submission race
            assert_ok!(Attestation::commit_attestation(
                attestor_1.attestor_origin.clone(),
                attestation
            ));

            assert!(
                Attestations::<Test>::contains_key(chain_key, digest),
                "precondition: original attestation must be present in storage"
            );

            // Second attestor submitting the same call should not reach the mempool
            let duplicate = create_signed_attestation(
                vec![attestor_2.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );

            let call = RuntimeCall::Attestation(crate::Call::commit_attestation {
                attestation: duplicate,
            });
            let info = call.get_dispatch_info();

            let res = PrevalidateAttestationCommit::<Test>::new().validate(
                RuntimeOrigin::signed(attestor_2.attestor_id),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            );

            assert_eq!(
                res.unwrap_err(),
                TransactionValidityError::Invalid(InvalidTransaction::Stale)
            );
        })
    }

    #[test]
    fn prevalidate_attestation_pays_fee_if_not_active_attestor() {
        ExtBuilder.build_and_execute(|| {
            let account = Attestor::new(STASH_1, ATTESTOR_1);

            let attestation = create_signed_attestation(
                vec![account.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );
            let chain_key = attestation.chain_key();
            let digest = attestation.digest();

            assert!(
                !ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&ATTESTOR_2),
                "precondition: signer must NOT be an active attestor"
            );
            assert!(
                !Attestations::<Test>::contains_key(chain_key, digest),
                "precondition: attestation must not already be on-chain"
            );

            let call = RuntimeCall::Attestation(crate::Call::commit_attestation {
                attestation: attestation.clone(),
            });
            let info = call.get_dispatch_info();

            let res = PrevalidateAttestationCommit::<Test>::new().validate(
                RuntimeOrigin::signed(account.attestor_id),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            );

            assert!(
                res.is_ok(),
                "Attestation from an invalid source must still be inserted into the mempool"
            );

            // ...but carries no `provides` tag, so it cannot occupy the pool slot a legitimate
            // attestation for this digest would use (ATTESTOR-V2-008).
            assert!(
                res.expect("checked ok above").0.provides.is_empty(),
                "an unauthorized submission must not be tagged with the shared attestation slot"
            );

            let res = Attestation::commit_attestation(
                account.attestor_origin.clone(),
                attestation.clone(),
            );

            assert!(
                res.is_err(),
                "Committing from an invalid source should fail at execution"
            );

            assert_eq!(
                res.unwrap_err().post_info.pays_fee,
                Pays::Yes,
                "Committing from an invalid source has a cost"
            );

            assert!(
                !Attestations::<Test>::contains_key(chain_key, digest),
                "postcondition: attestation must not have been committed on-chain"
            );
        })
    }

    /// Build the two submissions the slot-squatting scenario needs: a valid quorum attestation,
    /// and an invalid variant carrying the *same* digest.
    ///
    /// `digest()` covers only `(header_number, root, prev_digest)`, so corrupting the aggregate
    /// signature leaves the digest — and therefore the `provides` tag the old code derived from
    /// it — completely unchanged. That is the whole basis of the attack.
    fn valid_and_same_digest_forgery(
        attestors: Vec<Attestor>,
    ) -> (
        SignedAttestation<H256, mock::AccountId>,
        SignedAttestation<H256, mock::AccountId>,
    ) {
        let valid = create_signed_attestation(attestors, SUPPORTED_CHAIN_KEY, 0, None, None);
        let mut forged = valid.clone();
        // Any non-verifying aggregate works; zeroes are the clearest statement of intent.
        forged.signature = [0u8; 96];
        assert_eq!(
            valid.digest(),
            forged.digest(),
            "precondition: the forgery must address the same pool slot as the honest submission"
        );
        (valid, forged)
    }

    fn prevalidate(
        signer: mock::AccountId,
        attestation: &SignedAttestation<H256, mock::AccountId>,
    ) -> ValidTransaction {
        let call = RuntimeCall::Attestation(crate::Call::commit_attestation {
            attestation: attestation.clone(),
        });
        let info = call.get_dispatch_info();
        PrevalidateAttestationCommit::<Test>::new()
            .validate(
                RuntimeOrigin::signed(signer),
                &call,
                &info,
                0,
                (),
                &TxBaseImplication(call.clone()),
                TransactionSource::External,
            )
            .expect("prevalidation admits the transaction")
            .0
    }

    fn activate(attestor: &Attestor) {
        assert_ok!(Attestation::register_attestor(
            attestor.stash.clone(),
            SUPPORTED_CHAIN_KEY,
            attestor.attestor_id,
        ));
        assert_ok!(Attestation::attest(
            RuntimeOrigin::signed(attestor.attestor_id),
            SUPPORTED_CHAIN_KEY,
            attestor.public_key,
            attestor.signature,
        ));
    }

    /// An active attestor submitting an attestation whose aggregate signature does not verify is
    /// still admitted — it pays its fee in dispatch — but must not receive the `provides` tag.
    #[test]
    fn prevalidate_withholds_the_tag_from_an_unverifiable_signature() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            activate(&attestor);
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let (valid, forged) = valid_and_same_digest_forgery(vec![attestor.clone()]);

            assert!(
                prevalidate(attestor.attestor_id, &forged)
                    .provides
                    .is_empty(),
                "an attestation whose signature does not verify must not claim the slot"
            );
            assert!(
                !prevalidate(attestor.attestor_id, &valid)
                    .provides
                    .is_empty(),
                "control: the same attestor's valid submission still claims the slot"
            );
        })
    }

    /// The fix, stated as the property that matters: an invalid submission must not be able to
    /// occupy the pool slot the honest quorum submission needs. Both name the same digest, so
    /// before full prevalidation both received the same exclusive tag and conflicted — the
    /// attacker's arriving first was enough to keep the real attestation out.
    #[test]
    fn prevalidate_forgery_cannot_squat_the_honest_attestations_slot() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            activate(&attestor);
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let (valid, forged) = valid_and_same_digest_forgery(vec![attestor.clone()]);

            let squatter = prevalidate(attestor.attestor_id, &forged);
            let honest = prevalidate(attestor.attestor_id, &valid);

            assert!(
                !honest.provides.is_empty(),
                "the honest quorum submission must claim the slot"
            );
            assert!(
                honest
                    .provides
                    .iter()
                    .all(|tag| !squatter.provides.contains(tag)),
                "an invalid submission must not conflict with the honest attestation's slot"
            );
        })
    }

    /// Quorum is enforced at admission too, not just in dispatch: an aggregate that verifies but
    /// carries fewer signers than the threshold cannot reserve the slot either.
    #[test]
    fn prevalidate_withholds_the_tag_below_quorum() {
        ExtBuilder.build_and_execute(|| {
            let attestor_1 = Attestor::new(STASH_1, ATTESTOR_1);
            let attestor_2 = Attestor::new(STASH_2, ATTESTOR_2);
            activate(&attestor_1);
            activate(&attestor_2);

            // Written straight to storage: `set_target_sample_size` defers to the next epoch
            // (`PendingTargetSampleSize`), so the extrinsic would leave the mock's default of 1
            // in force and a single signer would legitimately be a quorum. With two active
            // attestors and a target of two the threshold is `2 * 2 / 3 + 1 == 2`.
            TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 2u32);
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));
            assert_eq!(
                ActiveAttestors::<Test>::get(SUPPORTED_CHAIN_KEY).len(),
                2,
                "precondition: both attestors must be active for the threshold to be 2"
            );

            // Signed by one of two: a genuine aggregate, just not a quorum.
            let under_quorum = create_signed_attestation(
                vec![attestor_1.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );

            assert!(
                prevalidate(attestor_1.attestor_id, &under_quorum)
                    .provides
                    .is_empty(),
                "a sub-quorum attestation must not claim the slot"
            );
        })
    }

    /// The full check set is pool-only. During block execution the tag is meaningless and dispatch
    /// re-validates anyway, so the expensive path is skipped — an `InBlock` submission is admitted
    /// without the aggregate signature check being run a second time.
    #[test]
    fn prevalidate_skips_the_full_check_set_in_block() {
        ExtBuilder.build_and_execute(|| {
            let attestor = Attestor::new(STASH_1, ATTESTOR_1);
            activate(&attestor);
            assert_ok!(Attestation::force_election(
                RuntimeOrigin::root(),
                SUPPORTED_CHAIN_KEY
            ));

            let (_, forged) = valid_and_same_digest_forgery(vec![attestor.clone()]);
            let call = RuntimeCall::Attestation(crate::Call::commit_attestation {
                attestation: forged,
            });
            let info = call.get_dispatch_info();

            let in_block = PrevalidateAttestationCommit::<Test>::new()
                .validate(
                    RuntimeOrigin::signed(attestor.attestor_id),
                    &call,
                    &info,
                    0,
                    (),
                    &TxBaseImplication(call.clone()),
                    TransactionSource::InBlock,
                )
                .expect("in-block submissions are admitted");

            assert!(
                !in_block.0.provides.is_empty(),
                "block execution keeps the cheap path: dispatch is what rejects this"
            );
        })
    }

    /// The race seen on mainnet: quorums for two heights form on the same anchor and both reach
    /// the pool. Once the lower one lands, the higher one no longer extends the latest digest and
    /// can only fail in dispatch, so it must be rejected before fees, both on pool revalidation
    /// and during block building.
    #[test]
    fn prevalidate_rejects_a_rival_built_on_a_superseded_anchor() {
        ExtBuilder.build_and_execute(|| {
            let (attestor, genesis) = setup_attesting_chain();
            System::set_block_number(System::block_number() + 1);
            let attestation = |header: u64, prev: &SignedAttestation<H256, u64>| {
                create_signed_attestation(
                    vec![attestor.clone()],
                    SUPPORTED_CHAIN_KEY,
                    header,
                    Some(prev.digest()),
                    Some(construct_fragment(
                        Some(prev.digest()),
                        RangeInclusive::new(prev.header_number() + 1, header - 1),
                    )),
                )
            };
            let validate = |attestation: &SignedAttestation<H256, u64>, source| {
                let call = RuntimeCall::Attestation(crate::Call::commit_attestation {
                    attestation: attestation.clone(),
                });
                let info = call.get_dispatch_info();
                PrevalidateAttestationCommit::<Test>::new()
                    .validate(
                        RuntimeOrigin::signed(attestor.attestor_id),
                        &call,
                        &info,
                        0,
                        (),
                        &TxBaseImplication(call.clone()),
                        source,
                    )
                    .map(|(valid, _, _)| valid)
            };

            let lower = attestation(10, &genesis);
            let rival = attestation(20, &genesis);
            assert!(
                !validate(&rival, TransactionSource::External)
                    .expect("both rivals are valid before either lands")
                    .provides
                    .is_empty(),
                "precondition: the rival passes full validation while its anchor is the latest"
            );

            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                lower.clone()
            ));

            for source in [TransactionSource::External, TransactionSource::InBlock] {
                assert_eq!(
                    validate(&rival, source).unwrap_err(),
                    TransactionValidityError::Invalid(InvalidTransaction::Stale),
                    "a rival on a superseded anchor must be dropped before fees ({source:?})"
                );
            }

            // Control: the same height built on the new head is admitted and commits.
            let rebuilt = attestation(20, &lower);
            assert!(!validate(&rebuilt, TransactionSource::External)
                .expect("a quorum on the latest digest is admitted")
                .provides
                .is_empty());
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                rebuilt
            ));
        })
    }
}

#[cfg(test)]
mod bls_key_uniqueness {
    //! Tests for the BLS-public-key uniqueness invariants introduced to close the
    //! "aliased BLS key collapses quorum" attack (Submission #3, gist
    //! https://gist.github.com/f00dat/e6cb92ff376317d035e372d3fb53e851).
    //!
    //! The bug: `start_attesting` only checked the proof-of-possession for the supplied BLS
    //! pubkey, so multiple controller accounts could register the *same* BLS pubkey with
    //! the same valid PoP. BLS aggregation being linear means one private key holder can
    //! satisfy threshold-of-N by replaying their signature `N` times in the aggregate.

    use super::*;
    use attestor_primitives::Attestor as AttestorRecord;

    const OTHER_CHAIN_KEY: ChainKey = 42;

    /// Insert a fully-activated attestor directly into storage so we can simulate
    /// pre-`v3` state (where duplicate BLS keys could exist) without going through
    /// `start_attesting`, which now rejects duplicates.
    fn insert_active_attestor_raw(
        chain_key: ChainKey,
        stash: AccountId,
        attestor_id: AccountId,
        bls_public_key: BlsPublicKey,
    ) {
        Attestors::<Test>::insert(
            chain_key,
            attestor_id,
            AttestorRecord {
                bls_public_key: Some(bls_public_key),
                status: AttestorStatus::Active,
                stash,
            },
        );
        ActiveAttestors::<Test>::mutate(chain_key, |active| {
            if !active.contains(&attestor_id) {
                active.push(attestor_id);
            }
        });
    }

    #[test]
    fn second_attestor_cannot_reuse_bls_key_on_same_chain() {
        ExtBuilder.build_and_execute(|| {
            let att1 = Attestor::new(STASH_1, ATTESTOR_1);
            let att2 = Attestor::new(STASH_2, ATTESTOR_2);

            assert_ok!(Attestation::register_attestor(
                att1.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                att1.attestor_id,
            ));
            assert_ok!(Attestation::register_attestor(
                att2.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                att2.attestor_id,
            ));

            // att1 claims its (unique) BLS key.
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(att1.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att1.public_key,
                att1.signature,
            ));
            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, att1.public_key),
                Some(att1.attestor_id)
            );

            // The uniqueness gate is what stops this, and it is still needed after the proof of
            // possession became identity-bound: binding stops someone *copying* a proof, not the
            // holder of a key minting a correctly-bound proof for a second account they control.
            // So mint a genuinely valid proof for att2 over att1's key — the case binding cannot
            // catch — and require `BlsKeyAlreadyRegistered` to catch it.
            let minted_for_att2 = att1.pop_for(SUPPORTED_CHAIN_KEY, att2.attestor_id);
            assert_noop!(
                Attestation::attest(
                    RuntimeOrigin::signed(att2.attestor_id),
                    SUPPORTED_CHAIN_KEY,
                    att1.public_key,
                    minted_for_att2,
                ),
                Error::<Test>::BlsKeyAlreadyRegistered
            );

            // Rejected: `att1.public_key` still owned by att1 only; att2 never registered its
            // own `att2.public_key` either.
            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, att1.public_key),
                Some(att1.attestor_id)
            );
            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, att2.public_key),
                None
            );
            assert_eq!(
                Attestation::attestors(SUPPORTED_CHAIN_KEY, ATTESTOR_2)
                    .unwrap()
                    .bls_public_key,
                None
            );
        })
    }

    /// The attack the identity binding exists to stop.
    ///
    /// The proof of possession travels in the clear as an argument of the public `attest`
    /// extrinsic. Before it was bound to a claimant, anyone who had seen a victim's registration
    /// could replay that proof under their own controller account and take `BlsKeyOwner` for a key
    /// they do not hold — front-running the victim, who is then locked out with
    /// `BlsKeyAlreadyRegistered` forever.
    ///
    /// Note the ordering: the attacker registers *first*. The pre-existing uniqueness test has the
    /// victim claim the key first, so `BlsKeyAlreadyRegistered` masked this path.
    #[test]
    fn a_copied_proof_of_possession_cannot_claim_another_controllers_key() {
        ExtBuilder.build_and_execute(|| {
            let victim = Attestor::new(STASH_1, ATTESTOR_1);
            let attacker = Attestor::new(STASH_2, ATTESTOR_2);

            for att in [&victim, &attacker] {
                assert_ok!(Attestation::register_attestor(
                    att.stash.clone(),
                    SUPPORTED_CHAIN_KEY,
                    att.attestor_id,
                ));
            }

            // Lifted verbatim off the wire: the victim's key and the victim's proof.
            assert_noop!(
                Attestation::attest(
                    RuntimeOrigin::signed(attacker.attestor_id),
                    SUPPORTED_CHAIN_KEY,
                    victim.public_key,
                    victim.signature,
                ),
                Error::<Test>::InvalidProofOfPossession
            );
            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, victim.public_key),
                None,
                "the squatter must not own a key it cannot sign with"
            );

            // And the victim is not locked out: their own registration still succeeds.
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(victim.attestor_id),
                SUPPORTED_CHAIN_KEY,
                victim.public_key,
                victim.signature,
            ));
            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, victim.public_key),
                Some(victim.attestor_id)
            );
        })
    }

    /// A proof is bound to one claimant on one chain. Neither coordinate may be varied.
    #[test]
    fn a_proof_of_possession_does_not_transfer_across_identity_or_chain() {
        ExtBuilder.build_and_execute(|| {
            let att = Attestor::new(STASH_1, ATTESTOR_1);
            assert_ok!(Attestation::register_attestor(
                att.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                att.attestor_id,
            ));

            // Right key, right chain, wrong claimant.
            assert_noop!(
                Attestation::attest(
                    RuntimeOrigin::signed(att.attestor_id),
                    SUPPORTED_CHAIN_KEY,
                    att.public_key,
                    att.pop_for(SUPPORTED_CHAIN_KEY, ATTESTOR_2),
                ),
                Error::<Test>::InvalidProofOfPossession
            );

            // Right key, right claimant, wrong chain.
            assert_noop!(
                Attestation::attest(
                    RuntimeOrigin::signed(att.attestor_id),
                    SUPPORTED_CHAIN_KEY,
                    att.public_key,
                    att.pop_for(SUPPORTED_CHAIN_KEY + 1, att.attestor_id),
                ),
                Error::<Test>::InvalidProofOfPossession
            );

            // The correctly-bound proof still works, so the rejections above are the binding
            // doing its job and not the whole path being broken.
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(att.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att.public_key,
                att.pop_for(SUPPORTED_CHAIN_KEY, att.attestor_id),
            ));
        })
    }

    #[test]
    fn same_bls_key_allowed_on_different_chains() {
        ExtBuilder.build_and_execute(|| {
            // The supported-chains pallet under the mock only registers SUPPORTED_CHAIN_KEY.
            // We can't go through `attest` for a non-supported chain, so we register the
            // attestor on the supported chain and assert that `BlsKeyOwner` is keyed
            // *per chain* by writing an owner for OTHER_CHAIN_KEY directly and showing it
            // does not conflict with a same-key registration on SUPPORTED_CHAIN_KEY.
            let att1 = Attestor::new(STASH_1, ATTESTOR_1);

            // Pre-seed a same-key owner on a different chain.
            BlsKeyOwner::<Test>::insert(OTHER_CHAIN_KEY, att1.public_key, ATTESTOR_2);

            assert_ok!(Attestation::register_attestor(
                att1.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                att1.attestor_id,
            ));
            // Same BLS key on the supported chain must succeed (uniqueness is per-chain).
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(att1.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att1.public_key,
                att1.signature,
            ));

            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, att1.public_key),
                Some(ATTESTOR_1)
            );
            assert_eq!(
                BlsKeyOwner::<Test>::get(OTHER_CHAIN_KEY, att1.public_key),
                Some(ATTESTOR_2)
            );
        })
    }

    #[test]
    fn idle_attestor_can_rotate_to_different_bls_key() {
        ExtBuilder.build_and_execute(|| {
            let att_old = Attestor::new(STASH_1, ATTESTOR_1);
            let att_new = Attestor::new(STASH_1, ATTESTOR_1);

            assert_ok!(Attestation::register_attestor(
                att_old.stash.clone(),
                SUPPORTED_CHAIN_KEY,
                att_old.attestor_id,
            ));

            // First registration claims `att_old.public_key`.
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(att_old.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att_old.public_key,
                att_old.signature,
            ));

            // Force idle status so a rotation is allowed by the pallet.
            Attestors::<Test>::mutate(SUPPORTED_CHAIN_KEY, att_old.attestor_id, |maybe_attestor| {
                if let Some(attestor) = maybe_attestor {
                    attestor.status = AttestorStatus::Idle;
                }
            });

            // Re-attest with a different BLS key on the same controller.
            assert_ok!(Attestation::attest(
                RuntimeOrigin::signed(att_new.attestor_id),
                SUPPORTED_CHAIN_KEY,
                att_new.public_key,
                att_new.signature,
            ));

            // Old key must have been released from the owner map.
            assert!(!BlsKeyOwner::<Test>::contains_key(
                SUPPORTED_CHAIN_KEY,
                att_old.public_key
            ));
            assert_eq!(
                BlsKeyOwner::<Test>::get(SUPPORTED_CHAIN_KEY, att_new.public_key),
                Some(ATTESTOR_1)
            );
        })
    }

    #[test]
    fn validate_attestation_rejects_duplicate_bls_keys_in_attestor_set() {
        // This simulates pre-`v3` storage: three distinct controllers, all aliased to the
        // same BLS key. One BLS private key signs the message once and the signature is
        // replayed three times into the aggregate; without validation-time dedup this
        // would pass aggregate verification (`3*s*H(m)` verifies under `3*k`).
        ExtBuilder.build_and_execute(|| {
            let signer = Attestor::new(STASH_1, ATTESTOR_1);

            // Push the chain into a "3-of-N" regime so the threshold actually requires
            // three independent signers and `MajorityNotReached` doesn't fire first.
            TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 3u32);

            // Three controller accounts sharing the same BLS pubkey.
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_1, ATTESTOR_1, signer.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_2, ATTESTOR_2, signer.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_3, ATTESTOR_3, signer.public_key);

            // Build an attestation listing all three controllers, signed once by `signer`
            // and replayed three times into the aggregate.
            let attestation_inner = AttestationPrimitive {
                chain_key: SUPPORTED_CHAIN_KEY,
                header_number: 10,
                header_hash: H256::random(),
                root: H256::from([0; 32]),
                prev_digest: None,
            };
            let raw_sig = signer.sign(&attestation_inner.serialize());
            let bls_sig =
                bls_signatures::Signature::from_bytes(&raw_sig[..]).expect("valid bls sig");
            let aggregated = bls_signatures::aggregate(&[bls_sig, bls_sig, bls_sig])
                .expect("aggregation succeeds for repeated signatures");
            let signed = SignedAttestation {
                attestation: attestation_inner,
                signature: aggregated.as_bytes()[..]
                    .try_into()
                    .expect("96-byte signature"),
                attestors: vec![ATTESTOR_1, ATTESTOR_2, ATTESTOR_3],
                continuity_proof: construct_fragment(None, RangeInclusive::new(1, 9)),
            };

            // Without the dedup check this attestation would verify and pass.
            assert_noop!(
                Attestation::validate_attestation(SUPPORTED_CHAIN_KEY, &signed),
                Error::<Test>::InsufficientUniqueSigners
            );
        })
    }

    #[test]
    fn validate_attestation_happy_path_with_three_distinct_keys() {
        ExtBuilder.build_and_execute(|| {
            let att1 = Attestor::new(STASH_1, ATTESTOR_1);
            let att2 = Attestor::new(STASH_2, ATTESTOR_2);
            let att3 = Attestor::new(STASH_3, ATTESTOR_3);

            TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 3u32);

            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_1, ATTESTOR_1, att1.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_2, ATTESTOR_2, att2.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_3, ATTESTOR_3, att3.public_key);

            // Use the chain's genesis block number (0) so the continuity check accepts an
            // empty proof; we're isolating the BLS-key uniqueness/threshold path here.
            let signed = create_signed_attestation(
                vec![att1.clone(), att2.clone(), att3.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );

            assert_ok!(Attestation::validate_attestation(
                SUPPORTED_CHAIN_KEY,
                &signed
            ));
        })
    }

    /// Raw `attestation.attestors` lists an attestor that is *not* in `ActiveAttestors`
    /// (e.g. retired or never-activated). The threshold counts active-only, but a naive
    /// `gather_attestor_public_keys` over the raw vec would still pull that BLS key in via
    /// `Attestors`/`RetiredAttestorBlsKeys` and aggregate it. `validate_attestation` must
    /// instead aggregate over the *active* eligible set so the threshold-counted set and the
    /// BLS-aggregated set agree.
    #[test]
    fn validate_attestation_ignores_non_active_attestor_id_in_raw_list() {
        ExtBuilder.build_and_execute(|| {
            let att1 = Attestor::new(STASH_1, ATTESTOR_1);
            let att2 = Attestor::new(STASH_2, ATTESTOR_2);
            let ghost = Attestor::new(STASH_3, ATTESTOR_3);

            TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 3u32);

            // Two real active attestors.
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_1, ATTESTOR_1, att1.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_2, ATTESTOR_2, att2.public_key);

            // `ghost` has an `Attestors` row with a resolvable BLS key but is intentionally
            // *not* added to `ActiveAttestors` — simulates a freshly-retired or chilled
            // attestor whose key is still queryable.
            Attestors::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                ATTESTOR_3,
                AttestorRecord {
                    bls_public_key: Some(ghost.public_key),
                    status: AttestorStatus::Idle,
                    stash: STASH_3,
                },
            );

            // A third active member (never a signer) keeps the quorum at 3 while only two of
            // the listed attestors are eligible. Without it the two real actives would be their
            // own quorum and the threshold check could not fire.
            pad_active_attestors(SUPPORTED_CHAIN_KEY, 3);

            // Build an attestation listing all three (active + active + ghost) and a real
            // 3-signer aggregate. Pre-fix: gather pulled `ghost`'s key, threshold of 3
            // satisfied by active-set count of 2 → mismatch but signature still verified.
            // Post-fix: gather only uses the active eligible set (size 2) → below threshold.
            let attestation_inner = AttestationPrimitive {
                chain_key: SUPPORTED_CHAIN_KEY,
                header_number: 0,
                header_hash: H256::random(),
                root: H256::from([0; 32]),
                prev_digest: None,
            };
            let msg = attestation_inner.serialize();
            let sig1 = bls_signatures::Signature::from_bytes(&att1.sign(&msg)[..]).unwrap();
            let sig2 = bls_signatures::Signature::from_bytes(&att2.sign(&msg)[..]).unwrap();
            let sig_ghost = bls_signatures::Signature::from_bytes(&ghost.sign(&msg)[..]).unwrap();
            let aggregated = bls_signatures::aggregate(&[sig1, sig2, sig_ghost]).unwrap();

            let signed = SignedAttestation {
                attestation: attestation_inner,
                signature: aggregated.as_bytes()[..].try_into().unwrap(),
                attestors: vec![ATTESTOR_1, ATTESTOR_2, ATTESTOR_3],
                continuity_proof: construct_fragment(None, RangeInclusive::new(1, 0)),
            };

            assert_noop!(
                Attestation::validate_attestation(SUPPORTED_CHAIN_KEY, &signed),
                Error::<Test>::MajorityNotReached
            );
        })
    }

    /// Raw `attestation.attestors` contains a duplicate `AccountId`. The threshold check
    /// dedupes via `BTreeSet`, but a naive `gather_attestor_public_keys` over the raw vec
    /// would double-aggregate that attestor's BLS key. `validate_attestation` must gather
    /// from the deduplicated eligible set so this case can't slip past the BLS-key dedup
    /// fallback either.
    #[test]
    fn validate_attestation_ignores_duplicate_attestor_id_in_raw_list() {
        ExtBuilder.build_and_execute(|| {
            let att1 = Attestor::new(STASH_1, ATTESTOR_1);
            let att2 = Attestor::new(STASH_2, ATTESTOR_2);
            let att3 = Attestor::new(STASH_3, ATTESTOR_3);

            TargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 3u32);

            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_1, ATTESTOR_1, att1.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_2, ATTESTOR_2, att2.public_key);
            insert_active_attestor_raw(SUPPORTED_CHAIN_KEY, STASH_3, ATTESTOR_3, att3.public_key);

            // Real 3-signer aggregate (each key signs once).
            let signed_clean = create_signed_attestation(
                vec![att1.clone(), att2.clone(), att3.clone()],
                SUPPORTED_CHAIN_KEY,
                0,
                None,
                None,
            );

            // Splice a duplicate `ATTESTOR_1` into the raw attestor list. Aggregate signature
            // is unchanged — same three independent signers. With the fix, the duplicate is
            // dropped by the active-set BTreeSet before key gather, so the aggregate matches.
            let mut tampered = signed_clean.clone();
            tampered.attestors = vec![ATTESTOR_1, ATTESTOR_1, ATTESTOR_2, ATTESTOR_3];

            assert_ok!(Attestation::validate_attestation(
                SUPPORTED_CHAIN_KEY,
                &tampered
            ));
        })
    }
}

/// Regression: `set_target_sample_size` must reject unsupported chain_keys (like its peers
/// `set_chain_attestation_interval` and `set_max_catchup`), and `apply_interval_updates` must
/// `drain` pending entries so nothing leaks across epochs.
mod set_target_sample_size_supported_chain_and_drain {
    use super::*;
    use frame_support::assert_noop;

    const UNSUPPORTED_CHAIN_KEY: ChainKey = 999;

    #[test]
    fn set_target_sample_size_rejects_unsupported_chain_key() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                Attestation::set_target_sample_size(
                    RuntimeOrigin::root(),
                    UNSUPPORTED_CHAIN_KEY,
                    7
                ),
                Error::<Test>::ChainNotSupported
            );
            // And the pending entry didn't slip past the failed dispatch.
            assert!(PendingTargetSampleSize::<Test>::get(UNSUPPORTED_CHAIN_KEY).is_none());
        })
    }

    #[test]
    fn apply_interval_updates_drains_all_pending_entries() {
        ExtBuilder.build_and_execute(|| {
            // Seed pending entries directly under multiple keys — bypassing the setter, which
            // simulates what could happen historically before the chain-supported guard, or
            // after a chain is removed but pending entries remain.
            PendingAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 7);
            PendingAttestationInterval::<Test>::insert(UNSUPPORTED_CHAIN_KEY, 9);

            PendingTargetSampleSize::<Test>::insert(SUPPORTED_CHAIN_KEY, 3);
            PendingTargetSampleSize::<Test>::insert(UNSUPPORTED_CHAIN_KEY, 5);

            PendingMaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 11);
            PendingMaxCatchup::<Test>::insert(UNSUPPORTED_CHAIN_KEY, 13);

            Attestation::apply_interval_updates();

            // Every pending map drained — including entries for chain_keys not present in
            // SupportedChains. Under the previous bounded-clear, the surplus entries leaked.
            assert_eq!(PendingAttestationInterval::<Test>::iter().count(), 0);
            assert_eq!(PendingTargetSampleSize::<Test>::iter().count(), 0);
            assert_eq!(PendingMaxCatchup::<Test>::iter().count(), 0);
        });
    }
}

// --- Write-ability attestor EVM address self-registration (audit P2-8 groundwork) -----------------

/// Produce a `(proof, address)` pair for the write-ability EVM registration: sign `digest` with a
/// deterministic secp256k1 key derived from `seed` and recover the address the pallet will see.
fn evm_registration_proof(seed: u8, digest: &[u8; 32]) -> ([u8; 65], sp_core::H160) {
    let pair = sp_core::ecdsa::Pair::from_seed(&[seed; 32]);
    let proof: [u8; 65] = pair.sign_prehashed(digest).0;
    let address = Attestation::recover_evm_address(&proof, digest)
        .expect("a real signature must recover to an address");
    (proof, address)
}

#[test]
fn set_attestor_evm_address_registers_and_indexes() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        let digest = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof, address) = evm_registration_proof(7, &digest);

        assert_ok!(Attestation::set_attestor_evm_address(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            address,
            proof
        ));

        assert_eq!(
            AttestorEvmAddress::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            Some(address)
        );
        assert_eq!(
            EvmAddressOwner::<Test>::get(SUPPORTED_CHAIN_KEY, address),
            Some(ATTESTOR_1)
        );
        System::assert_has_event(
            crate::Event::AttestorEvmAddressRegistered(SUPPORTED_CHAIN_KEY, ATTESTOR_1, address)
                .into(),
        );
    })
}

#[test]
fn set_attestor_evm_address_rejects_wrong_claimed_address() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        let digest = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof, address) = evm_registration_proof(7, &digest);

        // Tamper the claimed address so it no longer matches the recovered signer.
        let mut wrong = address;
        wrong.0[0] ^= 0xff;
        assert_noop!(
            Attestation::set_attestor_evm_address(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                wrong,
                proof
            ),
            Error::<Test>::InvalidEvmProofOfPossession
        );
    })
}

#[test]
fn set_attestor_evm_address_rejects_proof_bound_to_other_chain() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        // Sign the digest for a DIFFERENT chain key; the address is the key's true address, but the
        // proof will recover to a different address when checked against this chain's digest.
        let other_digest = Attestation::evm_registration_digest(999, &ATTESTOR_1);
        let (proof, address) = evm_registration_proof(7, &other_digest);

        assert_noop!(
            Attestation::set_attestor_evm_address(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                address,
                proof
            ),
            Error::<Test>::InvalidEvmProofOfPossession
        );
    })
}

#[test]
fn set_attestor_evm_address_rejects_non_attestor() {
    ExtBuilder.build_and_execute(|| {
        // ATTESTOR_1 is never registered.
        let digest = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof, address) = evm_registration_proof(7, &digest);
        assert_noop!(
            Attestation::set_attestor_evm_address(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                address,
                proof
            ),
            Error::<Test>::AddressNotAttestor
        );
    })
}

#[test]
fn set_attestor_evm_address_rejects_zero_address() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert_noop!(
            Attestation::set_attestor_evm_address(
                RuntimeOrigin::signed(ATTESTOR_1),
                SUPPORTED_CHAIN_KEY,
                sp_core::H160::zero(),
                [0u8; 65]
            ),
            Error::<Test>::ZeroEvmAddress
        );
    })
}

#[test]
fn set_attestor_evm_address_rejects_duplicate_across_attestors() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_2),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_2
        ));

        // Both attestors present a proof from the SAME EVM key (seed 7) — each over its own digest,
        // both recovering to the same address. The first claims it; the second is rejected.
        let digest1 = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof1, address) = evm_registration_proof(7, &digest1);
        assert_ok!(Attestation::set_attestor_evm_address(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            address,
            proof1
        ));

        let digest2 = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_2);
        let (proof2, address2) = evm_registration_proof(7, &digest2);
        assert_eq!(
            address2, address,
            "same key must recover to the same address"
        );
        assert_noop!(
            Attestation::set_attestor_evm_address(
                RuntimeOrigin::signed(ATTESTOR_2),
                SUPPORTED_CHAIN_KEY,
                address2,
                proof2
            ),
            Error::<Test>::EvmAddressAlreadyRegistered
        );
    })
}

#[test]
fn set_attestor_evm_address_rotation_clears_old_owner() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        let digest = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof_x, addr_x) = evm_registration_proof(7, &digest);
        let (proof_y, addr_y) = evm_registration_proof(8, &digest);
        assert_ne!(addr_x, addr_y);

        assert_ok!(Attestation::set_attestor_evm_address(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            addr_x,
            proof_x
        ));
        // Rotate to a new address.
        assert_ok!(Attestation::set_attestor_evm_address(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            addr_y,
            proof_y
        ));

        assert_eq!(
            AttestorEvmAddress::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            Some(addr_y)
        );
        assert_eq!(
            EvmAddressOwner::<Test>::get(SUPPORTED_CHAIN_KEY, addr_x),
            None
        );
        assert_eq!(
            EvmAddressOwner::<Test>::get(SUPPORTED_CHAIN_KEY, addr_y),
            Some(ATTESTOR_1)
        );
    })
}

#[test]
fn unregister_attestor_clears_evm_address() {
    ExtBuilder.build_and_execute(|| {
        assert_ok!(Attestation::register_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));
        let digest = Attestation::evm_registration_digest(SUPPORTED_CHAIN_KEY, &ATTESTOR_1);
        let (proof, address) = evm_registration_proof(7, &digest);
        assert_ok!(Attestation::set_attestor_evm_address(
            RuntimeOrigin::signed(ATTESTOR_1),
            SUPPORTED_CHAIN_KEY,
            address,
            proof
        ));

        assert_ok!(Attestation::unregister_attestor(
            RuntimeOrigin::signed(STASH_1),
            SUPPORTED_CHAIN_KEY,
            ATTESTOR_1
        ));

        assert_eq!(
            AttestorEvmAddress::<Test>::get(SUPPORTED_CHAIN_KEY, ATTESTOR_1),
            None
        );
        assert_eq!(
            EvmAddressOwner::<Test>::get(SUPPORTED_CHAIN_KEY, address),
            None
        );
    })
}

/// `register_chain` ⇒ `on_register_chain` must reject zero-valued attestation parameters that
/// would otherwise brick `commit_attestation` weight calculation (division by zero in
/// `proof_len / checkpoint_width`). Mirrors the per-setter `ensure! > 0` checks so registration
/// can't slip a bad config past them.
mod on_register_chain_rejects_zero {
    use super::*;
    use attestor_primitives::ChainEncodingVersion;
    use frame_support::assert_noop;
    use sp_runtime::DispatchError;

    // The mock's `ExtBuilder` pre-registers one chain at key 1, so the chain key created by the
    // helper `register()` lands at 2.
    const CHAIN_KEY: u64 = 2;

    // Registers a supported chain with the given attestation parameters, leaving the others as defaults if `None`.
    fn register(
        target_sample_size: Option<u32>,
        chain_attestation_interval: Option<u64>,
        attestation_checkpoint_interval: Option<u32>,
        max_attestors: Option<u32>,
        max_invulnerables: Option<u32>,
    ) -> sp_runtime::DispatchResult {
        // Distinct (chain_id, chain_name) per call so each test starts from a clean slot.
        SupportedChains::register_chain(
            RuntimeOrigin::root(),
            9_999,
            "ZeroParamReject".to_string(),
            target_sample_size,
            chain_attestation_interval,
            attestation_checkpoint_interval,
            max_attestors,
            max_invulnerables,
            None,
            ChainEncodingVersion::V1,
            None,
        )
    }

    #[test]
    fn target_sample_size_zero_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                register(Some(0), None, None, None, None),
                DispatchError::Other("InvalidTargetSampleSize")
            );
        })
    }

    #[test]
    fn chain_attestation_interval_zero_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                register(None, Some(0), None, None, None),
                DispatchError::Other("InvalidAttestationInterval")
            );
        })
    }

    #[test]
    fn chain_attestation_interval_above_ceiling_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            let ceiling = <Test as crate::Config>::MaxChainAttestationInterval::get();
            assert_noop!(
                register(None, Some(ceiling + 1), None, None, None),
                DispatchError::Other("InvalidAttestationInterval")
            );
        })
    }

    #[test]
    fn chain_attestation_interval_above_max_catchup_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            let max_catchup = <Test as crate::Config>::DefaultMaxCatchup::get() as u64;
            assert_noop!(
                register(None, Some(max_catchup + 1), None, None, None),
                DispatchError::Other("InvalidAttestationInterval")
            );
            assert_ok!(register(None, Some(max_catchup), None, None, None));
        })
    }

    #[test]
    fn attestation_checkpoint_interval_zero_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                register(None, None, Some(0), None, None),
                DispatchError::Other("InvalidAttestationsPerCheckpoint")
            );
        })
    }

    #[test]
    fn max_attestors_zero_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                register(None, None, None, Some(0), None),
                DispatchError::Other("InvalidMaxAttestors")
            );
        })
    }

    #[test]
    fn max_attestors_above_ceiling_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            let over_ceiling = <Test as crate::Config>::MaxAttestationNodes::get() + 1;
            assert_noop!(
                register(None, None, None, Some(over_ceiling), None),
                DispatchError::Other("InvalidMaxAttestors")
            );
        })
    }

    #[test]
    fn max_invulnerables_zero_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            assert_noop!(
                register(None, None, None, None, Some(0)),
                DispatchError::Other("InvalidMaxInvulnerables")
            );
        })
    }

    #[test]
    fn max_invulnerables_above_ceiling_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            let over_ceiling = <Test as crate::Config>::MaxAttestationNodes::get() + 1;
            assert_noop!(
                register(None, None, None, None, Some(over_ceiling)),
                DispatchError::Other("InvalidMaxInvulnerables")
            );
        })
    }

    #[test]
    fn attestation_checkpoint_interval_above_ceiling_is_rejected() {
        ExtBuilder.build_and_execute(|| {
            let ceiling = <Test as crate::Config>::MaxAttestationCheckpointInterval::get();
            assert_noop!(
                register(None, None, Some(ceiling + 1), None, None),
                DispatchError::Other("InvalidAttestationsPerCheckpoint")
            );
        })
    }

    #[test]
    fn all_none_is_accepted_uses_defaults() {
        ExtBuilder.build_and_execute(|| {
            assert!(register(None, None, None, None, None).is_ok());

            // `on_register_chain` writes the per-chain config directly (not via `Pending*` maps —
            // those only carry operator updates between epoch boundaries). When every param is
            // `None`, each entry must equal the runtime-config default.
            assert_eq!(
                TargetSampleSize::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::DefaultTargetSampleSize::get()
            );
            assert_eq!(
                ChainAttestationInterval::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::DefaultAttestationInterval::get()
            );
            assert_eq!(
                AttestationCheckpointInterval::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::DefaultAttestationsPerCheckpoint::get()
            );
            assert_eq!(
                MaxAttestors::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::MaxAttestationNodes::get()
            );
            assert_eq!(
                MaxInvulnerables::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::MaxAttestationNodes::get()
            );
            assert_eq!(
                AttestationChainGenesisBlockNumber::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::DefaultAttestationChainGenesisBlockNumber::get()
            );
        })
    }

    #[test]
    fn all_positive_is_accepted() {
        // Use distinct values per param so each storage entry can only match the one it was
        // registered with (no accidental cross-pollination between e.g. `TargetSampleSize` and
        // `ChainAttestationInterval`).
        const TARGET_SAMPLE_SIZE: u32 = 3;
        const CHAIN_ATTESTATION_INTERVAL: u64 = 10;
        const ATTESTATION_CHECKPOINT_INTERVAL: u32 = 5;
        const MAX_ATTESTORS: u32 = 7;
        const MAX_INVULNERABLES: u32 = 9;

        ExtBuilder.build_and_execute(|| {
            assert!(register(
                Some(TARGET_SAMPLE_SIZE),
                Some(CHAIN_ATTESTATION_INTERVAL),
                Some(ATTESTATION_CHECKPOINT_INTERVAL),
                Some(MAX_ATTESTORS),
                Some(MAX_INVULNERABLES),
            )
            .is_ok());

            // Explicit `Some(_)` values land in storage verbatim for every param now that
            // `max_attestors`/`max_invulnerables` are validated the same way as the rest.
            assert_eq!(TargetSampleSize::<Test>::get(CHAIN_KEY), TARGET_SAMPLE_SIZE);
            assert_eq!(
                ChainAttestationInterval::<Test>::get(CHAIN_KEY),
                CHAIN_ATTESTATION_INTERVAL
            );
            assert_eq!(
                AttestationCheckpointInterval::<Test>::get(CHAIN_KEY),
                ATTESTATION_CHECKPOINT_INTERVAL
            );
            assert_eq!(MaxAttestors::<Test>::get(CHAIN_KEY), MAX_ATTESTORS);
            assert_eq!(MaxInvulnerables::<Test>::get(CHAIN_KEY), MAX_INVULNERABLES);
            assert_eq!(
                AttestationChainGenesisBlockNumber::<Test>::get(CHAIN_KEY),
                <Test as crate::Config>::DefaultAttestationChainGenesisBlockNumber::get()
            );
        })
    }
}

/// Tests for the monotonic-height guard (`check_duplicate`) and the attestor-count bound
/// (`attestors_within_bound`) added by the audit hardening pass. These exercise the pure
/// validation helpers directly (no BLS aggregation needed) since both the on-chain
/// `validate_attestation` path and the txpool prevalidation extension route through them.
mod audit_attestation_bounds {
    use super::*;
    use attestor_primitives::AttestationData as AttestationPrimitive;

    /// Minimal `SignedAttestation` with `attestors.len() == n` and the given height. The
    /// signature / continuity proof are irrelevant to `check_duplicate` and
    /// `attestors_within_bound`, which never inspect them.
    fn attestation_with(
        chain_key: ChainKey,
        header_number: u64,
        n_attestors: usize,
    ) -> SignedAttestation<H256, mock::AccountId> {
        let attestation = AttestationPrimitive {
            chain_key,
            header_number,
            header_hash: H256::zero(),
            root: H256::zero(),
            prev_digest: None,
        };
        SignedAttestation {
            attestation,
            signature: [0u8; core::mem::size_of::<BlsSignature>()],
            attestors: (0..n_attestors as u64)
                .map(|i| i as mock::AccountId)
                .collect(),
            continuity_proof: Default::default(),
        }
    }

    #[test]
    fn attestors_within_bound_respects_per_chain_max() {
        ExtBuilder.build_and_execute(|| {
            MaxAttestors::<Test>::insert(SUPPORTED_CHAIN_KEY, 3);

            // At or below the ceiling => within bound.
            assert!(Attestation::attestors_within_bound(
                SUPPORTED_CHAIN_KEY,
                &attestation_with(SUPPORTED_CHAIN_KEY, 10, 3)
            ));
            assert!(Attestation::attestors_within_bound(
                SUPPORTED_CHAIN_KEY,
                &attestation_with(SUPPORTED_CHAIN_KEY, 10, 1)
            ));

            // Above the ceiling => rejected.
            assert!(!Attestation::attestors_within_bound(
                SUPPORTED_CHAIN_KEY,
                &attestation_with(SUPPORTED_CHAIN_KEY, 10, 4)
            ));
        })
    }

    #[test]
    fn check_duplicate_rejects_non_monotonic_height() {
        ExtBuilder.build_and_execute(|| {
            // Last accepted attestation height for the chain is 100.
            LastDigest::<Test>::insert(SUPPORTED_CHAIN_KEY, (100u64, H256::zero()));

            // Equal height => non-monotonic, rejected.
            assert!(Attestation::check_duplicate(&attestation_with(
                SUPPORTED_CHAIN_KEY,
                100,
                1
            )));
            // Lower height => rejected.
            assert!(Attestation::check_duplicate(&attestation_with(
                SUPPORTED_CHAIN_KEY,
                99,
                1
            )));
            // Strictly higher => accepted (not a duplicate).
            assert!(!Attestation::check_duplicate(&attestation_with(
                SUPPORTED_CHAIN_KEY,
                101,
                1
            )));
        })
    }

    #[test]
    fn check_duplicate_first_attestation_allowed_when_no_last_digest() {
        ExtBuilder.build_and_execute(|| {
            // No LastDigest / LastCheckpoint set => any height is fresh.
            assert!(!Attestation::check_duplicate(&attestation_with(
                SUPPORTED_CHAIN_KEY,
                1,
                1
            )));
        })
    }
}

fn build_chain_genesis(configuration: attestor_primitives::AttestationChainConfiguration) {
    build_chain_genesis_with_policies(configuration, vec![]);
}

fn build_chain_genesis_with_policies(
    configuration: attestor_primitives::AttestationChainConfiguration,
    election_policies: Vec<(ChainKey, AttestorElectionPolicy)>,
) -> sp_io::TestExternalities {
    use sp_runtime::BuildStorage;
    let mut storage = frame_system::GenesisConfig::<Test>::default()
        .build_storage()
        .unwrap();
    crate::pallet::GenesisConfig::<Test> {
        invulnerables: vec![],
        attestation_chain_configurations: vec![configuration],
        election_policies,
    }
    .assimilate_storage(&mut storage)
    .unwrap();
    storage.into()
}

#[test]
fn genesis_chain_without_a_policy_is_authorized_only() {
    build_chain_genesis_with_policies(chain_genesis_configuration(), vec![]).execute_with(|| {
        assert_eq!(
            ChainElectionPolicy::<Test>::get(SUPPORTED_CHAIN_KEY),
            AttestorElectionPolicy::AuthorizedOnly
        );
        assert!(ChainElectionPolicy::<Test>::contains_key(
            SUPPORTED_CHAIN_KEY
        ));
    });
}

#[test]
fn genesis_chain_takes_the_configured_policy() {
    for policy in [
        AttestorElectionPolicy::OpenToAny,
        AttestorElectionPolicy::AuthorizedOnly,
        AttestorElectionPolicy::DeniedToAll,
    ] {
        build_chain_genesis_with_policies(
            chain_genesis_configuration(),
            vec![(SUPPORTED_CHAIN_KEY, policy)],
        )
        .execute_with(|| {
            assert_eq!(
                ChainElectionPolicy::<Test>::get(SUPPORTED_CHAIN_KEY),
                policy
            );
        });
    }
}

#[test]
#[should_panic(expected = "which has no attestation configuration")]
fn genesis_rejects_a_policy_for_an_unconfigured_chain() {
    build_chain_genesis_with_policies(
        chain_genesis_configuration(),
        vec![(SUPPORTED_CHAIN_KEY + 1, AttestorElectionPolicy::OpenToAny)],
    );
}

#[test]
fn genesis_config_without_election_policies_still_parses() {
    let config: crate::GenesisConfig<Test> =
        serde_json::from_str(r#"{"invulnerables":[],"attestationChainConfigurations":[]}"#)
            .expect("a plain spec without electionPolicies must load");
    assert!(config.election_policies.is_empty());
}

fn chain_genesis_configuration() -> attestor_primitives::AttestationChainConfiguration {
    attestor_primitives::AttestationChainConfiguration {
        chain_key: SUPPORTED_CHAIN_KEY,
        attestation_interval: 10,
        attestations_per_checkpoint: 10,
        target_sample_size: 3,
        checkpoints: vec![],
    }
}

#[test]
fn genesis_accepts_valid_chain_configuration() {
    build_chain_genesis(chain_genesis_configuration());
}

#[test]
#[should_panic(expected = "attestations_per_checkpoint must be non-zero")]
fn genesis_rejects_zero_attestations_per_checkpoint() {
    build_chain_genesis(attestor_primitives::AttestationChainConfiguration {
        attestations_per_checkpoint: 0,
        ..chain_genesis_configuration()
    });
}

#[test]
#[should_panic(expected = "attestations_per_checkpoint must be non-zero")]
fn genesis_rejects_attestations_per_checkpoint_above_ceiling() {
    build_chain_genesis(attestor_primitives::AttestationChainConfiguration {
        attestations_per_checkpoint: <Test as Config>::MaxAttestationCheckpointInterval::get() + 1,
        ..chain_genesis_configuration()
    });
}

#[test]
#[should_panic(expected = "attestation_interval must be non-zero")]
fn genesis_rejects_zero_attestation_interval() {
    build_chain_genesis(attestor_primitives::AttestationChainConfiguration {
        attestation_interval: 0,
        ..chain_genesis_configuration()
    });
}

#[test]
#[should_panic(expected = "attestation_interval must be non-zero")]
fn genesis_rejects_attestation_interval_above_ceiling() {
    build_chain_genesis(attestor_primitives::AttestationChainConfiguration {
        attestation_interval: <Test as Config>::MaxChainAttestationInterval::get() + 1,
        ..chain_genesis_configuration()
    });
}

#[test]
#[should_panic(expected = "target_sample_size must be non-zero")]
fn genesis_rejects_zero_target_sample_size() {
    build_chain_genesis(attestor_primitives::AttestationChainConfiguration {
        target_sample_size: 0,
        ..chain_genesis_configuration()
    });
}

/// Zero stored intervals must remain computable and use the same conservative checkpoint
/// accounting as width one, including writes for checkpoints since the last checkpoint.
#[test]
fn commit_attestation_weight_with_zero_checkpoint_width() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // A proof long enough to exercise the catch-up path when the width is clamped to one.
        let attestation =
            create_signed_attestation(vec![attestor], SUPPORTED_CHAIN_KEY, 50, None, None);
        assert!(attestation.continuity_proof.len() >= 2);

        let weight_with = |attestation_interval: u64, checkpoint_interval: u32| {
            ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, attestation_interval);
            AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, checkpoint_interval);
            Call::<Test>::commit_attestation {
                attestation: attestation.clone(),
            }
            .get_dispatch_info()
            .call_weight
        };

        let mut weights = Vec::new();
        for last_checkpoint in [attestation.header_number(), 0] {
            LastCheckpoint::<Test>::insert(
                SUPPORTED_CHAIN_KEY,
                AttestationCheckpoint {
                    block_number: last_checkpoint,
                    digest: H256::zero(),
                },
            );
            let width_one = weight_with(1, 1);
            for (attestation_interval, checkpoint_interval) in [(0, 10), (10, 0), (0, 0)] {
                assert_eq!(
                    weight_with(attestation_interval, checkpoint_interval),
                    width_one,
                    "intervals ({attestation_interval}, {checkpoint_interval}), last checkpoint {last_checkpoint}"
                );
            }
            weights.push(width_one);
        }
        // The gap must add checkpoint writes, rather than both scenarios merely returning
        // a fixed base weight. Writes increase ref time without adding proof size.
        assert!(weights[1].ref_time() > weights[0].ref_time());
    })
}

fn setup_attesting_chain() -> (Attestor, SignedAttestation<H256, u64>) {
    let attestor = Attestor::new(STASH_1, ATTESTOR_1);
    assert_ok!(Attestation::register_attestor(
        attestor.stash.clone(),
        SUPPORTED_CHAIN_KEY,
        attestor.attestor_id,
    ));
    assert_ok!(Attestation::attest(
        RuntimeOrigin::signed(attestor.attestor_id),
        SUPPORTED_CHAIN_KEY,
        attestor.public_key,
        attestor.signature
    ));
    progress_to_block(5);

    let genesis =
        create_signed_attestation(vec![attestor.clone()], SUPPORTED_CHAIN_KEY, 0, None, None);
    assert_ok!(Attestation::commit_attestation(
        attestor.attestor_origin.clone(),
        genesis.clone()
    ));
    (attestor, genesis)
}

fn direct_link_attestation(
    attestor: &Attestor,
    header_number: u64,
    prev_digest: Digest,
) -> SignedAttestation<H256, u64> {
    let attestation = AttestationPrimitive {
        chain_key: SUPPORTED_CHAIN_KEY,
        header_number,
        header_hash: H256::random(),
        root: H256::from([0; 32]),
        prev_digest: Some(prev_digest),
    };
    bls_sign_attestation(
        vec![attestor.clone()],
        attestation,
        ContinuityProof::default(),
    )
}

#[test]
fn commit_attestation_is_limited_per_block() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        // Consecutive heights need interval 1; keep the default checkpoint width of 100.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 100);
        let limit = <<Test as Config>::MaxAttestationsPerBlock as Get<u32>>::get() as u64;

        // The genesis commit counts towards this block's limit.
        let mut prev = genesis.digest();
        for header in 1..limit {
            let attestation = direct_link_attestation(&attestor, header, prev);
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone()
            ));
            prev = attestation.digest();
        }

        // A duplicate of a landed attestation still reports the lost race, not the limit.
        let landed = Attestation::attestations(SUPPORTED_CHAIN_KEY, prev).unwrap();
        assert_noop!(
            Attestation::commit_attestation(attestor.attestor_origin.clone(), landed),
            Error::<Test>::AttestationExists
        );

        let over_limit = direct_link_attestation(&attestor, limit, prev);
        assert_noop!(
            Attestation::commit_attestation(attestor.attestor_origin.clone(), over_limit.clone()),
            Error::<Test>::TooManyAttestationsInBlock
        );

        // Deferred, not rejected: the same attestation lands in the next block.
        System::set_block_number(System::block_number() + 1);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            over_limit
        ));
        assert_eq!(
            AttestationsInBlock::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some((System::block_number(), 1))
        );
    })
}

#[test]
fn failed_commit_does_not_count_towards_block_limit() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        // Consecutive heights need interval 1; keep the default checkpoint width of 100.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 100);
        System::set_block_number(System::block_number() + 1);
        let now = System::block_number();
        let limit = <<Test as Config>::MaxAttestationsPerBlock as Get<u32>>::get();

        // Use all but the last slot of this block.
        let mut prev = genesis.digest();
        for header in 1..limit as u64 {
            let attestation = direct_link_attestation(&attestor, header, prev);
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone()
            ));
            prev = attestation.digest();
        }
        assert_eq!(
            AttestationsInBlock::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some((now, limit - 1))
        );

        // Does not link to the last digest.
        let invalid = direct_link_attestation(&attestor, limit as u64, H256::random());
        assert!(
            Attestation::commit_attestation(attestor.attestor_origin.clone(), invalid).is_err()
        );
        assert_eq!(
            AttestationsInBlock::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some((now, limit - 1))
        );

        // The failed commit did not take the last slot.
        let valid = direct_link_attestation(&attestor, limit as u64, prev);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            valid
        ));
        assert_eq!(
            AttestationsInBlock::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some((now, limit))
        );
    })
}

#[test]
fn commit_over_queue_len_limit_checkpoints_at_the_attestation() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        // The interval just grew from 10 to 100 at a checkpoint interval of 1000: a queue filled
        // at the old interval reaches the limit long before the next boundary at 100 000.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 100);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1000);
        System::set_block_number(System::block_number() + 1);

        let full: VecDeque<Digest> = (0..queue_len_limit()).map(|_| H256::random()).collect();
        CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, full.clone());

        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            100,
            Some(genesis.digest()),
            Some(construct_fragment(
                Some(genesis.digest()),
                RangeInclusive::new(1, 99),
            )),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation.clone()
        ));

        let checkpoint = AttestationCheckpoint {
            block_number: 100,
            digest: attestation.digest(),
        };
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(checkpoint.clone())
        );
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 100),
            Some(attestation.digest())
        );
        System::assert_has_event(
            Event::<Test>::CheckpointReached(SUPPORTED_CHAIN_KEY, checkpoint).into(),
        );
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
        let removal = AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert_eq!(removal.back(), Some(&attestation.digest()));
        assert!(removal.contains(full.back().unwrap()));

        // The chain keeps attesting on the queue-based path.
        let next = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            200,
            Some(attestation.digest()),
            Some(construct_fragment(
                Some(attestation.digest()),
                RangeInclusive::new(101, 199),
            )),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            next.clone()
        ));
        assert_eq!(
            CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY),
            VecDeque::from([next.digest()])
        );
    })
}

#[test]
fn checkpointing_queue_len_reads_stored_length() {
    ExtBuilder.build_and_execute(|| {
        assert_eq!(Attestation::checkpointing_queue_len(SUPPORTED_CHAIN_KEY), 0);
        for n in [1usize, 63, 64, 300] {
            let queue: VecDeque<Digest> = (0..n).map(|_| H256::random()).collect();
            CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queue);
            assert_eq!(
                Attestation::checkpointing_queue_len(SUPPORTED_CHAIN_KEY) as usize,
                n
            );
        }
    })
}

#[test]
fn commit_weight_accounts_for_last_digest_height() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        // Proof of 500 roots: a catch-up attestation for the default width of 100.
        let attestation = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            501,
            Some(H256::random()),
            None,
        );
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: 0,
                digest: H256::random(),
            },
        );
        let weight_of = |a: &SignedAttestation<H256, u64>| {
            Call::<Test>::commit_attestation {
                attestation: a.clone(),
            }
            .get_dispatch_info()
            .call_weight
        };

        LastDigest::<Test>::insert(SUPPORTED_CHAIN_KEY, (0, H256::random()));
        let no_gap = weight_of(&attestation);
        LastDigest::<Test>::insert(SUPPORTED_CHAIN_KEY, (300, H256::random()));
        let gap = weight_of(&attestation);
        assert!(gap.ref_time() > no_gap.ref_time());
    })
}

fn commit_weight(attestation: &SignedAttestation<H256, u64>) -> frame_support::weights::Weight {
    Call::<Test>::commit_attestation {
        attestation: attestation.clone(),
    }
    .get_dispatch_info()
    .call_weight
}

fn queue_len_limit() -> usize {
    <<Test as Config>::MaxCheckpointingQueueLen as Get<u32>>::get() as usize
}

#[test]
fn commit_weight_scales_with_queue_len() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let attestation = direct_link_attestation(&attestor, 1, H256::random());

        let mut prev = commit_weight(&attestation);
        for n in [1usize, 100, queue_len_limit()] {
            let queue: VecDeque<Digest> = (0..n).map(|_| H256::random()).collect();
            CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queue);
            let weight = commit_weight(&attestation);
            assert!(weight.all_gte(prev) && weight.any_gt(prev), "n = {n}");
            prev = weight;
        }
    })
}

#[test]
fn commit_at_queue_len_limit_can_checkpoint() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        System::set_block_number(System::block_number() + 1);
        // Checkpoint width 1: a commit at height 3 checkpoints height 1.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);

        let first = direct_link_attestation(&attestor, 1, genesis.digest());
        let second = direct_link_attestation(&attestor, 2, first.digest());
        for attestation in [&first, &second] {
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone()
            ));
        }
        CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |queue| {
            assert_eq!(queue.len(), 2);
            queue.resize_with(queue_len_limit(), H256::random);
        });

        let third = direct_link_attestation(&attestor, 3, second.digest());
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            third
        ));
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(AttestationCheckpoint {
                block_number: 1,
                digest: first.digest(),
            })
        );
        let queue = CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert_eq!(queue.len(), queue_len_limit());
        assert_eq!(queue.front(), Some(&second.digest()));
    })
}

#[test]
fn integrity_holds_at_max_checkpoint_interval() {
    ExtBuilder.build_and_execute(|| {
        <Attestation as frame_support::traits::Hooks<u64>>::integrity_test();

        let max_interval = <<Test as Config>::MaxAttestationCheckpointInterval as Get<u32>>::get();
        let steady_state_len = 2 * max_interval as usize + 1;
        assert!(steady_state_len < queue_len_limit());

        let (attestor, genesis) = setup_attesting_chain();
        // Height 1 needs interval 1: the queue then holds 2 * width + 1 single-block entries.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        System::set_block_number(System::block_number() + 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, max_interval);
        let queue: VecDeque<Digest> = (0..steady_state_len).map(|_| H256::random()).collect();
        CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queue);

        let attestation = direct_link_attestation(&attestor, 1, genesis.digest());
        let max_extrinsic = <<Test as frame_system::Config>::BlockWeights as Get<
            frame_system::limits::BlockWeights,
        >>::get()
        .get(frame_support::dispatch::DispatchClass::Normal)
        .max_extrinsic
        .expect("normal class has an extrinsic limit");
        assert!(commit_weight(&attestation).all_lte(max_extrinsic));
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation
        ));
    })
}

#[test]
fn commit_weight_charges_own_proof_through_commit_benchmark() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let interval = ChainAttestationInterval::<Test>::get(SUPPORTED_CHAIN_KEY);
        // A steady-state commit: the proof spans one interval and the queue is empty.
        let attestation = create_signed_attestation(
            vec![attestor],
            SUPPORTED_CHAIN_KEY,
            interval,
            Some(H256::random()),
            None,
        );
        // The fit's intercept is extrapolated below the sampled range, so even a short proof
        // is charged no less than the longest benchmarked one.
        assert!(attestation.continuity_proof.len() < COMMIT_BENCHMARK_MAX_SPAN as usize);
        let benchmarked = <<Test as Config>::WeightInfo as WeightInfo>::commit_attestation(
            COMMIT_BENCHMARK_MAX_SPAN,
            1,
        );
        assert!(commit_weight(&attestation).all_gte(benchmarked));
    })
}

#[test]
fn commit_weight_charges_roots_and_checkpoints_past_benchmarked_span() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let measured = COMMIT_BENCHMARK_MAX_SPAN;
        // Exercise both the mock's ceiling and the production runtime's 2,000-root ceiling.
        // Set storage directly because the mock intentionally configures a smaller ceiling.
        MaxCatchup::<Test>::insert(SUPPORTED_CHAIN_KEY, 2_000);
        LastCheckpoint::<Test>::insert(
            SUPPORTED_CHAIN_KEY,
            AttestationCheckpoint {
                block_number: 0,
                digest: H256::random(),
            },
        );
        LastDigest::<Test>::insert(SUPPORTED_CHAIN_KEY, (0, H256::random()));
        let at_cap = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            measured as u64 + 1,
            Some(H256::random()),
            None,
        );
        let baseline = commit_weight(&at_cap);
        let roots = <Test as Config>::WeightInfo::continuity_roots;
        for own in [measured + 1, 1_000, 2_000] {
            let past_cap = create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                own as u64 + 1,
                Some(H256::random()),
                None,
            );
            let extra_passes = roots(own - measured)
                .saturating_sub(roots(0))
                .saturating_mul(2);
            // The benchmark includes five checkpoints. Each additional one needs four writes.
            let extra_checkpoints = (own / 100 - measured / 100) as u64;
            let minimum_extra = extra_passes.saturating_add(
                <Test as frame_system::Config>::DbWeight::get().writes(extra_checkpoints * 4),
            );
            assert!(
                commit_weight(&past_cap)
                    .saturating_sub(baseline)
                    .all_gte(minimum_extra),
                "proof with {own} roots must pay for both passes and additional checkpoints"
            );
        }
    })
}

#[test]
fn commit_weight_charges_long_proofs_even_when_generated_slope_is_zero() {
    // A noisy fit can drop the `s` coefficient. The floor must not depend on it: past the sampled
    // range each extra root pays for two `continuity_roots` passes, whatever the slope.
    ExtBuilder.build_and_execute(|| {
        let span = COMMIT_BENCHMARK_MAX_SPAN;
        let base = <<Test as Config>::WeightInfo as WeightInfo>::commit_attestation(span, 1);
        let roots = <Test as Config>::WeightInfo::continuity_roots;
        for own in [span + 1, span * 2, span * 2 + 1, u32::MAX] {
            let expected =
                base.saturating_add(roots(own - span).saturating_sub(roots(0)).saturating_mul(2));
            let weight = CommitAttestationWeight::<Test>::weight_for(own, 0, 1, 0);
            assert!(weight.all_gte(expected));
            assert!(weight.ref_time() > base.ref_time());
        }
        assert_eq!(
            CommitAttestationWeight::<Test>::weight_for(span, 0, 1, 0),
            base
        );
    });
}

#[test]
fn commit_weight_caps_queued_proof_at_max_catchup() {
    ExtBuilder.build_and_execute(|| {
        let attestor = Attestor::new(STASH_1, ATTESTOR_1);
        let max_catchup = MaxCatchup::<Test>::get(SUPPORTED_CHAIN_KEY);
        let max_checkpoint_interval =
            <<Test as Config>::MaxAttestationCheckpointInterval as Get<u32>>::get();
        // Largest settable widths: interval up to `MaxCatchup`, checkpoint interval up to its cap.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, max_catchup as u64);
        let queue: VecDeque<Digest> = (0..queue_len_limit()).map(|_| H256::random()).collect();
        CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queue);
        let attestation = create_signed_attestation(
            vec![attestor],
            SUPPORTED_CHAIN_KEY,
            max_catchup as u64 + 1,
            Some(H256::random()),
            None,
        );

        // Once `2 * checkpoint_width` exceeds the proof cap, a wider checkpoint adds nothing:
        // no queued proof is longer than `MaxCatchup`.
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        let narrow = commit_weight(&attestation);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, max_checkpoint_interval);
        let wide = commit_weight(&attestation);
        assert_eq!(wide, narrow);

        let max_extrinsic = <<Test as frame_system::Config>::BlockWeights as Get<
            frame_system::limits::BlockWeights,
        >>::get()
        .get(frame_support::dispatch::DispatchClass::Normal)
        .max_extrinsic
        .expect("normal class has an extrinsic limit");
        assert!(wide.all_lte(max_extrinsic));
    })
}

#[test]
fn commit_weight_outgrows_a_block_past_the_catchup_ceiling() {
    ExtBuilder.build_and_execute(|| {
        let max_extrinsic = <<Test as frame_system::Config>::BlockWeights as Get<
            frame_system::limits::BlockWeights,
        >>::get()
        .get(frame_support::dispatch::DispatchClass::Normal)
        .max_extrinsic
        .expect("normal class has an extrinsic limit");
        let weight_at = |max_catchup| {
            CommitWeightState {
                proof_len: 1,
                attestors: 1,
                queue_len: 0,
                attestation_interval:
                    <<Test as Config>::MaxChainAttestationInterval as Get<u64>>::get(),
                checkpoint_interval: <<Test as Config>::MaxAttestationCheckpointInterval as Get<
                    u32,
                >>::get(),
                max_catchup,
                header_span: 0,
            }
            .weight::<Test>(|| 0)
        };

        // At the widest settings the queued proof that straddles the last checkpoint is as long
        // as `MaxCatchup` allows, so only the ceiling keeps it within a block.
        assert!(
            weight_at(<<Test as Config>::MaxCatchupCeiling as Get<u32>>::get())
                .all_lte(max_extrinsic)
        );
        assert!(!weight_at(20_000_000).all_lte(max_extrinsic));
    })
}

#[test]
fn catch_up_commit_with_queued_attestations() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        System::set_block_number(System::block_number() + 1);

        let small = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            10,
            Some(genesis.digest()),
            Some(construct_fragment(
                Some(genesis.digest()),
                RangeInclusive::new(1, 9),
            )),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            small.clone()
        ));
        assert_eq!(
            CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).len(),
            1
        );

        // Spans more than two checkpoint widths of 100.
        let big = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            500,
            Some(small.digest()),
            Some(construct_fragment(
                Some(small.digest()),
                RangeInclusive::new(11, 499),
            )),
        );

        let queued = CheckpointingQueues::<Test>::take(SUPPORTED_CHAIN_KEY);
        let without_queue = commit_weight(&big);
        CheckpointingQueues::<Test>::insert(SUPPORTED_CHAIN_KEY, queued);
        assert!(commit_weight(&big).any_gt(without_queue));

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            big
        ));
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).map(|c| c.block_number),
            Some(500)
        );
        assert!(
            AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY).contains(&small.digest())
        );
    })
}

/// An attestation at `header` extending `prev` with a proof of every block in between.
fn extend_attestation(
    attestor: &Attestor,
    prev: &SignedAttestation<H256, u64>,
    header: u64,
) -> SignedAttestation<H256, u64> {
    create_signed_attestation(
        vec![attestor.clone()],
        SUPPORTED_CHAIN_KEY,
        header,
        Some(prev.digest()),
        Some(construct_fragment(
            Some(prev.digest()),
            RangeInclusive::new(prev.header_number() + 1, header - 1),
        )),
    )
}

/// Catches up to a head at 540, which is off the default width-100 grid. Returns the attestor,
/// the attestation at 40 that was queued before the catch-up and the head.
fn catch_up_to_off_grid_head() -> (
    Attestor,
    SignedAttestation<H256, u64>,
    SignedAttestation<H256, u64>,
) {
    let (attestor, genesis) = setup_attesting_chain();
    System::set_block_number(System::block_number() + 1);

    let small = extend_attestation(&attestor, &genesis, 40);
    assert_ok!(Attestation::commit_attestation(
        attestor.attestor_origin.clone(),
        small.clone()
    ));
    // 499 roots span more than two widths of 100.
    let head = extend_attestation(&attestor, &small, 540);
    assert_ok!(Attestation::commit_attestation(
        attestor.attestor_origin.clone(),
        head.clone()
    ));
    (attestor, small, head)
}

#[test]
fn catch_up_checkpoints_the_head_when_it_is_off_the_width_grid() {
    ExtBuilder.build_and_execute(|| {
        let (_attestor, small, head) = catch_up_to_off_grid_head();

        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(AttestationCheckpoint {
                block_number: 540,
                digest: head.digest(),
            })
        );
        assert_eq!(
            Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 540),
            Some(head.digest())
        );
        assert!(Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 500).is_some());
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
        let removal = AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY);
        assert!(removal.contains(&small.digest()));
        assert!(removal.contains(&head.digest()));
    })
}

#[test]
fn narrowing_the_width_after_a_catch_up_keeps_checkpointing() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, _small, head) = catch_up_to_off_grid_head();
        // Width 100 -> 20: the next boundary after 500 would be 520, which no later proof covers.
        assert_ok!(Attestation::set_attestations_per_checkpoint(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            2
        ));

        let mut prev = head;
        for header in (550..=700).step_by(10) {
            System::set_block_number(System::block_number() + 1);
            let next = extend_attestation(&attestor, &prev, header);
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                next.clone()
            ));
            prev = next;
        }

        let last = LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY)
            .expect("a checkpoint exists")
            .block_number;
        assert!(last > 540, "checkpointing stalled at {last}");
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).len() < 10);
    })
}

#[test]
fn catch_up_commit_after_narrowing_the_width_succeeds() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, _small, head) = catch_up_to_off_grid_head();
        assert_ok!(Attestation::set_attestations_per_checkpoint(
            RuntimeOrigin::root(),
            SUPPORTED_CHAIN_KEY,
            2
        ));

        System::set_block_number(System::block_number() + 1);
        // 499 roots span more than two widths of 20.
        let second = extend_attestation(&attestor, &head, 1040);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            second.clone()
        ));

        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(AttestationCheckpoint {
                block_number: 1040,
                digest: second.digest(),
            })
        );
        assert!(Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 560).is_some());
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
    })
}

#[test]
fn commit_over_queue_len_limit_checkpoints_after_checkpoint_error() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        System::set_block_number(System::block_number() + 1);
        // Checkpoint width 1: a commit at height 3 is due to checkpoint height 1.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);

        let first = direct_link_attestation(&attestor, 1, genesis.digest());
        let second = direct_link_attestation(&attestor, 2, first.digest());
        for attestation in [&first, &second] {
            assert_ok!(Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation.clone()
            ));
        }
        // A front entry with no stored attestation fails every queue-based checkpoint.
        CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |queue| {
            queue.push_front(H256::random());
            queue.resize_with(queue_len_limit(), H256::random);
        });

        let third = direct_link_attestation(&attestor, 3, second.digest());
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            third.clone()
        ));
        // Checkpointed at the attestation itself, skipping the boundaries the queue would have
        // needed.
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY),
            Some(AttestationCheckpoint {
                block_number: 3,
                digest: third.digest(),
            })
        );
        assert_eq!(Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 1), None);
        assert_eq!(Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 2), None);
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());

        // The chain keeps attesting on the queue-based path.
        let fourth = direct_link_attestation(&attestor, 4, third.digest());
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            fourth.clone()
        ));
        assert_eq!(
            CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY),
            VecDeque::from([fourth.digest()])
        );
    })
}

#[test]
fn commit_at_queue_len_limit_checkpoints_when_checkpoint_drains_nothing() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        System::set_block_number(System::block_number() + 1);
        // Checkpoint width 10.
        ChainAttestationInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 1);
        AttestationCheckpointInterval::<Test>::insert(SUPPORTED_CHAIN_KEY, 10);

        let first = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            15,
            Some(genesis.digest()),
            Some(construct_fragment(
                Some(genesis.digest()),
                RangeInclusive::new(1, 14),
            )),
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            first.clone()
        ));
        CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |queue| {
            assert_eq!(queue.len(), 1);
            queue.resize_with(queue_len_limit(), H256::random);
        });

        // Checkpoints height 10 from inside `first`'s proof, which puts `first` back at the
        // front of the queue: the queue doesn't shrink.
        let second = create_signed_attestation(
            vec![attestor.clone()],
            SUPPORTED_CHAIN_KEY,
            21,
            Some(first.digest()),
            Some(construct_fragment(
                Some(first.digest()),
                RangeInclusive::new(16, 20),
            )),
        );
        // Condensing a full queue walks no queued proof: it costs one more entry, nothing else.
        let at_limit = commit_weight(&second);
        CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |queue| queue.pop_back());
        let below_limit = commit_weight(&second);
        CheckpointingQueues::<Test>::mutate(SUPPORTED_CHAIN_KEY, |queue| {
            queue.push_back(H256::random())
        });
        let queued = <Test as Config>::WeightInfo::commit_attestation_queued;
        let limit = queue_len_limit() as u32;
        let one_entry = queued(limit).saturating_sub(queued(limit - 1));
        assert_eq!(at_limit.saturating_sub(below_limit), one_entry);

        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            second.clone()
        ));
        let checkpoint_10 = Checkpoints::<Test>::get(SUPPORTED_CHAIN_KEY, 10);
        assert!(checkpoint_10.is_some());
        assert_eq!(
            LastCheckpoint::<Test>::get(SUPPORTED_CHAIN_KEY).map(|c| c.block_number),
            Some(21)
        );
        assert!(CheckpointingQueues::<Test>::get(SUPPORTED_CHAIN_KEY).is_empty());
        assert_eq!(
            AttestationRemovalQueues::<Test>::get(SUPPORTED_CHAIN_KEY).back(),
            Some(&second.digest())
        );
    })
}

#[test]
fn commit_attestation_rejects_proof_not_extending_the_last_digest() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        System::set_block_number(System::block_number() + 1);
        let attestation = |header: u64, prev: &SignedAttestation<H256, u64>| {
            create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                header,
                Some(prev.digest()),
                Some(construct_fragment(
                    Some(prev.digest()),
                    RangeInclusive::new(prev.header_number() + 1, header - 1),
                )),
            )
        };
        let first = attestation(10, &genesis);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            first.clone()
        ));

        // A valid chain of roots from genesis, overlapping `first`'s proof.
        assert_noop!(
            Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation(20, &genesis)
            ),
            Error::<Test>::InvalidAttestationContinuityProofTail
        );
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            attestation(20, &first)
        ));
    })
}

#[test]
fn commit_attestation_requires_an_interval_past_the_last_height() {
    ExtBuilder.build_and_execute(|| {
        let (attestor, genesis) = setup_attesting_chain();
        System::set_block_number(System::block_number() + 1);
        assert_eq!(
            Attestation::chain_attestation_interval(SUPPORTED_CHAIN_KEY),
            10
        );
        let attestation = |header: u64, prev: &SignedAttestation<H256, u64>| {
            create_signed_attestation(
                vec![attestor.clone()],
                SUPPORTED_CHAIN_KEY,
                header,
                Some(prev.digest()),
                Some(construct_fragment(
                    Some(prev.digest()),
                    RangeInclusive::new(prev.header_number() + 1, header - 1),
                )),
            )
        };

        // Less than an interval past the genesis height.
        assert_noop!(
            Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation(5, &genesis)
            ),
            Error::<Test>::InvalidAttestationBlockNumber
        );

        // Heights need not be on a multiple of the interval, as when catching up from an
        // off-grid height.
        let first = attestation(15, &genesis);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            first.clone()
        ));

        assert_noop!(
            Attestation::commit_attestation(
                attestor.attestor_origin.clone(),
                attestation(20, &first)
            ),
            Error::<Test>::InvalidAttestationBlockNumber
        );
        let second = attestation(25, &first);
        assert_ok!(Attestation::commit_attestation(
            attestor.attestor_origin.clone(),
            second.clone()
        ));
        assert_eq!(
            Attestation::attestations(SUPPORTED_CHAIN_KEY, second.digest()),
            Some(second)
        );
    })
}

/// The epoch hook runs election for every supported chain and drains every pending update in a
/// mandatory block, so its work is bounded by `MaxSupportedChains` x `MaxAttestors`. These pin the
/// behaviour at that ceiling and check the weight it reports covers it.
mod epoch_hook_at_maximum_state {
    use super::*;
    use crate::weights::WeightInfo as Weights;
    use attestor_primitives::Attestor as AttestorRow;
    use frame_support::weights::Weight;
    use randomness_primitives::{OnRandomnessUpdate, OnRandomnessUpdateWeight};

    const FILLER_BASE: u64 = 1_000_000;

    fn max_chains() -> u32 {
        <Test as pallet_supported_chains::Config>::MaxSupportedChains::get()
    }

    fn max_attestors() -> u32 {
        <Test as Config>::MaxAttestationNodes::get()
    }

    /// Registers chains until the cap is reached and returns every supported chain key.
    fn fill_chains() -> Vec<ChainKey> {
        for chain_id in 0..u64::from(max_chains()) {
            // The genesis chain already holds one slot, so the last registration is rejected.
            let _ = SupportedChains::register_chain(
                RuntimeOrigin::root(),
                10_000 + chain_id,
                format!("MaxStateChain{chain_id}"),
                None,
                None,
                None,
                None,
                None,
                None,
                ChainEncodingVersion::V1,
                None,
            );
        }
        let mut chains = <Test as Config>::SupportedChains::supported_chains();
        chains.sort_unstable();
        chains
    }

    /// Seeds `max_attestors()` `Waiting` attestors on every chain (the per-attestor worst case: all
    /// visited, all rewritten) and one pending value in each of the three pending maps.
    fn fill_attestors_and_pending(chains: &[ChainKey]) {
        for (c, chain_key) in chains.iter().enumerate() {
            for a in 0..u64::from(max_attestors()) {
                let id = FILLER_BASE + (c as u64) * 1_000 + a;
                Attestors::<Test>::insert(
                    chain_key,
                    id,
                    AttestorRow {
                        bls_public_key: None,
                        status: AttestorStatus::Waiting,
                        stash: id,
                    },
                );
            }
            AttestorsCount::<Test>::insert(chain_key, max_attestors());
            PendingAttestationInterval::<Test>::insert(chain_key, 7u64);
            PendingTargetSampleSize::<Test>::insert(chain_key, 3u32);
            PendingMaxCatchup::<Test>::insert(chain_key, 11u32);
        }
    }

    #[test]
    fn the_cap_is_reached_but_not_passed() {
        ExtBuilder.build_and_execute(|| {
            System::set_block_number(1);
            let chains = fill_chains();
            assert_eq!(chains.len() as u32, max_chains());
            assert_noop!(
                SupportedChains::register_chain(
                    RuntimeOrigin::root(),
                    99_999,
                    "OneTooMany".to_string(),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    ChainEncodingVersion::V1,
                    None,
                ),
                pallet_supported_chains::Error::<Test>::TooManyChains
            );
        });
    }

    #[test]
    fn epoch_transition_elects_every_chain_and_drains_every_pending_map() {
        ExtBuilder.build_and_execute(|| {
            System::set_block_number(1);
            let chains = fill_chains();
            fill_attestors_and_pending(&chains);

            <Attestation as OnRandomnessUpdate>::on_new_epoch_randomness(1, [0u8; 32]);

            for chain_key in &chains {
                assert_eq!(
                    ActiveAttestors::<Test>::get(chain_key).len() as u32,
                    max_attestors(),
                    "chain {chain_key} must have its whole waiting set elected"
                );
                assert!(Attestors::<Test>::iter_prefix(chain_key)
                    .all(|(_, attestor)| attestor.status == AttestorStatus::Active));
            }
            assert_eq!(PendingAttestationInterval::<Test>::iter().count(), 0);
            assert_eq!(PendingTargetSampleSize::<Test>::iter().count(), 0);
            assert_eq!(PendingMaxCatchup::<Test>::iter().count(), 0);
        });
    }

    #[test]
    fn apply_interval_updates_reports_every_entry_it_applied() {
        ExtBuilder.build_and_execute(|| {
            System::set_block_number(1);
            let chains = fill_chains();
            fill_attestors_and_pending(&chains);

            assert_eq!(
                Attestation::apply_interval_updates(),
                3 * chains.len() as u32
            );
            assert_eq!(Attestation::apply_interval_updates(), 0);
        });
    }

    #[test]
    fn reported_weight_is_every_chains_election_plus_the_pending_updates() {
        ExtBuilder.build_and_execute(|| {
            System::set_block_number(1);
            let chains = fill_chains();
            fill_attestors_and_pending(&chains);

            let expected = chains
                .iter()
                .fold(Weight::zero(), |acc, _| {
                    acc.saturating_add(Weights::<Test>::force_election(max_attestors()))
                })
                .saturating_add(Weights::<Test>::force_apply_updates(chains.len() as u32));

            assert_eq!(
                <Attestation as OnRandomnessUpdateWeight>::on_new_epoch_randomness_weight(),
                expected
            );
        });
    }

    #[test]
    fn reported_weight_grows_with_the_number_of_chains() {
        ExtBuilder.build_and_execute(|| {
            System::set_block_number(1);
            let one_chain =
                <Attestation as OnRandomnessUpdateWeight>::on_new_epoch_randomness_weight();

            fill_chains();
            let all_chains =
                <Attestation as OnRandomnessUpdateWeight>::on_new_epoch_randomness_weight();

            assert!(all_chains.all_gt(one_chain));
        });
    }

    #[test]
    fn force_apply_updates_is_charged_for_the_chains_it_may_apply() {
        ExtBuilder.build_and_execute(|| {
            System::set_block_number(1);
            let few = Call::<Test>::force_apply_updates {}
                .get_dispatch_info()
                .call_weight;

            fill_chains();
            let many = Call::<Test>::force_apply_updates {}
                .get_dispatch_info()
                .call_weight;

            assert!(many.all_gt(few));
        });
    }

    #[test]
    fn the_benchmarked_chain_range_covers_the_runtime_ceiling() {
        assert!(max_chains() <= crate::MAX_BENCHMARKED_SUPPORTED_CHAINS);
    }
}
