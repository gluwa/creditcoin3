//! Post-quantum signature verification precompiles following the Ethereum drafts.
//!
//! - [EIP-8051](https://eips.ethereum.org/EIPS/eip-8051): `VERIFY_MLDSA65` and `VERIFY_MLDSA87`,
//!   ML-DSA (FIPS 204) verification with an empty context string. Input is
//!   `message (32) || signature || public_key` in the FIPS 204 encodings; output is a 32-byte word,
//!   1 for a valid signature and 0 otherwise.
//! - [EIP-8052](https://eips.ethereum.org/EIPS/eip-8052): `FALCON_HASH_TO_POINT_SHAKE256` and
//!   `FALCON_CORE`, Falcon-512 verification split into the NIST hash-to-point and the core norm
//!   check. See [`falcon`] for the encodings.
//!
//! Both EIPs are drafts, so interfaces and addresses may still change. ML-DSA sits at the
//! provisional addresses of EIP-8051. EIP-8052 leaves its addresses to be decided, so the Falcon
//! precompiles sit in the Creditcoin band instead.
//!
//! Verification runs inside the runtime (WebAssembly), not as a native host function. Each
//! precompile charges the larger of the gas set by its EIP and a cost derived from WebAssembly
//! execution time, so it is never cheaper than the work it does. Once the Polkadot SDK offers
//! these schemes as host functions, the same precompiles can move onto them and be repriced
//! without changing their interface.
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod falcon;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

use alloc::{vec, vec::Vec};
use core::marker::PhantomData;
use fp_evm::{
    ExitError, ExitSucceed, Precompile, PrecompileFailure, PrecompileHandle, PrecompileOutput,
    PrecompileResult,
};
use frame_support::weights::Weight;
use libcrux_ml_dsa::{ml_dsa_65, ml_dsa_87};
use pallet_evm::GasWeightMapping;

/// Provisional EIP-8051 address of `VERIFY_MLDSA65`.
pub const VERIFY_MLDSA65_ADDRESS: u64 = 0x25;
/// Provisional EIP-8051 address of `VERIFY_MLDSA87`.
pub const VERIFY_MLDSA87_ADDRESS: u64 = 0x26;
/// Creditcoin address of `FALCON_HASH_TO_POINT_SHAKE256` (EIP-8052 addresses are not set yet).
pub const FALCON_HASH_TO_POINT_SHAKE256_ADDRESS: u64 = 5052;
/// Creditcoin address of `FALCON_CORE` (EIP-8052 addresses are not set yet).
pub const FALCON_CORE_ADDRESS: u64 = 5053;

pub const MESSAGE_LEN: usize = 32;
pub const ML_DSA_65_SIGNATURE_LEN: usize = 3309;
pub const ML_DSA_65_PUBLIC_KEY_LEN: usize = 1952;
pub const ML_DSA_87_SIGNATURE_LEN: usize = 4627;
pub const ML_DSA_87_PUBLIC_KEY_LEN: usize = 2592;

/// Gas set by EIP-8051 for `VERIFY_MLDSA65`.
pub const ML_DSA_65_EIP_GAS: u64 = 17_000;
/// Gas set by EIP-8051 for `VERIFY_MLDSA87`.
pub const ML_DSA_87_EIP_GAS: u64 = 27_000;
/// Gas set by EIP-8052 for each hash-to-point precompile.
pub const FALCON_HASH_TO_POINT_EIP_GAS: u64 = 1_000;
/// Gas set by EIP-8052 for `FALCON_CORE`.
pub const FALCON_CORE_EIP_GAS: u64 = 2_000;

// WebAssembly execution cost in `ref_time` picoseconds, converted to gas through the runtime's
// `GasWeightMapping`. ML-DSA-65 decode and verify measured about 100 µs under wasmtime 35 on a
// development machine; ML-DSA-87 is scaled from it by the EIP-8051 ratio. The Falcon figures are
// estimates from operation counts (one SHAKE256 stream; three 512-point NTTs). All carry a 2.5x
// margin and are placeholders until a benchmark on reference hardware replaces them.
pub const ML_DSA_65_REF_TIME: u64 = 250_000_000;
pub const ML_DSA_87_REF_TIME: u64 = 425_000_000;
pub const FALCON_HASH_TO_POINT_REF_TIME: u64 = 50_000_000;
pub const FALCON_CORE_REF_TIME: u64 = 100_000_000;

/// Gas charged: the EIP figure, or the WebAssembly cost if that is higher.
pub fn gas_cost<Runtime: pallet_evm::Config>(eip_gas: u64, ref_time: u64) -> u64 {
    let wasm_gas = Runtime::GasWeightMapping::weight_to_gas(Weight::from_parts(ref_time, 0));
    eip_gas.max(wasm_gas)
}

fn error(reason: &'static str) -> PrecompileFailure {
    PrecompileFailure::Error {
        exit_status: ExitError::Other(reason.into()),
    }
}

fn returned(output: Vec<u8>) -> PrecompileResult {
    Ok(PrecompileOutput {
        exit_status: ExitSucceed::Returned,
        output,
    })
}

/// A 32-byte big-endian word holding 0 or 1.
fn word(value: bool) -> Vec<u8> {
    let mut out = vec![0u8; 32];
    out[31] = u8::from(value);
    out
}

