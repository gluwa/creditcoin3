#![cfg_attr(not(feature = "std"), no_std)]

use core::marker::PhantomData;
use fp_evm::PrecompileHandle;
use precompile_utils::prelude::*;
use sp_core::{sr25519, ConstU32, H256};
use sp_io::crypto::sr25519_verify;
use sp_std::vec::Vec;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

/// Precompile for verifying Substrate sr25519 signatures.
pub struct Sr25519VerifierPrecompile<Runtime>(PhantomData<Runtime>);

// Maximum message size, 1.7MB.
//
// This bound has to stay reachable under EIP-7623's calldata floor, which prices a
// transaction at `21000 + 10*zero + 40*non_zero` calldata bytes and hard-rejects one whose
// gas limit falls below that. An all-non-zero message therefore costs ~40 gas per byte, so
// BLOCK_GAS_LIMIT (75_000_000) admits at most (75_000_000 - 21000) / 40 = 1_874_475 bytes.
// The previous 3MB bound sat above that ceiling and was unreachable: a 3MB message needed
// 125_850_120 gas, so the transaction died on the floor check before this precompile ran,
// and callers saw an out-of-gas with no revert data instead of a size error.
type MaxMessageSize = ConstU32<1_700_000>;

// 64 bytes for sr25519 signature
type SR25519SignatureBytes = ConstU32<64>;

// Gas costs for signature verification
// Base cost comparable to ECRECOVER (3000 gas) which does ECDSA verification + recovery
// SR25519 verification is similar in computational cost to ECDSA verification but its more compute intensive, so 3500 gas
const GAS_BASE_VERIFY: u64 = 3_500; // Base cost for cryptographic signature verification
const GAS_PER_MESSAGE_BYTE: u64 = 3; // Per-byte cost of the call input (message included)

#[precompile_utils::precompile]
impl<Runtime> Sr25519VerifierPrecompile<Runtime>
where
    Runtime: pallet_evm::Config,
{
    /// Charge for the whole call input before the macro decodes `message`, so a call that
    /// fails to decode (e.g. an oversized signature) still pays for the bytes it copied.
    #[precompile::pre_check]
    fn charge_input(handle: &mut impl PrecompileHandle) -> EvmResult<()> {
        let input_len = handle.input().len() as u64;
        handle.record_cost(
            GAS_BASE_VERIFY.saturating_add(GAS_PER_MESSAGE_BYTE.saturating_mul(input_len)),
        )?;
        Ok(())
    }

    /// Verifies an sr25519 signature.
    ///
    /// # Arguments
    /// * `message` - The message that was signed
    /// * `signature` - The 64-byte sr25519 signature
    /// * `public_key` - The 32-byte sr25519 public key
    ///
    /// # Returns
    /// * `bool` - true if the signature is valid, false otherwise
    #[precompile::public("verify(bytes,bytes,bytes32)")]
    #[precompile::view]
    fn verify(
        _handle: &mut impl PrecompileHandle,
        message: BoundedBytes<MaxMessageSize>,
        signature: BoundedBytes<SR25519SignatureBytes>,
        public_key: H256,
    ) -> EvmResult<bool> {
        let message_bytes: Vec<u8> = message.into();
        let signature_bytes: Vec<u8> = signature.into();

        if signature_bytes.len() != 64 {
            return Err(revert("Invalid signature length: must be exactly 64 bytes"));
        }

        let mut sig_raw = [0u8; 64];
        sig_raw.copy_from_slice(&signature_bytes);
        let sig = sr25519::Signature::from_raw(sig_raw);

        // An unset (all-zero) key is never a valid signer.
        if public_key.is_zero() {
            return Ok(false);
        }

        // Convert public key to sr25519::Public
        let public = sr25519::Public::from_raw(public_key.0);

        // Verify the signature
        let is_valid = sr25519_verify(&sig, &message_bytes, &public);

        Ok(is_valid)
    }
}
