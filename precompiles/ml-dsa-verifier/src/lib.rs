//! Precompile verifying ML-DSA (FIPS 204) signatures.
//!
//! Exposes the pure (non-prehashed) external `ML-DSA.Verify` of FIPS 204 for the
//! ML-DSA-44 and ML-DSA-65 parameter sets, with the caller-supplied context string.
//! Verification is done by `libcrux-ml-dsa` with its portable backend.
#![cfg_attr(not(feature = "std"), no_std)]

use core::marker::PhantomData;
use fp_evm::PrecompileHandle;
use frame_support::weights::Weight;
use libcrux_ml_dsa::{ml_dsa_44, ml_dsa_65};
use pallet_evm::GasWeightMapping;
use precompile_utils::prelude::*;
use sp_core::ConstU32;
use sp_std::vec::Vec;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

pub const ML_DSA_44_PUBLIC_KEY_LEN: usize = 1312;
pub const ML_DSA_44_SIGNATURE_LEN: usize = 2420;
pub const ML_DSA_65_PUBLIC_KEY_LEN: usize = 1952;
pub const ML_DSA_65_SIGNATURE_LEN: usize = 3309;
/// FIPS 204 caps the context string at 255 bytes.
pub const MAX_CONTEXT_LEN: u32 = 255;

// Same bound and reasoning as the ed25519 verifier: it must stay reachable under the
// EIP-7623 calldata floor at BLOCK_GAS_LIMIT (75_000_000), which admits ~1.87 MB.
type MaxMessageSize = ConstU32<1_700_000>;
type MaxContextSize = ConstU32<MAX_CONTEXT_LEN>;
// The bounds are the largest supported encoding; the exact length per parameter set is
// checked in the call, so a wrong length reverts with a precise reason.
type MaxPublicKeySize = ConstU32<{ ML_DSA_65_PUBLIC_KEY_LEN as u32 }>;
type MaxSignatureSize = ConstU32<{ ML_DSA_65_SIGNATURE_LEN as u32 }>;

/// Verification cost in `ref_time` picoseconds, converted to gas through the runtime's
/// `GasWeightMapping`, so the gas price follows each profile's weight-per-gas.
///
/// Measured decode+verify under wasmtime 35 (the node's executor) on a development
/// machine: ~57 µs (ML-DSA-44) and ~100 µs (ML-DSA-65), plus ~2.3 ns per message byte
/// for SHAKE-256. The constants carry a 2.5x margin for slower reference hardware.
/// They are placeholders until a benchmark on reference hardware replaces them.
pub const ML_DSA_44_VERIFY_REF_TIME: u64 = 150_000_000;
pub const ML_DSA_65_VERIFY_REF_TIME: u64 = 250_000_000;
pub const VERIFY_REF_TIME_PER_BYTE: u64 = 5_000;

/// Precompile for verifying ML-DSA signatures.
pub struct MlDsaVerifierPrecompile<Runtime>(PhantomData<Runtime>);

#[derive(Clone, Copy)]
enum ParameterSet {
    MlDsa44,
    MlDsa65,
}

impl ParameterSet {
    fn base_ref_time(self) -> u64 {
        match self {
            Self::MlDsa44 => ML_DSA_44_VERIFY_REF_TIME,
            Self::MlDsa65 => ML_DSA_65_VERIFY_REF_TIME,
        }
    }
}

/// Gas charged for one verification over `hashed_bytes` of message and context.
pub fn verify_gas<Runtime: pallet_evm::Config>(base_ref_time: u64, hashed_bytes: usize) -> u64 {
    let ref_time =
        base_ref_time.saturating_add(VERIFY_REF_TIME_PER_BYTE.saturating_mul(hashed_bytes as u64));
    Runtime::GasWeightMapping::weight_to_gas(Weight::from_parts(ref_time, 0))
}