/// EIP-8051 `VERIFY_MLDSA65`.
pub struct VerifyMlDsa65<Runtime>(PhantomData<Runtime>);

impl<Runtime: pallet_evm::Config> Precompile for VerifyMlDsa65<Runtime> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(gas_cost::<Runtime>(ML_DSA_65_EIP_GAS, ML_DSA_65_REF_TIME))?;
        let input = handle.input();
        if input.len() != MESSAGE_LEN + ML_DSA_65_SIGNATURE_LEN + ML_DSA_65_PUBLIC_KEY_LEN {
            return Err(error("invalid input length"));
        }
        let (message, rest) = input.split_at(MESSAGE_LEN);
        let (signature, public_key) = rest.split_at(ML_DSA_65_SIGNATURE_LEN);
        let (Ok(signature), Ok(public_key)) = (signature.try_into(), public_key.try_into()) else {
            return Err(error("invalid input length"));
        };
        let valid = ml_dsa_65::portable::verify(
            &ml_dsa_65::MLDSA65VerificationKey::new(public_key),
            message,
            b"",
            &ml_dsa_65::MLDSA65Signature::new(signature),
        )
        .is_ok();
        returned(word(valid))
    }
}

/// EIP-8051 `VERIFY_MLDSA87`.
pub struct VerifyMlDsa87<Runtime>(PhantomData<Runtime>);

impl<Runtime: pallet_evm::Config> Precompile for VerifyMlDsa87<Runtime> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(gas_cost::<Runtime>(ML_DSA_87_EIP_GAS, ML_DSA_87_REF_TIME))?;
        let input = handle.input();
        if input.len() != MESSAGE_LEN + ML_DSA_87_SIGNATURE_LEN + ML_DSA_87_PUBLIC_KEY_LEN {
            return Err(error("invalid input length"));
        }
        let (message, rest) = input.split_at(MESSAGE_LEN);
        let (signature, public_key) = rest.split_at(ML_DSA_87_SIGNATURE_LEN);
        let (Ok(signature), Ok(public_key)) = (signature.try_into(), public_key.try_into()) else {
            return Err(error("invalid input length"));
        };
        let valid = ml_dsa_87::portable::verify(
            &ml_dsa_87::MLDSA87VerificationKey::new(public_key),
            message,
            b"",
            &ml_dsa_87::MLDSA87Signature::new(signature),
        )
        .is_ok();
        returned(word(valid))
    }
}

/// EIP-8052 `FALCON_HASH_TO_POINT_SHAKE256`.
///
/// Input: `message (32) || r (40) || s2_compressed (626)`. Output: the 896-byte challenge
/// polynomial, 14 bits per coefficient, big-endian. A malformed `s2_compressed` is an error.
pub struct FalconHashToPointShake256<Runtime>(PhantomData<Runtime>);

impl<Runtime: pallet_evm::Config> Precompile for FalconHashToPointShake256<Runtime> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(gas_cost::<Runtime>(
            FALCON_HASH_TO_POINT_EIP_GAS,
            FALCON_HASH_TO_POINT_REF_TIME,
        ))?;
        let input = handle.input();
        if input.len() != MESSAGE_LEN + falcon::SIGNATURE_LEN {
            return Err(error("invalid input length"));
        }
        let (message, signature) = input.split_at(MESSAGE_LEN);
        let (salt, compressed) = signature.split_at(falcon::SALT_LEN);
        if falcon::decompress(compressed).is_none() {
            return Err(error("invalid signature encoding"));
        }
        let challenge = falcon::hash_to_point(salt, message);
        returned(falcon::encode_modq(&challenge).to_vec())
    }
}

/// EIP-8052 `FALCON_CORE`.
///
/// Input: `signature (666) || public_key (896) || challenge (896)`. Output: a 32-byte word 1 for a
/// valid signature, and no data for a well-formed invalid one. Malformed inputs are errors.
pub struct FalconCore<Runtime>(PhantomData<Runtime>);

impl<Runtime: pallet_evm::Config> Precompile for FalconCore<Runtime> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(gas_cost::<Runtime>(
            FALCON_CORE_EIP_GAS,
            FALCON_CORE_REF_TIME,
        ))?;
        let input = handle.input();
        if input.len() != falcon::SIGNATURE_LEN + falcon::PUBLIC_KEY_LEN + falcon::CHALLENGE_LEN {
            return Err(error("invalid input length"));
        }
        let (signature, rest) = input.split_at(falcon::SIGNATURE_LEN);
        let (public_key, challenge) = rest.split_at(falcon::PUBLIC_KEY_LEN);
        let s2 = falcon::decompress(&signature[falcon::SALT_LEN..])
            .ok_or_else(|| error("invalid signature encoding"))?;
        let public_key =
            falcon::decode_modq(public_key).ok_or_else(|| error("invalid public key encoding"))?;
        let challenge =
            falcon::decode_modq(challenge).ok_or_else(|| error("invalid challenge encoding"))?;
        if falcon::verify_core(&s2, &public_key, &challenge) {
            returned(word(true))
        } else {
            returned(Vec::new())
        }
    }
}
