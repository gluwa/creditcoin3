//! Storage migrations for pallet-supported-chains.

use frame_support::{
    pallet_prelude::*,
    traits::{Get, GetStorageVersion, OnRuntimeUpgrade, PalletInfoAccess},
    weights::Weight,
};
use sp_std::marker::PhantomData;

#[cfg(feature = "try-runtime")]
use sp_runtime::TryRuntimeError;
#[cfg(feature = "try-runtime")]
use sp_std::vec::Vec;

#[cfg(feature = "try-runtime")]
use attestor_primitives::ChainKey;
use supported_chains_primitives::WriteAbilityConfig;

use crate::pallet::{Config, CoreFees, Pallet, WriteAbilityConfigs};

/// Migration V0 -> V1: introduces the `WriteAbilityConfigs` companion storage map.
///
/// The map is a brand-new `OptionQuery` `StorageMap`, so there is no legacy data to transform —
/// absent entries simply decode to `None`. This migration only bumps the on-chain
/// `StorageVersion` so it stays in sync with the in-code version for future migrations.
pub struct MigrateV0ToV1<T>(PhantomData<T>);

impl<T: Config> OnRuntimeUpgrade for MigrateV0ToV1<T> {
    fn on_runtime_upgrade() -> Weight {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(1);

        if on_chain >= target {
            log::info!(
                target: "runtime::supported_chains",
                "WriteAbilityConfigs migration: already at {target:?} or above (on_chain={on_chain:?}), skipping"
            );
            return T::DbWeight::get().reads(1);
        }

        target.put::<Pallet<T>>();

        log::info!(
            target: "runtime::supported_chains",
            "WriteAbilityConfigs migration: bumped storage version {on_chain:?} -> {target:?}"
        );

        // reads: on-chain version. writes: the new version.
        T::DbWeight::get().reads_writes(1, 1)
    }

    #[cfg(feature = "try-runtime")]
    fn pre_upgrade() -> Result<Vec<u8>, TryRuntimeError> {
        Ok(Vec::new())
    }

    #[cfg(feature = "try-runtime")]
    fn post_upgrade(_state: Vec<u8>) -> Result<(), TryRuntimeError> {
        ensure!(
            Pallet::<T>::on_chain_storage_version() >= StorageVersion::new(1),
            "post_upgrade: storage version not updated"
        );
        Ok(())
    }
}

/// Migration V1 -> V2: drops the `token` field from `CoreFeeConfig`.
///
/// The core fee is always denominated in attestcoin — the Outbox pulls it with `transferFrom` and
/// has no native-currency path — so a configurable token could only ever disagree with what is
/// actually charged. Removing it also matches the `get_core_fee(uint32) -> uint256` ABI the
/// contracts consume.
///
/// `token` was the *first* field of the struct, so any pre-existing entry would now mis-decode
/// (a leading `Option<H160>` read as the start of a `U256`). `CoreFees` has no genesis field and
/// write-ability is not deployed on any network, so the map is expected to be empty everywhere and
/// this should remove nothing. It clears the map regardless rather than trusting that expectation:
/// a stale entry that silently decoded to a wrong fee would mischarge every publish on that chain.
pub struct MigrateV1ToV2<T>(PhantomData<T>);

impl<T: Config> OnRuntimeUpgrade for MigrateV1ToV2<T> {
    fn on_runtime_upgrade() -> Weight {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(2);

        if on_chain >= target {
            log::info!(
                target: "runtime::supported_chains",
                "CoreFeeConfig migration: already at {target:?} or above (on_chain={on_chain:?}), skipping"
            );
            return T::DbWeight::get().reads(1);
        }

        // `None` cursor: start from the beginning. The limit is a safety bound, not an expectation —
        // one entry per supported chain is the theoretical maximum and the map should be empty.
        let cleared = CoreFees::<T>::clear(u32::MAX, None);

        target.put::<Pallet<T>>();

        log::info!(
            target: "runtime::supported_chains",
            "CoreFeeConfig migration: cleared {} legacy core-fee entr(ies) and bumped storage \
             version {on_chain:?} -> {target:?}. Re-set fees with set_core_fee (amount only).",
            cleared.unique,
        );

        // reads/writes: the on-chain version plus one read+write per cleared entry, and the version write.
        T::DbWeight::get().reads_writes(
            1u64.saturating_add(cleared.loops.into()),
            1u64.saturating_add(cleared.unique.into()),
        )
    }

