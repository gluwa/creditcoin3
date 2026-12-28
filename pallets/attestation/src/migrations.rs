//! Storage migrations for pallet-attestation.
//!
//! Migrates `SignedAttestation.continuity_proof` from `AttestationFragmentSerializable`
//! (blocks with block_number, root, prev_digest, digest) to `ContinuityProof`
//! (lower_endpoint_digest, roots).

use frame_support::{
    migrations::VersionedMigration,
    pallet_prelude::*,
    traits::{GetStorageVersion, OnRuntimeUpgrade, UncheckedOnRuntimeUpgrade},
    weights::Weight,
};
#[cfg(feature = "try-runtime")]
use parity_scale_codec::DecodeAll;
use parity_scale_codec::{Decode, Encode};
use sp_core::H256;
#[cfg(feature = "try-runtime")]
use sp_runtime::TryRuntimeError;
use sp_runtime::{
    helpers_128bit::multiply_by_rational_with_rounding,
    traits::{SaturatedConversion, Zero},
    AccountId32, Rounding, Saturating,
};
use sp_std::{collections::btree_map::BTreeMap, marker::PhantomData, vec::Vec};

use crate::{
    pallet::{Attestations, AttestorCollateral, Attestors, AttestorsCount, Config, Ledger, Pallet},
    BalanceOf,
};
use attestor_primitives::{
    block::ContinuityProof, AttestationData, BlsSignature, Digest, SignedAttestation,
};

/// Old continuity proof format: blocks with full block data.
#[derive(Decode, Encode)]
struct OldBlockSerializable {
    block_number: u64,
    root: H256,
    prev_digest: H256,
    digest: H256,
}

/// Old attestation fragment: Vec of blocks.
#[derive(Decode, Encode)]
struct OldAttestationFragment {
    blocks: Vec<OldBlockSerializable>,
}

/// Old SignedAttestation with AttestationFragmentSerializable continuity_proof.
#[derive(Decode, Encode)]
struct OldSignedAttestation {
    attestation: AttestationData<Digest>,
    signature: BlsSignature,
    attestors: Vec<AccountId32>,
    continuity_proof: OldAttestationFragment,
}

fn convert_old_to_new(old: OldSignedAttestation) -> SignedAttestation<Digest, AccountId32> {
    let continuity_proof = if old.continuity_proof.blocks.is_empty() {
        ContinuityProof::default()
    } else {
        let lower_endpoint_digest = old.continuity_proof.blocks[0].prev_digest;
        let roots: Vec<H256> = old.continuity_proof.blocks.iter().map(|b| b.root).collect();
        ContinuityProof::new(lower_endpoint_digest, roots)
    };

    SignedAttestation {
        attestation: old.attestation,
        signature: old.signature,
        attestors: old.attestors,
        continuity_proof,
    }
}

/// Migration V0 -> V1: AttestationFragmentSerializable -> ContinuityProof
pub struct MigrateAttestationContinuityProofV0ToV1<T>(PhantomData<T>);

