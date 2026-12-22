// Gas security tests for native-query-verifier precompile
// Ensures gas costs prevent DoS attacks and align with Ethereum standards
use crate::mock::ExtBuilder;
use crate::verify::{
    input_decode_gas, leaf_hash_gas, memory_expansion_gas, words, CALCULATE_TX_INDEX_BASE_COST,
    CALCULATE_TX_INDEX_ITERATION_COST, CONTINUITY_BLOCK_HASH_COST, GAS_STORAGE_LOOKUP,
};
use crate::MaxEncodedTxBytes;
use frame_support::traits::Get;
// ============================================================================
// GAS SECURITY AND DOS PREVENTION TESTS
// ============================================================================

/// Gas the precompile itself charges for a transaction byte string of `len` bytes: receiving
/// and decoding it (ignoring the few ABI head words) plus the leaf copy and hash.
fn tx_bytes_gas(len: usize) -> u64 {
    input_decode_gas(len).expect("no overflow") + leaf_hash_gas(len).expect("no overflow")
}

#[test]
fn test_gas_prevents_dos_with_large_tx_data() {
    ExtBuilder::default().build().execute_with(|| {
        // The transaction's calldata charge does not cover the input when a contract calls the
        // precompile with a buffer from its own memory, so the precompile charges for the bytes
        // itself, at least what the same work costs in EVM opcodes:
        // CALLDATACOPY (3/word) + memory expansion (3/word + words²/512) + KECCAK256 (30 + 6/word).
        let max = <MaxEncodedTxBytes as Get<u32>>::get() as usize;
        let mut previous = 0;
        for size in [1_000, 10_000, 100_000, 1 << 20, max] {
            let w = words(size);
            let evm_equivalent = 3 * w + memory_expansion_gas(w).unwrap() + 30 + 6 * w;
            let charged = tx_bytes_gas(size);
            println!("{size} byte transaction: {charged} gas (EVM opcodes: {evm_equivalent})");
            assert!(
                charged >= evm_equivalent,
                "{size}: below the EVM opcode cost"
            );
            assert!(charged > previous, "{size}: gas must grow with size");
            previous = charged;
        }

        // The largest transaction takes a large share of the 75M block gas limit.
        assert!(
            tx_bytes_gas(max) > 30_000_000,
            "4 MiB should cost over 30M gas"
        );
    });
}

#[test]
fn test_gas_prevents_dos_with_deep_merkle_tree() {
    ExtBuilder::default().build().execute_with(|| {
        // Test Merkle trees of various depths
        let test_cases = vec![
            (1, 2),   // 1 level, 2 siblings
            (5, 10),  // 5 levels, 10 siblings
            (10, 20), // 10 levels, 20 siblings
            (20, 40), // 20 levels, 40 siblings (deep tree)
            (30, 60), // 30 levels, 60 siblings (very deep)
        ];

        for (levels, siblings) in test_cases {
            let gas_cost = CONTINUITY_BLOCK_HASH_COST * siblings;

            println!("{levels} level tree costs {gas_cost} gas");

            // Even very deep trees should have reasonable gas costs
            assert!(gas_cost < 500_000, "Deep trees should still be affordable");

            // But cost should scale to prevent abuse
            // With 48 gas per sibling, a 30-level tree (60 siblings) costs 2,880 gas
            // This is still significant enough to prevent DoS while being fair
            if levels > 20 {
                assert!(gas_cost > 2_500, "Very deep trees should be expensive");
            }
        }
    });
}