    /// Records whether the migration will run (on-chain version below 2). `post_upgrade` may only
    /// assert the map is empty in that case: on a chain already at V2 the migration is skipped and
    /// `CoreFees` legitimately holds the fees set since (usc-devnet had two when it went 131 → 136).
    #[cfg(feature = "try-runtime")]
    fn pre_upgrade() -> Result<Vec<u8>, TryRuntimeError> {
        use parity_scale_codec::Encode;
        let will_run = Pallet::<T>::on_chain_storage_version() < StorageVersion::new(2);
        Ok(will_run.encode())
    }

    #[cfg(feature = "try-runtime")]
    fn post_upgrade(state: Vec<u8>) -> Result<(), TryRuntimeError> {
        use parity_scale_codec::Decode;
        ensure!(
            Pallet::<T>::on_chain_storage_version() >= StorageVersion::new(2),
            "post_upgrade: storage version not updated"
        );
        let ran = bool::decode(&mut &state[..])
            .map_err(|_| TryRuntimeError::Other("post_upgrade: bad pre_upgrade state"))?;
        if ran {
            ensure!(
                CoreFees::<T>::iter().next().is_none(),
                "post_upgrade: CoreFees still has entries after the clear"
            );
        }
        Ok(())
    }
}

/// `WriteAbilityConfig` as stored before [`MigrateV2ToV3`]: the free-form write-ability chain key
/// came first.
#[derive(Decode)]
struct WriteAbilityConfigV2 {
    #[allow(dead_code)]
    write_ability_chain_key: [u8; 32],
    message_attestation_enabled: bool,
}

/// Storage name of the removed `WriteAbilityChainKeyOwners` map (runtime 147, asc-devnet only),
/// which indexed the free-form write-ability chain keys by chain.
const REMOVED_OWNERS_STORAGE: &[u8] = b"WriteAbilityChainKeyOwners";

fn removed_owners_prefix<T: Config>() -> [u8; 32] {
    frame_support::storage::storage_prefix(
        <Pallet<T> as PalletInfoAccess>::name().as_bytes(),
        REMOVED_OWNERS_STORAGE,
    )
}

/// Migration V2 -> V3: drops `write_ability_chain_key` from `WriteAbilityConfig`.
///
/// The key was free-form, but attestors, relayers and the indexer all use `bytes32(chain_key)`, and
/// the contracts key Outboxes by the numeric chain key, so it is removed rather than validated. Each
/// stored config keeps its `message_attestation_enabled` flag. The migration also clears the
/// `WriteAbilityChainKeyOwners` index that runtime 147 built on asc-devnet.
///
/// Write-ability only exists on asc-dev, so only asc-devnet has configs to translate (two on
/// 2026-11-24, both on their own `bytes32(chain_key)`); elsewhere this only bumps the version.
pub struct MigrateV2ToV3<T>(PhantomData<T>);