impl<T: Config> OnRuntimeUpgrade for MigrateAttestationContinuityProofV0ToV1<T>
where
    T::Hash: From<H256>,
    T::AccountId: From<AccountId32>,
{
    fn on_runtime_upgrade() -> Weight {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(1);

        if on_chain >= target {
            log::info!(
                "Attestation migration: already at v1 or above (on_chain={on_chain:?}), skipping"
            );
            return T::DbWeight::get().reads(1);
        }

        log::info!("Attestation migration: upgrading from {on_chain:?} to {target:?}");

        let mut count = 0u64;

        Attestations::<T>::translate::<OldSignedAttestation, _>(|_chain_key, _digest, old| {
            count += 1;
            let migrated = convert_old_to_new(old);
            Some(SignedAttestation {
                attestation: AttestationData {
                    chain_key: migrated.attestation.chain_key,
                    header_number: migrated.attestation.header_number,
                    header_hash: migrated.attestation.header_hash.into(),
                    root: migrated.attestation.root.into(),
                    prev_digest: migrated.attestation.prev_digest,
                },
                signature: migrated.signature,
                attestors: migrated.attestors.into_iter().map(|a| a.into()).collect(),
                continuity_proof: migrated.continuity_proof,
            })
        });

        target.put::<Pallet<T>>();

        log::info!(
            "Migrated {count} attestations from AttestationFragmentSerializable to ContinuityProof"
        );

        T::DbWeight::get().reads_writes(count + 1, count + 1)
    }

    #[cfg(feature = "try-runtime")]
    fn pre_upgrade() -> Result<Vec<u8>, TryRuntimeError> {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(1);

        if on_chain >= target {
            log::info!("pre_upgrade: already at v1 or above (on_chain={on_chain:?}), skipping");
            return Ok((0u64, false).encode());
        }

        let count = Attestations::<T>::iter_values().count() as u64;

        log::info!("pre_upgrade: found {count} attestations to migrate");

        Ok((count, true).encode())
    }

    #[cfg(feature = "try-runtime")]
    fn post_upgrade(state: Vec<u8>) -> Result<(), TryRuntimeError> {
        let (pre_count, should_run): (u64, bool) = DecodeAll::decode_all(&mut &state[..])
            .map_err(|_| "failed to decode pre_upgrade state")?;

        if !should_run {
            log::info!("post_upgrade: migration was skipped, nothing to verify");
            return Ok(());
        }

        let on_chain = Pallet::<T>::on_chain_storage_version();
        let current = Pallet::<T>::in_code_storage_version();
        ensure!(
            on_chain == current,
            "post_upgrade: storage version not updated (on_chain={on_chain:?}, current={current:?})"
        );

        let post_count = Attestations::<T>::iter_values().count() as u64;

        ensure!(
            pre_count == post_count,
            "post_upgrade: attestation count mismatch (pre={pre_count}, post={post_count})"
        );

        // Verify continuity proof invariants for each migrated entry:
        // - empty proof: both fields should be default (no roots, zero digest)
        // - non-empty proof: must have a non-zero lower_endpoint_digest
        //   (sourced from the first old block's prev_digest)
        for (_chain_key, _digest, attestation) in Attestations::<T>::iter() {
            let proof = &attestation.continuity_proof;
            if proof.roots.is_empty() {
                ensure!(
                    proof.lower_endpoint_digest == H256::zero(),
                    "post_upgrade: empty proof has non-zero lower_endpoint_digest"
                );
            } else {
                ensure!(
                    proof.lower_endpoint_digest != H256::zero(),
                    "post_upgrade: non-empty proof has zero lower_endpoint_digest"
                );
            }
        }

        log::info!("post_upgrade: verified {post_count} attestations migrated successfully");
        Ok(())
    }
}

/// Migration V1 -> V2: populate [`AttestorsCount`] from existing [`Attestations`-sibling]
/// [`crate::pallet::Attestors`] entries so [`crate::Pallet::attestor_list_has_space`] can
/// become O(1).
///
/// Safe to run on chains that already have the counter populated: `Attestors` is iterated
/// once and the resulting per-chain totals overwrite whatever is currently in
/// [`AttestorsCount`].
pub struct MigrateAttestorsCountV1ToV2<T>(PhantomData<T>);

impl<T: Config> OnRuntimeUpgrade for MigrateAttestorsCountV1ToV2<T> {
    fn on_runtime_upgrade() -> Weight {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(2);

        if on_chain >= target {
            log::info!(
                "AttestorsCount migration: already at v2 or above (on_chain={on_chain:?}), skipping"
            );
            return T::DbWeight::get().reads(1);
        }

        log::info!("AttestorsCount migration: upgrading from {on_chain:?} to {target:?}");

        let mut counts: BTreeMap<attestor_primitives::ChainKey, u32> = BTreeMap::new();
        let mut read_count = 0u64;
        for (chain_key, _attestor_id, _attestor) in crate::pallet::Attestors::<T>::iter() {
            let entry = counts.entry(chain_key).or_insert(0u32);
            *entry = entry.saturating_add(1);
            read_count = read_count.saturating_add(1);
        }

        let write_count = counts.len() as u64;
        for (chain_key, count) in counts {
            AttestorsCount::<T>::insert(chain_key, count);
        }

        target.put::<Pallet<T>>();

        log::info!(
            "AttestorsCount migration: wrote totals for {write_count} chain(s) after scanning {read_count} attestor entries"
        );

        T::DbWeight::get().reads_writes(read_count.saturating_add(1), write_count.saturating_add(1))
    }

    #[cfg(feature = "try-runtime")]
    fn pre_upgrade() -> Result<Vec<u8>, TryRuntimeError> {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(2);

        if on_chain >= target {
            log::info!(
                "AttestorsCount pre_upgrade: already at v2 or above (on_chain={on_chain:?}), skipping"
            );
            return Ok((Vec::<(attestor_primitives::ChainKey, u32)>::new(), false).encode());
        }

        let mut counts: BTreeMap<attestor_primitives::ChainKey, u32> = BTreeMap::new();
        for (chain_key, _attestor_id, _attestor) in crate::pallet::Attestors::<T>::iter() {
            let entry = counts.entry(chain_key).or_insert(0u32);
            *entry = entry.saturating_add(1);
        }

        let encoded: Vec<(attestor_primitives::ChainKey, u32)> = counts.into_iter().collect();
        log::info!(
            "AttestorsCount pre_upgrade: expecting counts for {} chain(s)",
            encoded.len()
        );
        Ok((encoded, true).encode())
    }

