use crate::MaxEncodedTxBytes;
use attestor_primitives::block::ContinuityProof;
use ethabi::Token;
use fp_evm::{ExitError, PrecompileFailure, PrecompileHandle};
use frame_support::{
    dispatch::{GetDispatchInfo, PostDispatchInfo},
    sp_runtime::traits::Dispatchable,
};
use log::debug;
use pallet_evm::AddressMapping;
use precompile_utils::{evm::logs::log3, prelude::*};
use sp_core::H256;
use sp_std::vec::Vec;

use crate::{BlockProverPrecompile, SELECTOR_LOG_TRANSACTION_VERIFIED};
use merkle::TransactionMerkleProof;

// Gas cost constants
// Based on realistic Solidity implementation costs with precompile efficiency gains:
// - Keccak256 in Solidity: ~30 + 6/word, in precompile: ~10x faster
// - SLOAD: 2,100 (warm) / 2,600 (cold)
//
// Gas Model:
// - Raw input: copy per word (INPUT_DECODE_WORD_COST) plus EVM memory expansion
//   (3 per word + words²/512), whoever the caller is
// - Transaction data: the leaf copy (LEAF_COPY_WORD_COST) plus the Keccak-256 rate
// - Hash operations: Keccak-256 hash cost = 30 base + 6 per word
//   - Merkle sibling: hash_inner(left, right) = 65 bytes = 3 words = 48 gas
//   - Continuity block: hash_payload(height, root, prev_digest) = 72 bytes = 3 words = 48 gas
// Used for both Merkle sibling verification and continuity block hashing
// Gas costs properly account for all computational work, no separate weight tracking needed
pub const CONTINUITY_BLOCK_HASH_COST: u64 = 48; // Keccak-256 hash cost: 30 base + 6 per word (3-word inputs = 48 gas)

// Gas cost for a storage lookup (matches cold SLOAD)
pub const GAS_STORAGE_LOOKUP: u64 = 2_600;

// Keccak-256 pricing (matches the EVM `KECCAK256` opcode): 30 base + 6 per 32-byte word.
pub const KECCAK_BASE_COST: u64 = 30;
pub const KECCAK_WORD_COST: u64 = 6;

/// Gas charged per 32-byte word of raw precompile input.
/// Matches the EVM copy rate (`CALLDATACOPY`/`MCOPY`: 3 gas per word).
pub const INPUT_DECODE_WORD_COST: u64 = 3;

/// Linear part of the EVM memory expansion cost: 3 gas per 32-byte word.
pub const MEMORY_WORD_COST: u64 = 3;

/// Quadratic part of the EVM memory expansion cost: `words² / 512`.
pub const MEMORY_QUADRATIC_DIVISOR: u64 = 512;

/// Gas charged per 32-byte word for copying the transaction bytes into the prefixed
/// leaf buffer in `hash_leaf` (an `MCOPY` in EVM terms: 3 gas per word).
pub const LEAF_COPY_WORD_COST: u64 = 3;

/// Number of 32-byte words needed to hold `len` bytes.
pub(crate) fn words(len: usize) -> u64 {
    (len as u64).div_ceil(32)
}

/// EVM memory expansion cost for a fresh region of `words` words:
/// `3 * words + words² / 512`, as charged by the EVM when a call frame grows its memory.
pub fn memory_expansion_gas(words: u64) -> Option<u64> {
    let linear = MEMORY_WORD_COST.checked_mul(words)?;
    let quadratic = words.checked_mul(words)? / MEMORY_QUADRATIC_DIVISOR;
    linear.checked_add(quadratic)
}

/// Gas for receiving and decoding `input_len` bytes of raw input.
///
/// The node copies the input into its own buffers before decoding. A contract doing the same
/// work would pay `CALLDATACOPY` (3 gas per word) plus memory expansion for the buffer, so the
/// precompile charges the same. This is what a caller pays even when it passes a buffer from
/// its own memory, where the transaction's calldata charge does not apply.
pub fn input_decode_gas(input_len: usize) -> Option<u64> {
    let words = words(input_len);
    INPUT_DECODE_WORD_COST
        .checked_mul(words)?
        .checked_add(memory_expansion_gas(words)?)
}