#[precompile_utils::precompile]
impl<Runtime> MlDsaVerifierPrecompile<Runtime>
where
    Runtime: pallet_evm::Config,
{
    /// Verifies an ML-DSA-44 signature (FIPS 204, pure, with context).
    ///
    /// Reverts if the signature or public key does not have the ML-DSA-44 length.
    /// Returns `false` for a well-formed but invalid signature.
    #[precompile::public("verifyMlDsa44(bytes,bytes,bytes,bytes)")]
    #[precompile::view]
    fn verify_ml_dsa_44(
        handle: &mut impl PrecompileHandle,
        message: BoundedBytes<MaxMessageSize>,
        context: BoundedBytes<MaxContextSize>,
        signature: BoundedBytes<MaxSignatureSize>,
        public_key: BoundedBytes<MaxPublicKeySize>,
    ) -> EvmResult<bool> {
        Self::verify(
            handle,
            ParameterSet::MlDsa44,
            message,
            context,
            signature,
            public_key,
        )
    }

    /// Verifies an ML-DSA-65 signature (FIPS 204, pure, with context).
    ///
    /// Reverts if the signature or public key does not have the ML-DSA-65 length.
    /// Returns `false` for a well-formed but invalid signature.
    #[precompile::public("verifyMlDsa65(bytes,bytes,bytes,bytes)")]
    #[precompile::view]
    fn verify_ml_dsa_65(
        handle: &mut impl PrecompileHandle,
        message: BoundedBytes<MaxMessageSize>,
        context: BoundedBytes<MaxContextSize>,
        signature: BoundedBytes<MaxSignatureSize>,
        public_key: BoundedBytes<MaxPublicKeySize>,
    ) -> EvmResult<bool> {
        Self::verify(
            handle,
            ParameterSet::MlDsa65,
            message,
            context,
            signature,
            public_key,
        )
    }
}

impl<Runtime> MlDsaVerifierPrecompile<Runtime>
where
    Runtime: pallet_evm::Config,
{
    fn verify(
        handle: &mut impl PrecompileHandle,
        set: ParameterSet,
        message: BoundedBytes<MaxMessageSize>,
        context: BoundedBytes<MaxContextSize>,
        signature: BoundedBytes<MaxSignatureSize>,
        public_key: BoundedBytes<MaxPublicKeySize>,
    ) -> EvmResult<bool> {
        let message: Vec<u8> = message.into();
        let context: Vec<u8> = context.into();
        let signature: Vec<u8> = signature.into();
        let public_key: Vec<u8> = public_key.into();

        // Charge the full cost before any cryptographic work, including the reverting paths.
        handle.record_cost(verify_gas::<Runtime>(
            set.base_ref_time(),
            message.len().saturating_add(context.len()),
        ))?;

        let valid = match set {
            ParameterSet::MlDsa44 => {
                let signature = <[u8; ML_DSA_44_SIGNATURE_LEN]>::try_from(signature)
                    .map_err(|_| revert("Invalid signature length for ML-DSA-44"))?;
                let public_key = <[u8; ML_DSA_44_PUBLIC_KEY_LEN]>::try_from(public_key)
                    .map_err(|_| revert("Invalid public key length for ML-DSA-44"))?;
                ml_dsa_44::portable::verify(
                    &ml_dsa_44::MLDSA44VerificationKey::new(public_key),
                    &message,
                    &context,
                    &ml_dsa_44::MLDSA44Signature::new(signature),
                )
                .is_ok()
            }
            ParameterSet::MlDsa65 => {
                let signature = <[u8; ML_DSA_65_SIGNATURE_LEN]>::try_from(signature)
                    .map_err(|_| revert("Invalid signature length for ML-DSA-65"))?;
                let public_key = <[u8; ML_DSA_65_PUBLIC_KEY_LEN]>::try_from(public_key)
                    .map_err(|_| revert("Invalid public key length for ML-DSA-65"))?;
                ml_dsa_65::portable::verify(
                    &ml_dsa_65::MLDSA65VerificationKey::new(public_key),
                    &message,
                    &context,
                    &ml_dsa_65::MLDSA65Signature::new(signature),
                )
                .is_ok()
            }
        };

        Ok(valid)
    }
}