    #[cfg(feature = "try-runtime")]
    fn post_upgrade(state: Vec<u8>) -> Result<(), TryRuntimeError> {
        let (expected, should_run): (Vec<(attestor_primitives::ChainKey, u32)>, bool) =
            DecodeAll::decode_all(&mut &state[..])
                .map_err(|_| "AttestorsCount post_upgrade: failed to decode pre_upgrade state")?;

        if !should_run {
            log::info!("AttestorsCount post_upgrade: migration was skipped, nothing to verify");
            return Ok(());
        }

        let on_chain = Pallet::<T>::on_chain_storage_version();
        let current = Pallet::<T>::in_code_storage_version();
        ensure!(
            on_chain == current,
            "AttestorsCount post_upgrade: storage version not updated"
        );

        for (chain_key, expected_count) in expected {
            let actual = AttestorsCount::<T>::get(chain_key);
            ensure!(
                actual == expected_count,
                "AttestorsCount post_upgrade: per-chain counter mismatch"
            );
        }

        // Also cross-check: every chain present in [`Attestors`] must now have a counter
        // matching the live prefix size.
        let mut live_counts: BTreeMap<attestor_primitives::ChainKey, u32> = BTreeMap::new();
        for (chain_key, _attestor_id, _attestor) in crate::pallet::Attestors::<T>::iter() {
            let entry = live_counts.entry(chain_key).or_insert(0u32);
            *entry = entry.saturating_add(1);
        }
        for (chain_key, live) in live_counts {
            ensure!(
                AttestorsCount::<T>::get(chain_key) == live,
                "AttestorsCount post_upgrade: counter does not match Attestors prefix length"
            );
        }

        log::info!("AttestorsCount post_upgrade: verified counts match Attestors storage");
        Ok(())
    }
}

/// Migration V2 -> V3: record the bond of every attestor registered before
/// [`AttestorCollateral`] existed.
pub type BackfillAttestorCollateralV2ToV3<T> = VersionedMigration<
    2,
    3,
    BackfillAttestorCollateral<T>,
    Pallet<T>,
    <T as frame_system::Config>::DbWeight,
>;

/// The amount each attestor bonded back then is no longer known, only its stash's active total.
/// What the recorded bonds do not account for is split over the stash's attestors without a
/// record in proportion to the bond their chains require (evenly if none do), so the records of a
/// stash add up to its active stake.
pub struct BackfillAttestorCollateral<T>(PhantomData<T>);

impl<T: Config> BackfillAttestorCollateral<T> {
    fn required(chain_key: attestor_primitives::ChainKey) -> u128 {
        Pallet::<T>::min_bond_requirement(chain_key).saturated_into()
    }
}

impl<T: Config> UncheckedOnRuntimeUpgrade for BackfillAttestorCollateral<T> {
    fn on_runtime_upgrade() -> Weight {
        let mut weight = Weight::zero();
        // Per stash: the sum of its recorded bonds, and its attestors without a record.
        let mut stashes = BTreeMap::<T::AccountId, (BalanceOf<T>, Vec<_>)>::new();
        for (chain_key, attestor_id, attestor) in Attestors::<T>::iter() {
            weight.saturating_accrue(T::DbWeight::get().reads(2));
            let (recorded, missing) = stashes.entry(attestor.stash).or_default();
            match AttestorCollateral::<T>::get(chain_key, &attestor_id) {
                Some(bond) => recorded.saturating_accrue(bond),
                None => missing.push((chain_key, attestor_id)),
            }
        }

        for (stash, (recorded, missing)) in stashes {
            if missing.is_empty() {
                continue;
            }
            weight.saturating_accrue(T::DbWeight::get().reads_writes(1, missing.len() as u64));
            let active = Ledger::<T>::get(&stash).map_or_else(Zero::zero, |ledger| ledger.active);
            let mut unrecorded = active.saturating_sub(recorded);
            let mut left = missing.len() as u32;
            // Share in proportion to what each attestor's chain requires.
            weight.saturating_accrue(T::DbWeight::get().reads(missing.len() as u64));
            let mut required_left = missing
                .iter()
                .map(|(chain_key, _)| Self::required(*chain_key))
                .fold(0u128, |sum, bond| sum.saturating_add(bond));
            for (chain_key, attestor_id) in missing {
                // Dividing what is left by who is left hands out the rounding remainder too.
                let required = Self::required(chain_key);
                let bond = multiply_by_rational_with_rounding(
                    unrecorded.saturated_into::<u128>(),
                    required,
                    required_left,
                    Rounding::Down,
                )
                .map_or_else(
                    || unrecorded / left.into(),
                    SaturatedConversion::saturated_into,
                );
                required_left = required_left.saturating_sub(required);
                unrecorded.saturating_reduce(bond);
                left.saturating_reduce(1);
                AttestorCollateral::<T>::insert(chain_key, &attestor_id, bond);
                log::info!(
                    "AttestorCollateral migration: recorded {bond:?} for {attestor_id:?} on chain {chain_key}"
                );
            }
        }
        weight
    }