/// Gas for `hash_leaf` over `tx_bytes_len` bytes: copying the bytes behind a one-byte prefix
/// (3 gas per word) and Keccak-256 over the result (30 + 6 per word).
pub fn leaf_hash_gas(tx_bytes_len: usize) -> Option<u64> {
    let words = words(tx_bytes_len.saturating_add(1));
    LEAF_COPY_WORD_COST
        .checked_add(KECCAK_WORD_COST)?
        .checked_mul(words)?
        .checked_add(KECCAK_BASE_COST)
}

/// Hard upper bound on the number of continuity roots accepted in a single proof.
///
/// A legitimate continuity proof spans the gap between the query height and the
/// anchoring attestation/checkpoint. The current per-chain gap is
/// `attestation_interval * checkpoint_interval`, but both are mutable, so a proof
/// into a historically-checkpointed region may legitimately span a wider gap than
/// the current config implies and the historical width is not recorded on-chain.
/// This ceiling is therefore deliberately *loose*: it sits far above any plausible
/// historical checkpoint spacing so it never rejects a valid proof, while still
/// failing fast on pathological inputs (e.g. the ~100k-root case) before any
/// allocation/hashing work.
///
/// This is defence-in-depth, not a soundness gate: the per-root work is already
/// gas-metered at the EVM keccak rate, and an oversized proof can only reach the
/// revert path (success requires a real attestation/checkpoint at the final block,
/// which an attacker cannot fabricate). It mirrors the bounded arrays used
/// elsewhere in this precompile (`MaxBatchSize`, `MaxEncodedTxBytes`).
///
/// Defined next to the `ContinuityProof` type so the two cannot drift apart.
pub const MAX_CONTINUITY_ROOTS: usize = attestor_primitives::block::MAX_CONTINUITY_ROOTS as usize;

// Gas cost constants for calculateTxIndex
// Base cost: 10 gas units
pub const CALCULATE_TX_INDEX_BASE_COST: u64 = 10;
// Per iteration cost: 18 gas units per merkle path length
pub const CALCULATE_TX_INDEX_ITERATION_COST: u64 = 18;