impl<T: Config> OnRuntimeUpgrade for MigrateV2ToV3<T> {
    fn on_runtime_upgrade() -> Weight {
        let on_chain = Pallet::<T>::on_chain_storage_version();
        let target = StorageVersion::new(3);

        if on_chain >= target {
            log::info!(
                target: "runtime::supported_chains",
                "WriteAbilityConfig V3 migration: already at {target:?} or above (on_chain={on_chain:?}), skipping"
            );
            return T::DbWeight::get().reads(1);
        }

        let mut translated = 0u64;
        WriteAbilityConfigs::<T>::translate::<WriteAbilityConfigV2, _>(|_chain_key, old| {
            translated = translated.saturating_add(1);
            Some(WriteAbilityConfig {
                message_attestation_enabled: old.message_attestation_enabled,
            })
        });

        // The limit is a safety bound: the index held at most one entry per key ever configured.
        let cleared = frame_support::storage::unhashed::clear_prefix(
            &removed_owners_prefix::<T>(),
            Some(u32::MAX),
            None,
        );

        target.put::<Pallet<T>>();

        log::info!(
            target: "runtime::supported_chains",
            "WriteAbilityConfig V3 migration: translated {translated} config(s), cleared {} \
             WriteAbilityChainKeyOwners entr(ies), bumped storage version {on_chain:?} -> {target:?}",
            cleared.unique,
        );

        // reads: the version, each config and each cleared entry. writes: each config, each
        // cleared entry and the version.
        T::DbWeight::get().reads_writes(
            1u64.saturating_add(translated)
                .saturating_add(cleared.loops.into()),
            1u64.saturating_add(translated)
                .saturating_add(cleared.unique.into()),
        )
    }

    /// Records every config's `message_attestation_enabled` flag, so `post_upgrade` can check each
    /// one came through translation unchanged. Fails if a stored config is not in the V2 layout,
    /// since `translate` would drop it. Records nothing when the migration will skip.
    #[cfg(feature = "try-runtime")]
    fn pre_upgrade() -> Result<Vec<u8>, TryRuntimeError> {
        use parity_scale_codec::{DecodeAll, Encode};
        if Pallet::<T>::on_chain_storage_version() >= StorageVersion::new(3) {
            return Ok(None::<Vec<(ChainKey, bool)>>.encode());
        }
        let mut flags = Vec::new();
        for chain_key in WriteAbilityConfigs::<T>::iter_keys() {
            let raw = frame_support::storage::unhashed::get_raw(
                &WriteAbilityConfigs::<T>::hashed_key_for(chain_key),
            )
            .ok_or(TryRuntimeError::Other(
                "pre_upgrade: config vanished while reading",
            ))?;
            let old = WriteAbilityConfigV2::decode_all(&mut &raw[..]).map_err(|_| {
                TryRuntimeError::Other("pre_upgrade: a config is not in the V2 layout")
            })?;
            flags.push((chain_key, old.message_attestation_enabled));
        }
        Ok(Some(flags).encode())
    }

    #[cfg(feature = "try-runtime")]
    fn post_upgrade(state: Vec<u8>) -> Result<(), TryRuntimeError> {
        use parity_scale_codec::{Decode, DecodeAll};
        ensure!(
            Pallet::<T>::on_chain_storage_version() >= StorageVersion::new(3),
            "post_upgrade: storage version not updated"
        );
        let before = Option::<Vec<(ChainKey, bool)>>::decode(&mut &state[..])
            .map_err(|_| TryRuntimeError::Other("post_upgrade: bad pre_upgrade state"))?;
        if let Some(flags) = before {
            ensure!(
                WriteAbilityConfigs::<T>::iter_keys().count() == flags.len(),
                "post_upgrade: WriteAbilityConfigs changed its number of entries"
            );
            // Read the raw bytes: a plain `get` ignores trailing bytes, so a value left in the
            // V2 layout would decode as a V3 config with the key's first byte as its flag.
            for (chain_key, enabled) in flags {
                let raw = frame_support::storage::unhashed::get_raw(
                    &WriteAbilityConfigs::<T>::hashed_key_for(chain_key),
                )
                .ok_or(TryRuntimeError::Other(
                    "post_upgrade: a config was dropped in translation",
                ))?;
                let new = WriteAbilityConfig::decode_all(&mut &raw[..]).map_err(|_| {
                    TryRuntimeError::Other("post_upgrade: a config is not in the V3 layout")
                })?;
                ensure!(
                    new.message_attestation_enabled == enabled,
                    "post_upgrade: a config's message_attestation_enabled flag changed"
                );
            }
        }
        ensure!(
            !frame_support::storage::unhashed::contains_prefixed_key(&removed_owners_prefix::<T>()),
            "post_upgrade: WriteAbilityChainKeyOwners still has entries"
        );
        Ok(())
    }
}