    #[cfg(feature = "try-runtime")]
    fn post_upgrade(_state: Vec<u8>) -> Result<(), TryRuntimeError> {
        let mut recorded = BTreeMap::<T::AccountId, BalanceOf<T>>::new();
        for (chain_key, attestor_id, attestor) in Attestors::<T>::iter() {
            let bond = AttestorCollateral::<T>::get(chain_key, &attestor_id)
                .ok_or("AttestorCollateral post_upgrade: attestor without a recorded bond")?;
            recorded
                .entry(attestor.stash)
                .or_default()
                .saturating_accrue(bond);
        }
        for (stash, total) in recorded {
            let active = Ledger::<T>::get(&stash).map_or_else(Zero::zero, |ledger| ledger.active);
            if total != active {
                log::warn!(
                    "AttestorCollateral post_upgrade: {stash:?} has {active:?} active, {total:?} recorded"
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_empty_fragment() {
        let old = OldSignedAttestation {
            attestation: AttestationData {
                chain_key: 1,
                header_number: 100,
                header_hash: H256::default(),
                root: H256::default(),
                prev_digest: None,
            },
            signature: [0; 96],
            attestors: vec![],
            continuity_proof: OldAttestationFragment { blocks: vec![] },
        };
        let new = convert_old_to_new(old);

        // Verify attestation fields are preserved
        assert_eq!(new.attestation.chain_key, 1);
        assert_eq!(new.attestation.header_number, 100);
        assert_eq!(new.attestation.header_hash, H256::default());
        assert_eq!(new.attestation.root, H256::default());
        assert_eq!(new.attestation.prev_digest, None);
        assert_eq!(new.signature, [0; 96]);
        assert!(new.attestors.is_empty());

        // Verify empty continuity proof
        assert!(new.continuity_proof.is_empty());
        assert_eq!(new.continuity_proof.tail_prev_digest(), None);
    }

    #[test]
    fn test_convert_single_block() {
        let prev = H256::from_low_u64_be(1);
        let root = H256::from_low_u64_be(2);
        let digest = H256::from_low_u64_be(3);
        let old = OldSignedAttestation {
            attestation: AttestationData {
                chain_key: 1,
                header_number: 100,
                header_hash: H256::default(),
                root: H256::default(),
                prev_digest: None,
            },
            signature: [0; 96],
            attestors: vec![],
            continuity_proof: OldAttestationFragment {
                blocks: vec![OldBlockSerializable {
                    block_number: 99,
                    root,
                    prev_digest: prev,
                    digest,
                }],
            },
        };
        let new = convert_old_to_new(old);

        // Verify attestation fields are preserved
        assert_eq!(new.attestation.chain_key, 1);
        assert_eq!(new.attestation.header_number, 100);
        assert_eq!(new.attestation.header_hash, H256::default());
        assert_eq!(new.attestation.root, H256::default());
        assert_eq!(new.attestation.prev_digest, None);
        assert_eq!(new.signature, [0; 96]);
        assert!(new.attestors.is_empty());

        // Verify continuity proof structure
        assert_eq!(new.continuity_proof.len(), 1);
        assert_eq!(new.continuity_proof.lower_endpoint_digest, prev);
        assert_eq!(new.continuity_proof.roots[0], root);

        // Verify tail_prev_digest returns the lower endpoint
        assert_eq!(new.continuity_proof.tail_prev_digest(), Some(prev));

        // Verify compute_continuity_digest matches the expected digest chain
        // start_block_number = header_number - len = 100 - 1 = 99
        let expected_digest = ContinuityProof::hash_payload(&99, &root, &prev);
        assert_eq!(
            new.continuity_proof.compute_continuity_digest(99),
            expected_digest
        );
    }
}
