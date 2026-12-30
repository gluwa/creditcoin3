//! EVM [`pallet_evm::PrecompileSet`] wiring with delegate-call and caller checks (Frontier /
//! Moonbeam [`precompile_utils::precompile_set`] pattern).

use crate::{modexp::Modexp, Runtime};
use pallet_evm_precompile_attestor_stash::AttestorStashPrecompile;
use pallet_evm_precompile_block_prover::BlockProverPrecompile;
use pallet_evm_precompile_bls12_381::{
    Bls12381G1Add, Bls12381G1Msm, Bls12381G2Add, Bls12381G2Msm, Bls12381MapFp2ToG2,
    Bls12381MapFpToG1, Bls12381PairingCheck,
};
use pallet_evm_precompile_bn128::{Bn128Add, Bn128Mul, Bn128Pairing};
use pallet_evm_precompile_chain_info::ChainInfoPrecompile;
use pallet_evm_precompile_ed25519_verifier::Ed25519VerifierPrecompile;
use pallet_evm_precompile_sha3fips::Sha3FIPS256;
use pallet_evm_precompile_simple::{ECRecover, ECRecoverPublicKey, Identity, Ripemd160, Sha256};
use pallet_evm_precompile_sr25519_verifier::Sr25519VerifierPrecompile;
use pallet_evm_precompile_substrate_transfer::SubstrateTransferPrecompile;

use precompile_utils::precompile_set::*;

/// Whether this is a devnet or fast-runtime build, where a block has a third of the weight for
/// the same gas, so a unit of gas pays for a third of the ref_time.
const SMALL_BLOCK_WEIGHT: bool = cfg!(any(feature = "devnet", feature = "fast-runtime"));

/// What the gas of the BLS12-381 MSM, pairing and map precompiles is multiplied by.
///
/// Ethereum's prices for them assume a native implementation. Inside the wasm runtime they take
/// up to eleven times the ref_time those prices pay for at production's `WeightPerGas`, measured
/// by the `evm_block_bls_*` benchmarks in `evm_block_benchmarking`, whose per-gas test checks
/// that this multiplier covers every one of them, in every profile. Devnet and fast-runtime
/// charge a third of the weight per gas, where the same calls take up to 32 times what Ethereum's
/// prices pay for.
pub const BLS_GAS_MULTIPLIER: u64 = if SMALL_BLOCK_WEIGHT { 35 } else { 12 };

/// What the gas of the two BLS12-381 addition precompiles is multiplied by.
///
/// In production a call to them is charged at least about 2,366 gas for its proof size, which
/// covers the G1 addition's ref_time but not the G2 addition's. This multiplier lifts the G2
/// addition's gas above that floor; a smaller one would change nothing. At a third of the weight
/// per gas they need the same multiplier as the other precompiles.
pub const BLS_ADD_GAS_MULTIPLIER: u64 = if SMALL_BLOCK_WEIGHT {
    BLS_GAS_MULTIPLIER
} else {
    5
};

/// Standard Ethereum precompile addresses: matched with Ethereum (delegatecall allowed).
type EthereumPrecompilesChecks = (AcceptDelegateCall, CallableByContract, CallableByPrecompile);

/// Non-frontier/non-mainnet precompiles: delegatecall *not* allowed (see `common_checks` in precompile-utils).
type NonEthereumPrecompileChecks = (CallableByContract, CallableByPrecompile);

// NOTE on EIP-7702 and the two tuples above.
//
// `get_address_type` (precompile-utils `precompile_set.rs`) classifies a caller purely by whether
// it has code. An EOA that has delegated under EIP-7702 carries 23 bytes of `0xef0100 || address`,
// so it is classified `AddressType::Contract`, not `AddressType::EOA`, and is routed through the
// `callable_by_smart_contract` gate instead of the unchecked EOA path.
//
// That is currently harmless: both tuples use bare `CallableByContract`, which defaults to
// `ForAllSelectors` and therefore permits every selector. Verified against a delegated EOA on a
// network running the EIP-7702-enabled configuration -- it reaches selector dispatch exactly as a
// plain EOA does.
//
// It stops being harmless the moment a selector filter is added to restrict contract callers, e.g.
// `CallableByContract<OnlySomeSelectors>`. At that point delegated EOAs get caught by the filter
// even though their owner is an ordinary user, and the failure will look inexplicable from the
// caller's side. If you narrow either tuple, decide deliberately whether delegated EOAs belong on
// the permitted side of that filter.