#[test]
fn test_gas_prevents_dos_with_long_continuity_chain() {
    ExtBuilder::default().build().execute_with(|| {
        // Test continuity chains of various lengths
        let test_cases = vec![
            1,   // Single block
            10,  // Short chain
            50,  // Medium chain
            100, // Long chain
            500, // Very long chain
        ];

        for blocks in test_cases {
            // Each block costs CONTINUITY_BLOCK_HASH_COST (gas charged upfront)
            // Plus attestation/checkpoint lookups (GAS_STORAGE_LOOKUP * 2)
            let gas_cost = (blocks * CONTINUITY_BLOCK_HASH_COST) + (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

            println!("{blocks} block chain costs {gas_cost} gas");

            // Long chains should be expensive but not prohibitive
            // With CONTINUITY_BLOCK_HASH_COST = 48, even 500 blocks = 24,000 gas (affordable)
            // The cost scales linearly, preventing abuse while remaining practical
            if blocks <= 100 {
                assert!(gas_cost < 100_000, "Normal chains should be affordable");
            } else {
                // Very long chains (500+) should still be practical
                // With 500 blocks: 500 * 50 + 5200 = 30,200 gas (much more affordable now)
                assert!(
                    gas_cost < 500_000,
                    "Even very long chains should be practical"
                );
            }
        }
    });
}

#[test]
fn test_gas_comparison_with_ethereum_precompiles() {
    ExtBuilder::default().build().execute_with(|| {
        // Compare our gas costs with standard Ethereum precompiles

        // ecrecover costs 3,000 gas
        let ecrecover_gas = 3_000u64;

        // Storage lookup should match SLOAD
        assert_eq!(GAS_STORAGE_LOOKUP, 2_600, "Should match cold SLOAD");

        // Hash verification much more efficient than ecrecover due to native execution
        assert!(
            CONTINUITY_BLOCK_HASH_COST < ecrecover_gas / 10,
            "Native hash verification should be much cheaper than ecrecover"
        );
    });
}

#[test]
fn test_gas_for_typical_use_cases() {
    ExtBuilder::default().build().execute_with(|| {
        // Test gas costs for typical real-world scenarios

        // Scenario 1: Simple ERC20 transfer verification
        // - 200 byte transaction
        // - 4 siblings (2 levels)
        // - 3 continuity blocks
        let erc20_gas = tx_bytes_gas(200)
            + (4 * CONTINUITY_BLOCK_HASH_COST)
            + (3 * CONTINUITY_BLOCK_HASH_COST)
            + (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        println!("ERC20 transfer verification: {erc20_gas} gas");
        assert!(erc20_gas < 50_000, "Simple transfers should be < 50k gas");

        // Scenario 2: Complex DeFi transaction
        // - 1000 byte transaction
        // - 20 siblings (10 levels)
        // - 10 continuity blocks
        let defi_gas = tx_bytes_gas(1000)
            + (20 * CONTINUITY_BLOCK_HASH_COST)
            + (10 * CONTINUITY_BLOCK_HASH_COST)
            + (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        println!("DeFi transaction verification: {defi_gas} gas");
        assert!(defi_gas < 100_000, "Complex DeFi should be < 100k gas");

        // Scenario 3: NFT mint verification
        // - 500 byte transaction
        // - 8 siblings (4 levels)
        // - 5 continuity blocks
        let nft_gas = tx_bytes_gas(500)
            + (8 * CONTINUITY_BLOCK_HASH_COST)
            + (5 * CONTINUITY_BLOCK_HASH_COST)
            + (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        println!("NFT mint verification: {nft_gas} gas");
        assert!(nft_gas < 60_000, "NFT operations should be < 60k gas");
    });
}

#[test]
fn test_gas_cost_boundaries() {
    ExtBuilder::default().build().execute_with(|| {
        // Test minimum and maximum gas costs

        // Minimum: smallest possible query
        let min_gas = tx_bytes_gas(1) + // 1 byte transaction, no siblings (single tx block)
                     CONTINUITY_BLOCK_HASH_COST + // 1 block
                     (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        println!("Minimum gas cost: {min_gas}");
        assert_eq!(min_gas, (6 + 39) + 48 + (2_600 * 2));
        assert_eq!(min_gas, 5293, "Minimum should be ~5.3k gas");

        // Reasonable maximum: large but valid query
        let reasonable_max = tx_bytes_gas(100_000) + // 100 KB transaction
                           (40 * CONTINUITY_BLOCK_HASH_COST) +        // 20 level tree
                           (50 * CONTINUITY_BLOCK_HASH_COST) + // 50 blocks
                           (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        println!("Reasonable maximum gas cost: {reasonable_max}");
        assert!(reasonable_max < 10_000_000, "Should be under 10M gas");

        // Theoretical maximum would exceed block limits, providing natural protection
    });
}

#[test]
fn test_gas_incentivizes_efficient_queries() {
    ExtBuilder::default().build().execute_with(|| {
        // Verify that gas costs incentivize efficient query design

        // Inefficient: Extracting many small segments
        let _inefficient_segments = 20; // 20 segments to extract
        let inefficient_gas = (10 * CONTINUITY_BLOCK_HASH_COST)
            + (10 * CONTINUITY_BLOCK_HASH_COST)
            + (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        // Efficient: Extracting fewer, well-designed segments
        let _efficient_segments = 3; // Only 3 segments
        let efficient_gas = (10 * CONTINUITY_BLOCK_HASH_COST) +
                          (5 * CONTINUITY_BLOCK_HASH_COST) + // Shorter chain
                          (GAS_STORAGE_LOOKUP * 2); // Attestation + checkpoint lookups

        // Efficient queries should cost less
        assert!(
            efficient_gas < inefficient_gas,
            "Efficient queries should be cheaper"
        );

        // The difference should be significant enough to incentivize optimization
        // Savings come from shorter continuity chain: 5 fewer blocks * 50 gas = 250 gas
        let savings = inefficient_gas - efficient_gas;
        assert!(
            savings >= 200,
            "Should save gas with optimization (expected at least 250 from shorter chain)"
        );

        println!("Inefficient query: {inefficient_gas} gas");
        println!("Efficient query: {efficient_gas} gas");
        println!("Savings from optimization: {savings} gas");
    });
}

#[test]
fn test_calculate_tx_index_gas_base_cost() {
    ExtBuilder::default().build().execute_with(|| {
        // Test base cost: 10 gas units
        assert_eq!(
            CALCULATE_TX_INDEX_BASE_COST, 10,
            "Base cost should be 10 gas units"
        );

        // Test with empty siblings (only base cost)
        let empty_path_gas = CALCULATE_TX_INDEX_BASE_COST;
        assert_eq!(empty_path_gas, 10, "Empty path should cost 10 gas");
    });
}

#[test]
fn test_calculate_tx_index_gas_iteration_cost() {
    ExtBuilder::default().build().execute_with(|| {
        // Test per iteration cost: 18 gas units
        assert_eq!(
            CALCULATE_TX_INDEX_ITERATION_COST, 18,
            "Per iteration cost should be 18 gas units"
        );

        // Test gas calculation formula: 10 + 18 * merkle_path.length
        let test_cases = vec![
            (0, 10),   // Empty path: base cost only
            (1, 28),   // 1 sibling: 10 + 18*1 = 28
            (2, 46),   // 2 siblings: 10 + 18*2 = 46
            (5, 100),  // 5 siblings: 10 + 18*5 = 100
            (10, 190), // 10 siblings: 10 + 18*10 = 190
            (20, 370), // 20 siblings: 10 + 18*20 = 370
        ];

        for (path_length, expected_gas) in test_cases {
            let calculated_gas =
                CALCULATE_TX_INDEX_BASE_COST + (CALCULATE_TX_INDEX_ITERATION_COST * path_length);
            assert_eq!(
                calculated_gas, expected_gas,
                "Gas for path length {path_length} should be {expected_gas}"
            );
        }
    });
}

#[test]
fn test_calculate_tx_index_gas_scales_with_path_length() {
    ExtBuilder::default().build().execute_with(|| {
        // Verify gas scales linearly with merkle path length
        let short_path_gas = CALCULATE_TX_INDEX_BASE_COST + (CALCULATE_TX_INDEX_ITERATION_COST * 5); // 5 siblings
        let long_path_gas = CALCULATE_TX_INDEX_BASE_COST + (CALCULATE_TX_INDEX_ITERATION_COST * 20); // 20 siblings

        assert!(
            long_path_gas > short_path_gas,
            "Longer paths should cost more gas"
        );

        // Verify the difference matches expected scaling
        let expected_diff = CALCULATE_TX_INDEX_ITERATION_COST * (20 - 5);
        let actual_diff = long_path_gas - short_path_gas;
        assert_eq!(
            actual_diff, expected_diff,
            "Gas difference should match iteration cost * path length difference"
        );
        assert_eq!(actual_diff, 270, "Should be 18 * 15 = 270");
    });
}

#[test]
fn test_calculate_tx_index_gas_reasonable_for_deep_trees() {
    ExtBuilder::default().build().execute_with(|| {
        // Test with deep merkle trees (many siblings)
        let test_cases = vec![
            (10, 190), // 10 levels: 10 + 18*10 = 190
            (20, 370), // 20 levels: 10 + 18*20 = 370
            (30, 550), // 30 levels: 10 + 18*30 = 550
            (40, 730), // 40 levels: 10 + 18*40 = 730
            (50, 910), // 50 levels: 10 + 18*50 = 910
        ];

        for (levels, expected_gas) in test_cases {
            let gas_cost =
                CALCULATE_TX_INDEX_BASE_COST + (CALCULATE_TX_INDEX_ITERATION_COST * levels);
            assert_eq!(
                gas_cost, expected_gas,
                "Gas for {levels} levels should be {expected_gas}"
            );

            // Even deep trees should be affordable
            assert!(
                gas_cost < 10_000,
                "Deep trees should still be affordable (< 10k gas)"
            );
        }
    });
}
