//! Message-vote signing (confluence §7.3 A5 / §6.3).
//!
//! Message votes use **ECDSA / secp256k1** to match the reference `EOAValidator`, distinct from the
//! BLS scheme used for block attestations (§6.7). Each attestor signs the EIP-712 digest of
//! `MessageVote(messageId, inbox)` under the validator's domain (see
//! [`write_ability::hash::MessageVoteDomain`]) — **no** EIP-191 / `personal_sign` prefix —
//! producing a 65-byte `(r, s, v)` signature that `ecrecover` on-chain maps back to the signer's
//! EVM address. [`MessageSigner::sign`] itself signs whatever 32-byte digest it is handed; the
//! same key also signs set-update and EVM-registration digests.
//!
//! The EVM signing key is derived deterministically from the attestor's existing secret with domain
//! separation, so an operator manages one secret and gets a stable EVM address to register in the
//! validator's attestor set (§6.3 option B). The signed bytes and recovery here are byte-identical
//! to what `message-relayer` recovers (`recover_address_from_prehash` over the same 65 bytes).

use alloy::primitives::{keccak256, Address, Signature, B256};
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use anyhow::{Context, Result};

/// Domain-separation tag so the derived EVM key is independent of the BLS / ed25519 / Substrate
/// keys derived from the same seed.
const EVM_SIGNER_DOMAIN: &[u8] = b"usc/write-ability/evm-signer/v1";

/// Holds the attestor's EVM message-vote signing key.
#[derive(Clone)]
pub struct MessageSigner {
    signer: PrivateKeySigner,
    address: Address,
}

impl MessageSigner {
    /// Derive the EVM signing key from the attestor's 32-byte seed (domain-separated).
    pub fn from_seed(seed: &[u8; 32]) -> Result<Self> {
        let mut preimage = Vec::with_capacity(EVM_SIGNER_DOMAIN.len() + seed.len());
        preimage.extend_from_slice(EVM_SIGNER_DOMAIN);
        preimage.extend_from_slice(seed);
        let derived = keccak256(&preimage);
        let signer = PrivateKeySigner::from_slice(derived.as_slice())
            .context("derived EVM signing key is invalid (zero or >= curve order)")?;
        let address = signer.address();
        Ok(Self { signer, address })
    }

    /// The EVM address that must be registered in the on-chain `EOAValidator` attestor set.
    #[must_use]
    pub fn address(&self) -> Address {
        self.address
    }

    /// Sign a 32-byte digest as-is (no EIP-191 prefix) → 65-byte `(r, s, v)`. Callers pass the
    /// typed digest for what they sign; a message vote is `MessageVoteDomain::digest(messageId)`.
    pub fn sign(&self, digest: &B256) -> Result<[u8; 65]> {
        let sig = self
            .signer
            .sign_hash_sync(digest)
            .context("ECDSA sign over digest failed")?;
        Ok(sig.as_bytes())
    }
}

/// secp256k1 group order / 2, big-endian. `EOAValidator` (EIP-2) rejects any `s` above it.
const SECP256K1_HALF_ORDER_BE: [u8; 32] = [
    0x7F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0x5D, 0x57, 0x6E, 0x73, 0x57, 0xA4, 0x50, 0x1D, 0xDF, 0xE9, 0x2F, 0x46, 0x68, 0x1B, 0x20, 0xA0,
];

/// Whether `raw` is the one encoding `EOAValidator` accepts: `v` exactly 27 or 28 and `s` at most
/// the half order. alloy's parser is looser (it takes `v` of 0/1 and normalizes a high `s`), so
/// without this check other encodings of the same signature recover to the same signer.
/// [`MessageSigner::sign`] always produces this encoding.
#[must_use]
pub fn is_canonical(raw: &[u8; 65]) -> bool {
    matches!(raw[64], 27 | 28) && raw[32..64] <= SECP256K1_HALF_ORDER_BE[..]
}

/// Recover the EVM signer address from a 65-byte signature over `digest`. Mirrors the
/// relayer's `recover_signer` so both sides agree on who signed, including refusing any
/// encoding other than the canonical one (see [`is_canonical`]).
pub fn recover_signer(digest: &B256, raw: &[u8; 65]) -> Result<Address> {
    anyhow::ensure!(is_canonical(raw), "non-canonical signature encoding");
    let sig: Signature = raw[..]
        .try_into()
        .map_err(|e| anyhow::anyhow!("malformed signature bytes: {e}"))?;
    sig.recover_address_from_prehash(digest)
        .map_err(|e| anyhow::anyhow!("ecrecover failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_key_is_deterministic() {
        let seed = [7u8; 32];
        let a = MessageSigner::from_seed(&seed).unwrap();
        let b = MessageSigner::from_seed(&seed).unwrap();
        assert_eq!(a.address(), b.address());
    }

    #[test]
    fn different_seeds_give_different_addresses() {
        let a = MessageSigner::from_seed(&[1u8; 32]).unwrap();
        let b = MessageSigner::from_seed(&[2u8; 32]).unwrap();
        assert_ne!(a.address(), b.address());
    }

    #[test]
    fn sign_then_recover_round_trips() {
        let signer = MessageSigner::from_seed(&[42u8; 32]).unwrap();
        let hash = B256::from([0x11u8; 32]);
        let sig = signer.sign(&hash).unwrap();
        let recovered = recover_signer(&hash, &sig).unwrap();
        assert_eq!(recovered, signer.address());
    }

    #[test]
    fn only_the_canonical_encoding_recovers() {
        let signer = MessageSigner::from_seed(&[42u8; 32]).unwrap();
        let hash = B256::from([0x11u8; 32]);
        let canonical = signer.sign(&hash).unwrap();
        assert!(is_canonical(&canonical));
        assert_eq!(recover_signer(&hash, &canonical).unwrap(), signer.address());

        // `v` as 0/1 instead of 27/28.
        let mut zero_based = canonical;
        zero_based[64] -= 27;
        // The high-`s` twin: s' = n - s with the parity flipped.
        let mut high_s = canonical;
        let n = alloy::primitives::U256::from_str_radix(
            "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141",
            16,
        )
        .unwrap();
        let s = alloy::primitives::U256::from_be_slice(&canonical[32..64]);
        high_s[32..64].copy_from_slice(&(n - s).to_be_bytes::<32>());
        high_s[64] = if canonical[64] == 27 { 28 } else { 27 };

        for twin in [zero_based, high_s] {
            assert!(!is_canonical(&twin));
            assert!(recover_signer(&hash, &twin).is_err());
            // alloy alone would still recover the same signer from it.
            let parsed: Signature = twin[..].try_into().unwrap();
            assert_eq!(
                parsed.recover_address_from_prehash(&hash).unwrap(),
                signer.address()
            );
        }
    }

    #[test]
    fn recovery_is_hash_sensitive() {
        let signer = MessageSigner::from_seed(&[42u8; 32]).unwrap();
        let sig = signer.sign(&B256::from([0x11u8; 32])).unwrap();
        // A signature over a different hash must not recover to our address.
        let other = recover_signer(&B256::from([0x22u8; 32]), &sig).unwrap();
        assert_ne!(other, signer.address());
    }
}