/// Upper bound on the Creditcoin-precompile numeric address band (covers 4049–5050 today with room above).
///
/// Addresses from `AddressU64<1>` through this exclusive band are routed through the tuple below;
/// callers outside `[1, MAX_PRECOMPILE_NUM]` skip the fragment (same pattern as Moonbeam's 1–4095 range).
pub const MAX_PRECOMPILE_NUM: u64 = 8191;

#[precompile_utils::precompile_name_from_address]
type GluwaPrecompilesInner<R> = (
    PrecompileAt<AddressU64<1>, ECRecover, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<2>, Sha256, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<3>, Ripemd160, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<4>, Identity, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<5>, Modexp, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<6>, Bn128Add, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<7>, Bn128Mul, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<8>, Bn128Pairing, EthereumPrecompilesChecks>,
    // EIP-2537, at the addresses Ethereum assigned in Prague. 0x09 (BLAKE2F) and 0x0a (KZG point
    // evaluation) are not installed.
    // They are charged `BLS_GAS_MULTIPLIER` (the two additions: `BLS_ADD_GAS_MULTIPLIER`) times
    // Ethereum's gas.
    PrecompileAt<AddressU64<11>, Bls12381G1Add<BLS_ADD_GAS_MULTIPLIER>, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<12>, Bls12381G1Msm<BLS_GAS_MULTIPLIER>, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<13>, Bls12381G2Add<BLS_ADD_GAS_MULTIPLIER>, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<14>, Bls12381G2Msm<BLS_GAS_MULTIPLIER>, EthereumPrecompilesChecks>,
    PrecompileAt<
        AddressU64<15>,
        Bls12381PairingCheck<BLS_GAS_MULTIPLIER>,
        EthereumPrecompilesChecks,
    >,
    PrecompileAt<AddressU64<16>, Bls12381MapFpToG1<BLS_GAS_MULTIPLIER>, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<17>, Bls12381MapFp2ToG2<BLS_GAS_MULTIPLIER>, EthereumPrecompilesChecks>,
    PrecompileAt<AddressU64<1024>, Sha3FIPS256<R, ()>, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<1025>, ECRecoverPublicKey, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<4049>, SubstrateTransferPrecompile<R, ()>, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<4050>, BlockProverPrecompile<R>, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<4051>, ChainInfoPrecompile<R>, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<4052>, AttestorStashPrecompile<R>, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<5049>, Sr25519VerifierPrecompile<R>, NonEthereumPrecompileChecks>,
    PrecompileAt<AddressU64<5050>, Ed25519VerifierPrecompile<R>, NonEthereumPrecompileChecks>,
);

/// Installed [`PrecompileSet`](pallet_evm::PrecompileSet) type for Creditcoin runtime.
pub type GluwaPrecompiles<R> = PrecompileSetBuilder<
    R,
    (
        PrecompilesInRangeInclusive<
            (AddressU64<1>, AddressU64<{ MAX_PRECOMPILE_NUM }>),
            GluwaPrecompilesInner<R>,
        >,
    ),
>;

pub fn used_addresses() -> sp_std::vec::Vec<sp_core::H160> {
    GluwaPrecompiles::<Runtime>::used_addresses_h160().collect()
}

#[cfg(test)]
mod tests {
    use super::used_addresses;
    use sp_core::H160;

    /// Contracts written for Ethereum hard-code these addresses, so they must not move.
    #[test]
    fn bls12_381_precompiles_are_at_the_eip_2537_addresses() {
        let used = used_addresses();

        for address in 0x0b..=0x11u64 {
            assert!(
                used.contains(&H160::from_low_u64_be(address)),
                "no precompile at {address:#04x}"
            );
        }
    }
}