impl<Runtime> BlockProverPrecompile<Runtime>
where
    Runtime: pallet_evm::Config
        + frame_system::Config
        + pallet_attestation::Config
        + pallet_supported_chains::Config,
    Runtime::Hash: Into<H256>,
    H256: Into<Runtime::Hash>,
    Runtime::RuntimeCall: Dispatchable<PostInfo = PostDispatchInfo> + GetDispatchInfo,
    <Runtime::RuntimeCall as Dispatchable>::RuntimeOrigin: From<Option<Runtime::AccountId>>,
    Runtime::AccountId: From<[u8; 32]>,
    <Runtime as pallet_evm::Config>::AddressMapping: AddressMapping<Runtime::AccountId>,
{
    /// Charge gas for merkle proof verification: the leaf hash over the transaction bytes
    /// plus one inner hash per sibling.
    fn charge_query_gas(
        handle: &mut impl PrecompileHandle,
        tx_bytes_len: usize,
        merkle_siblings_len: usize,
    ) -> EvmResult<()> {
        let out_of_gas = PrecompileFailure::Error {
            exit_status: ExitError::OutOfGas,
        };

        // `hash_leaf` copies the transaction bytes behind a one-byte prefix and hashes them.
        let leaf_gas = leaf_hash_gas(tx_bytes_len).ok_or(out_of_gas.clone())?;
        let siblings_gas = CONTINUITY_BLOCK_HASH_COST
            .checked_mul(merkle_siblings_len as u64)
            .ok_or(out_of_gas.clone())?;
        handle.record_cost(leaf_gas.checked_add(siblings_gas).ok_or(out_of_gas)?)?;

        Ok(())
    }

    /// Verify merkle proof for transaction inclusion
    ///
    /// Charges gas for the leaf hash and the merkle path before hashing.
    ///
    /// # Returns
    /// `true` if the merkle proof is valid, `false` otherwise
    fn verify_merkle_proof(
        handle: &mut impl PrecompileHandle,
        merkle_proof: &TransactionMerkleProof,
        tx_bytes: &[u8],
    ) -> EvmResult<bool> {
        // Charge for the leaf hash and the merkle path before doing the work
        Self::charge_query_gas(handle, tx_bytes.len(), merkle_proof.siblings.len())?;

        Ok(merkle_proof.verify(tx_bytes))
    }

    /// Calculate transaction index from Merkle proof siblings
    ///
    /// Reconstructs the transaction index by working from leaf to root.
    /// The `is_left` flags in siblings indicate the path taken through the tree.
    /// Siblings are stored from leaf level to root level.
    /// - If sibling is left (`is_left = true`), current node was right, so bit = 1
    /// - If sibling is right (`is_left = false`), current node was left, so bit = 0
    ///
    /// # Returns
    /// The transaction index (leaf position in the Merkle tree).
    ///
    /// # Errors
    /// Returns an error if the merkle proof has more than 64 siblings, which would cause
    /// a bit shift overflow (u64 can only represent 64 bits, positions 0-63).
    pub(crate) fn calculate_tx_index_impl(merkle_proof: &TransactionMerkleProof) -> EvmResult<u64> {
        if merkle_proof.siblings.is_empty() {
            // Single transaction case
            return Ok(0);
        }

        // Validate that we don't exceed u64 bit capacity (64 bits = positions 0-63)
        // A u64 can only represent transaction indices up to 2^64 - 1, which requires
        // at most 64 siblings (bit positions 0-63).
        if merkle_proof.siblings.len() > 64 {
            return Err(PrecompileFailure::Error {
                exit_status: ExitError::Other("Merkle proof has too many siblings (max 64)".into()),
            });
        }

        // Reconstruct the index by working from leaf to root
        // Siblings are stored from leaf level (first) to root level (last)
        // The least significant bit corresponds to the leaf level
        let mut tx_index = 0u64;

        // Process siblings from leaf to root (forward order)
        // We've validated that siblings.len() <= 64, so bit_position will be 0-63
        for (bit_position, sibling) in merkle_proof.siblings.iter().enumerate() {
            // If sibling is on the left, current node was on the right (bit = 1)
            // If sibling is on the right, current node was on the left (bit = 0)
            if sibling.is_left {
                // Sibling is left, so we were right - set bit to 1
                // Safe: bit_position is guaranteed to be < 64 due to validation above
                tx_index |= 1u64 << bit_position;
            }
            // If sibling is right, we were left - bit stays 0
        }

        Ok(tx_index)
    }

    /// Core implementation for verifying a blockchain query
    ///
    /// Following the POC structure from BlockProver.sol:
    /// 1. Verify merkle proof for the transaction
    /// 2. Verify the query block exists in continuity chain and merkle root matches
    /// 3. Verify continuity proof chain validity
    /// 4. Verify final digest matches a checkpoint or attestation
    ///
    /// # Parameters
    /// - `handle`: EVM precompile handle for gas accounting and logging
    /// - `chain_key`: Chain key identifier
    /// - `height`: Block height to query
    /// - `encoded_transaction`: Raw transaction data to verify
    /// - `merkle_proof`: Proof of transaction inclusion in the block
    /// - `continuity_proof`: Optimized continuity proof (roots[0] is at queryHeight)
    /// - `emit_events`: Whether to emit events (true for non-view functions)
    ///
    /// # Returns
    /// `true` on success
    ///
    /// # Reverts with specific error messages
    /// - "Continuity chain cannot be empty"
    /// - "Transaction data cannot be empty"
    /// - "Merkle proof validation failed"
    /// - "Query block not found in continuity chain"
    /// - "Merkle root mismatch"
    /// - "Continuity chain validation failed"
    pub fn verify_impl(
        handle: &mut impl PrecompileHandle,
        chain_key: u64,
        height: u64,
        encoded_transaction: BoundedBytes<MaxEncodedTxBytes>,
        merkle_proof: TransactionMerkleProof,
        continuity_proof: ContinuityProof,
        emit_events: bool,
    ) -> EvmResult<bool> {
        // For single query: roots[0] is at queryHeight (query block at index 0)
        let start_block_number = height;

        // Convert bounded bytes to Vec<u8>
        let tx_bytes: Vec<u8> = encoded_transaction.into();

        // Validate inputs
        // Note: Technically redundant - Merkle proof verification would fail if proof doesn't match,
        // but this provides clearer error messages for empty transaction data
        if tx_bytes.is_empty() {
            debug!(
                "Empty transaction data submitted for query: chain_key={chain_key}, height={height}"
            );
            return Self::revert_with_message("Transaction data cannot be empty");
        }

        // Gas costs (CONTINUITY_BLOCK_HASH_COST) already account for all computational work
        // No separate weight tracking needed - gas is the single source of truth for resource consumption

        // Step 1: Verify merkle proof for the transaction (gas charged inside)
        // Verify the cheaper operation first - if Merkle proof fails, we can fail fast
        // without computing expensive continuity chain digests
        if !Self::verify_merkle_proof(handle, &merkle_proof, &tx_bytes)? {
            debug!("Merkle proof validation failed for chain_key={chain_key}, height={height}");
            return Self::revert_with_message("Merkle proof validation failed");
        }

        // Step 2: Verify the query block exists in continuity proof and merkle root matches
        // Check that continuity proof contains the Merkle root before verifying continuity chain
        // Note: Empty continuity proof check is redundant here - find_query_block_index will return None
        // if roots.is_empty(), which will fail with "Query block not found in continuity chain"
        let query_block_idx = match continuity_proof
            .find_query_block_index(start_block_number, height)
        {
            Some(idx) => idx,
            None => return Self::revert_with_message("Query block not found in continuity chain"),
        };

        // Verify that the continuity proof's root matches the Merkle proof's root
        // For single queries: query_block_idx is 0 (roots[0] is at queryHeight)
        let query_root = &continuity_proof.roots[query_block_idx];
        if *query_root != merkle_proof.root {
            return Self::revert_with_message("Merkle root mismatch");
        }

        // Step 3: Verify continuity proof chain (gas charged inside, computes digests on-chain)
        // This validates the chain structure and verifies digests match attestations/checkpoints
        // We do this last since it's the most expensive operation, but now we know:
        // - Merkle proof is valid
        // - Continuity proof contains the correct root
        crate::BlockProverPrecompile::<Runtime>::verify_continuity_chain(
            handle,
            &continuity_proof,
            start_block_number,
            chain_key,
            height,
        )?;

        // Emit TransactionVerified event on success
        if emit_events {
            let tx_index = Self::calculate_tx_index_impl(&merkle_proof)?;
            // chain_key and height are indexed (topics), transactionIndex is in data
            let event_data = ethabi::encode(&[Token::Uint(tx_index.into())]);

            log3(
                handle.context().address,
                SELECTOR_LOG_TRANSACTION_VERIFIED,
                H256::from_low_u64_be(chain_key), // First indexed topic: chain_key
                H256::from_low_u64_be(height),    // Second indexed topic: height
                event_data,                       // Data: transactionIndex
            )
            .record(handle)?;
        }

        Ok(true)
    }

    /// Internal implementation for batch queries verification
    ///
    /// Optimizes verification by validating the shared continuity chain once,
    /// then verifying each query's merkle proof individually.
    /// This approach saves ~40% gas compared to individual verifications.
    ///
    /// # Parameters
    /// - `handle`: EVM precompile handle for gas accounting and logging
    /// - `chain_key`: Chain key identifier
    /// - `heights`: Vector of block heights to verify
    /// - `encoded_transactions`: Transaction data for each query
    /// - `merkle_proofs`: Merkle proofs for each query
    /// - `shared_continuity_proof`: Single continuity proof covering all query heights
    /// - `emit_events`: Whether to emit TransactionVerified events for each successful transaction
    ///
    /// # Returns
    /// `true` on success
    ///
    /// # Verification Flow
    /// 1. Validate input arrays have matching lengths
    /// 2. Verify shared continuity chain once (major gas savings)
    /// 3. For each query:
    ///    - Verify merkle proof for transaction inclusion
    ///    - Verify query block digest matches continuity chain
    ///    - Track success/failure
    ///
    /// # Note
    /// Individual query failures cause the batch to revert immediately (no partial success).
    /// Events are only emitted for successfully verified transactions before any failure occurs.
    pub fn verify_batch_impl(
        handle: &mut impl PrecompileHandle,
        chain_key: u64,
        heights: Vec<u64>,
        encoded_transactions: Vec<BoundedBytes<MaxEncodedTxBytes>>,
        merkle_proofs: Vec<TransactionMerkleProof>,
        shared_continuity_proof: ContinuityProof,
        emit_events: bool,
    ) -> EvmResult<bool> {
        let num_queries = heights.len();

        debug!("Processing batch of {num_queries} queries");

        // Validate input arrays have same length
        if heights.len() != encoded_transactions.len() || heights.len() != merkle_proofs.len() {
            return Self::revert_with_message(
                "Should have the same number of heights, encoded transactions, and merkle proofs",
            );
        }

        // Check for empty queries
        if heights.is_empty() {
            return Self::revert_with_message("Should have at least one height");
        }

        // Find min and max block heights from all queries in a single pass
        let mut min_height: Option<u64> = None;
        let mut max_height: Option<u64> = None;

        for height in heights.iter() {
            min_height = Some(min_height.map_or(*height, |m| m.min(*height)));
            max_height = Some(max_height.map_or(*height, |m| m.max(*height)));
        }
        let min_height = min_height.unwrap();
        let max_height = max_height.unwrap();

        // For batch queries: roots[0] is at min(queryHeights) (query block at index 0)
        let start_block_number = min_height;

        // Verify continuity chain covers the range of all queries
        // Note: Empty continuity proof check is redundant - if roots.is_empty(), then
        // last_block_number calculation would underflow. We check this explicitly to avoid panic.
        if shared_continuity_proof.roots.is_empty() {
            return Self::revert_with_message("Continuity chain cannot be empty");
        }

        // `start_block_number` and the proof length are caller-supplied. The earlier emptiness
        // check guarantees `roots.len() >= 1`, but their sum can still wrap `u64`. Reject
        // overflow explicitly so overflow-checking builds don't panic and release builds
        // don't silently wrap into a spuriously-low `last_block_number`.
        let roots_len_minus_one = (shared_continuity_proof.roots.len() as u64).saturating_sub(1);
        let last_block_number = match start_block_number.checked_add(roots_len_minus_one) {
            Some(n) => n,
            None => {
                return Self::revert_with_message("Continuity chain range overflows u64");
            }
        };
        if last_block_number < max_height {
            return Self::revert_with_message(
                "Continuity chain doesn't cover maximum query height",
            );
        }

        // Verify the continuity chain itself (gas charged inside)
        // For batch queries, we need to ensure the chain reaches at least max_height
        // and ends at an attestation/checkpoint
        // Note: verify_continuity_chain will check for empty roots internally
        Self::verify_continuity_chain(
            handle,
            &shared_continuity_proof,
            start_block_number,
            chain_key,
            max_height,
        )?;

        // Gas costs already account for all computational work - no separate weight tracking needed

        // Process each query
        for (i, ((height, encoded_transaction), merkle_proof)) in heights
            .into_iter()
            .zip(encoded_transactions.into_iter())
            .zip(merkle_proofs.into_iter())
            .enumerate()
        {
            debug!(
                "Processing batch query {}/{} at height {}",
                i + 1,
                num_queries,
                height
            );

            // Convert bounded bytes to Vec<u8>
            let tx_bytes: Vec<u8> = encoded_transaction.into();

            // Validate transaction data is not empty
            if tx_bytes.is_empty() {
                debug!("Empty transaction data for query at height {height}");
                return Self::revert_with_message("Transaction data cannot be empty");
            }

            // Gas costs already account for all computational work - no separate weight tracking needed

            // 1. Verify Merkle proof for transaction inclusion (gas charged inside)
            // Verify the cheaper operation first - if Merkle proof fails, we can fail fast
            if !Self::verify_merkle_proof(handle, &merkle_proof, &tx_bytes)? {
                debug!("Merkle proof validation failed for query at height {height}");
                // Don't emit events on failure (as per user requirement)
                return Self::revert_with_message("Merkle proof validation failed");
            }

            // 2. Verify query block exists in continuity proof and merkle root matches
            // Check that continuity proof contains the Merkle root
            // Note: Empty continuity proof check is redundant - find_query_block_index will return None
            // if roots.is_empty(), which will fail with "Query block not found in continuity chain"
            let query_block_idx = match shared_continuity_proof
                .find_query_block_index(start_block_number, height)
            {
                Some(idx) => idx,
                None => {
                    return Self::revert_with_message("Query block not found in continuity chain")
                }
            };

            // Verify that the continuity proof's root matches the Merkle proof's root
            // For batch queries: query_block_idx = height - min_height (min query at index 0)
            let query_root = &shared_continuity_proof.roots[query_block_idx];
            if *query_root != merkle_proof.root {
                debug!("Merkle root mismatch for query at height {height}");
                return Self::revert_with_message("Merkle root mismatch");
            }

            // Emit TransactionVerified event for each successful transaction
            if emit_events {
                let tx_index = Self::calculate_tx_index_impl(&merkle_proof)?;
                // chain_key and height are indexed (topics), transactionIndex is in data
                let event_data = ethabi::encode(&[Token::Uint(tx_index.into())]);

                log3(
                    handle.context().address,
                    SELECTOR_LOG_TRANSACTION_VERIFIED,
                    H256::from_low_u64_be(chain_key), // First indexed topic: chain_key
                    H256::from_low_u64_be(height),    // Second indexed topic: height
                    event_data,                       // Data: transactionIndex
                )
                .record(handle)?;
            }
        }

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use merkle::{MerkleProofEntry, TransactionMerkleProof};
    use sp_core::H256;

    // Helper to create a TransactionMerkleProof for testing
    fn create_merkle_proof(root: H256, siblings: Vec<MerkleProofEntry>) -> TransactionMerkleProof {
        TransactionMerkleProof::new(root, siblings)
    }

    #[test]
    fn test_calculate_tx_index_empty_siblings() {
        // Single transaction case - should return 0
        let root = H256::from([1u8; 32]);
        let proof = create_merkle_proof(root, vec![]);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            0
        );
    }

    #[test]
    fn test_calculate_tx_index_single_sibling_left() {
        // Sibling is left, so we were right -> bit 0 = 1
        // Expected index: 1 (binary: 1)
        let root = H256::from([1u8; 32]);
        let siblings = vec![MerkleProofEntry {
            hash: H256::from([2u8; 32]),
            is_left: true,
        }];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            1
        );
    }

    #[test]
    fn test_calculate_tx_index_single_sibling_right() {
        // Sibling is right, so we were left -> bit 0 = 0
        // Expected index: 0 (binary: 0)
        let root = H256::from([1u8; 32]);
        let siblings = vec![MerkleProofEntry {
            hash: H256::from([2u8; 32]),
            is_left: false,
        }];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            0
        );
    }

    #[test]
    fn test_calculate_tx_index_two_siblings_both_left() {
        // Both siblings left -> we were right at both levels
        // Expected index: 1 | 2 = 3 (binary: 11)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: true,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            3
        );
    }

    #[test]
    fn test_calculate_tx_index_two_siblings_both_right() {
        // Both siblings right -> we were left at both levels
        // Expected index: 0 (binary: 00)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: false,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: false,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            0
        );
    }

    #[test]
    fn test_calculate_tx_index_two_siblings_left_right() {
        // First sibling left (bit 0 = 1), second sibling right (bit 1 = 0)
        // Expected index: 1 (binary: 01)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: false,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            1
        );
    }

    #[test]
    fn test_calculate_tx_index_two_siblings_right_left() {
        // First sibling right (bit 0 = 0), second sibling left (bit 1 = 1)
        // Expected index: 2 (binary: 10)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: false,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: true,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            2
        );
    }

    #[test]
    fn test_calculate_tx_index_three_siblings_all_left() {
        // All siblings left -> we were right at all levels
        // Expected index: 1 | 2 | 4 = 7 (binary: 111)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([4u8; 32]),
                is_left: true,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            7
        );
    }

    #[test]
    fn test_calculate_tx_index_three_siblings_alternating() {
        // Alternating: left, right, left
        // Expected index: 1 | 4 = 5 (binary: 101)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: false,
            },
            MerkleProofEntry {
                hash: H256::from([4u8; 32]),
                is_left: true,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            5
        );
    }

    #[test]
    fn test_calculate_tx_index_four_siblings_pattern() {
        // Pattern: left, left, right, right
        // Expected index: 1 | 2 = 3 (binary: 0011)
        let root = H256::from([1u8; 32]);
        let siblings = vec![
            MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([3u8; 32]),
                is_left: true,
            },
            MerkleProofEntry {
                hash: H256::from([4u8; 32]),
                is_left: false,
            },
            MerkleProofEntry {
                hash: H256::from([5u8; 32]),
                is_left: false,
            },
        ];
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            3
        );
    }

    #[test]
    fn test_calculate_tx_index_large_index() {
        // Create a proof that results in a large index
        // Using 10 siblings, all left -> index = 2^10 - 1 = 1023
        let root = H256::from([1u8; 32]);
        let mut siblings = Vec::new();
        for i in 0..10 {
            siblings.push(MerkleProofEntry {
                hash: H256::from([i as u8; 32]),
                is_left: true,
            });
        }
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            1023
        );
    }

    #[test]
    fn test_calculate_tx_index_max_u64_bits() {
        // Test with 64 siblings, all left -> should result in u64::MAX
        // With 64 siblings (bit positions 0-63), all left means all bits set = u64::MAX
        let root = H256::from([1u8; 32]);
        let mut siblings = Vec::new();
        for i in 0..64 {
            siblings.push(MerkleProofEntry {
                hash: H256::from([i as u8; 32]),
                is_left: true,
            });
        }
        let proof = create_merkle_proof(root, siblings);
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            u64::MAX
        );
    }

    #[test]
    fn test_calculate_tx_index_overflow_protection() {
        // Test that merkle proofs with more than 64 siblings return an error
        // A u64 can only represent 64 bits (positions 0-63), so 65+ siblings would overflow
        let root = H256::from([1u8; 32]);
        let mut siblings = Vec::new();
        for i in 0..65 {
            siblings.push(MerkleProofEntry {
                hash: H256::from([i as u8; 32]),
                is_left: true,
            });
        }
        let proof = create_merkle_proof(root, siblings);

        // Should return an error for overflow protection
        assert!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).is_err(),
            "Should return error for merkle proof with more than 64 siblings"
        );
    }

    #[test]
    fn test_calculate_tx_index_specific_indices() {
        // Test specific known indices
        let root = H256::from([1u8; 32]);

        // Index 0: all right siblings
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: false,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            0
        );

        // Index 1: first left, rest right
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: true,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: false,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            1
        );

        // Index 2: first right, second left
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: true,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            2
        );

        // Index 4: third bit set
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([4u8; 32]),
                    is_left: true,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            4
        );
    }

    #[test]
    fn test_calculate_tx_index_random_patterns() {
        // Test various random patterns to ensure correctness
        let root = H256::from([1u8; 32]);

        // Pattern: L, R, L, R, L -> 1 + 4 + 16 = 21
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: true,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([4u8; 32]),
                    is_left: true,
                },
                MerkleProofEntry {
                    hash: H256::from([5u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([6u8; 32]),
                    is_left: true,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            21
        );

        // Pattern: R, L, R, L, R -> 2 + 8 = 10
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: true,
                },
                MerkleProofEntry {
                    hash: H256::from([4u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([5u8; 32]),
                    is_left: true,
                },
                MerkleProofEntry {
                    hash: H256::from([6u8; 32]),
                    is_left: false,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            10
        );
    }

    #[test]
    fn test_calculate_tx_index_edge_case_single_bit() {
        // Test that each bit position works independently
        let root = H256::from([1u8; 32]);

        // Test bit 0
        let proof = create_merkle_proof(
            root,
            vec![MerkleProofEntry {
                hash: H256::from([2u8; 32]),
                is_left: true,
            }],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            1
        );

        // Test bit 1
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: true,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            2
        );

        // Test bit 2
        let proof = create_merkle_proof(
            root,
            vec![
                MerkleProofEntry {
                    hash: H256::from([2u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([3u8; 32]),
                    is_left: false,
                },
                MerkleProofEntry {
                    hash: H256::from([4u8; 32]),
                    is_left: true,
                },
            ],
        );
        assert_eq!(
            BlockProverPrecompile::<crate::mock::Runtime>::calculate_tx_index_impl(&proof).unwrap(),
            4
        );
    }
}
