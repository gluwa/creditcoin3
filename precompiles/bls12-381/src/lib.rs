//! The seven BLS12-381 precompiles of [EIP-2537], as activated on Ethereum in Prague.
//!
//! | Address | Precompile               | Gas                              |
//! |---------|--------------------------|----------------------------------|
//! | `0x0b`  | [`Bls12381G1Add`]        | 375                              |
//! | `0x0c`  | [`Bls12381G1Msm`]        | `k * 12000 * discount(k) / 1000` |
//! | `0x0d`  | [`Bls12381G2Add`]        | 600                              |
//! | `0x0e`  | [`Bls12381G2Msm`]        | `k * 22500 * discount(k) / 1000` |
//! | `0x0f`  | [`Bls12381PairingCheck`] | `32600 * k + 37700`              |
//! | `0x10`  | [`Bls12381MapFpToG1`]    | 5500                             |
//! | `0x11`  | [`Bls12381MapFp2ToG2`]   | 23800                            |
//!
//! Encodings follow the EIP: a base field element is 64 big-endian bytes whose top 16 bytes are
//! zero and whose value is below the field modulus, a G1 point is its `x` and `y` coordinates
//! (128 bytes), a G2 point is `x.c0`, `x.c1`, `y.c0`, `y.c1` (256 bytes), and the point at
//! infinity is all zeros. A scalar is 32 big-endian bytes and may exceed the group order.
//!
//! Every point must be on its curve. The MSM and pairing precompiles also require every point
//! to be in the prime-order subgroup; the two addition precompiles do not.
//!
//! The gas above is Ethereum's, which prices a native implementation. Every precompile takes a
//! `GAS_MULTIPLIER` (1 unless given) that its gas is multiplied by, for a chain where the
//! arithmetic runs slower than that, as it does inside a wasm runtime.
//!
//! Any invalid input is reported as an error, which makes the EVM burn all the gas given to the
//! call, as the EIP requires.
//!
//! [EIP-2537]: https://eips.ethereum.org/EIPS/eip-2537

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::vec::Vec;
use ark_bls12_381::{
    g1::Config as G1Config, g2::Config as G2Config, Bls12_381, Fq, Fq2, Fr, G1Affine, G1Projective,
    G2Affine, G2Projective,
};
use ark_ec::{
    hashing::{curve_maps::wb::WBMap, map_to_curve_hasher::MapToCurve},
    pairing::Pairing,
    AffineRepr, CurveGroup, VariableBaseMSM,
};
use ark_ff::{BigInteger384, PrimeField, Zero};
use fp_evm::{
    ExitError, ExitSucceed, Precompile, PrecompileFailure, PrecompileHandle, PrecompileOutput,
    PrecompileResult,
};

/// Length of an encoded base field element.
const FP_LEN: usize = 64;
/// Leading bytes of an encoded base field element that must be zero.
const FP_PADDING: usize = 16;
/// Length of an encoded scalar.
const SCALAR_LEN: usize = 32;
/// Length of an encoded G1 point.
const G1_LEN: usize = 2 * FP_LEN;
/// Length of an encoded G2 point.
const G2_LEN: usize = 4 * FP_LEN;
/// Length of one (G1 point, scalar) pair of the G1 MSM input.
const G1_MSM_PAIR_LEN: usize = G1_LEN + SCALAR_LEN;
/// Length of one (G2 point, scalar) pair of the G2 MSM input.
const G2_MSM_PAIR_LEN: usize = G2_LEN + SCALAR_LEN;
/// Length of one (G1 point, G2 point) pair of the pairing check input.
const PAIRING_PAIR_LEN: usize = G1_LEN + G2_LEN;

const G1_ADD_GAS: u64 = 375;
const G1_MUL_GAS: u64 = 12_000;
const G2_ADD_GAS: u64 = 600;
const G2_MUL_GAS: u64 = 22_500;
const PAIRING_BASE_GAS: u64 = 37_700;
const PAIRING_PER_PAIR_GAS: u64 = 32_600;
const MAP_FP_TO_G1_GAS: u64 = 5_500;
const MAP_FP2_TO_G2_GAS: u64 = 23_800;

/// Divisor applied to the discounts below.
const MSM_MULTIPLIER: u64 = 1_000;

/// Discount for a G1 MSM of `k` pairs, at index `k - 1`. The last entry applies to any larger `k`.
const G1_MSM_DISCOUNTS: [u16; 128] = [
    1000, 949, 848, 797, 764, 750, 738, 728, 719, 712, 705, 698, 692, 687, 682, 677, 673, 669, 665,
    661, 658, 654, 651, 648, 645, 642, 640, 637, 635, 632, 630, 627, 625, 623, 621, 619, 617, 615,
    613, 611, 609, 608, 606, 604, 603, 601, 599, 598, 596, 595, 593, 592, 591, 589, 588, 586, 585,
    584, 582, 581, 580, 579, 577, 576, 575, 574, 573, 572, 570, 569, 568, 567, 566, 565, 564, 563,
    562, 561, 560, 559, 558, 557, 556, 555, 554, 553, 552, 551, 550, 549, 548, 547, 547, 546, 545,
    544, 543, 542, 541, 540, 540, 539, 538, 537, 536, 536, 535, 534, 533, 532, 532, 531, 530, 529,
    528, 528, 527, 526, 525, 525, 524, 523, 522, 522, 521, 520, 520, 519,
];

/// Discount for a G2 MSM of `k` pairs, at index `k - 1`. The last entry applies to any larger `k`.
const G2_MSM_DISCOUNTS: [u16; 128] = [
    1000, 1000, 923, 884, 855, 832, 812, 796, 782, 770, 759, 749, 740, 732, 724, 717, 711, 704,
    699, 693, 688, 683, 679, 674, 670, 666, 663, 659, 655, 652, 649, 646, 643, 640, 637, 634, 632,
    629, 627, 624, 622, 620, 618, 615, 613, 611, 609, 607, 606, 604, 602, 600, 598, 597, 595, 593,
    592, 590, 589, 587, 586, 584, 583, 582, 580, 579, 578, 576, 575, 574, 573, 571, 570, 569, 568,
    567, 566, 565, 563, 562, 561, 560, 559, 558, 557, 556, 555, 554, 553, 552, 552, 551, 550, 549,
    548, 547, 546, 545, 545, 544, 543, 542, 541, 541, 540, 539, 538, 537, 537, 536, 535, 535, 534,
    533, 532, 532, 531, 530, 530, 529, 528, 528, 527, 526, 526, 525, 524, 524,
];

fn error(reason: &'static str) -> PrecompileFailure {
    PrecompileFailure::Error {
        exit_status: ExitError::Other(reason.into()),
    }
}

fn returned(output: Vec<u8>) -> PrecompileOutput {
    PrecompileOutput {
        exit_status: ExitSucceed::Returned,
        output,
    }
}

/// Gas for an MSM over an input of `input_len` bytes, as the EIP defines it: the number of pairs
/// is rounded down, and an input shorter than one pair costs nothing (and is rejected later).
fn msm_gas(input_len: usize, pair_len: usize, mul_gas: u64, discounts: &[u16; 128]) -> u64 {
    let pairs = input_len / pair_len;
    let Some(index) = pairs.checked_sub(1) else {
        return 0;
    };
    let discount = discounts[index.min(discounts.len() - 1)];

    let undiscounted = (pairs as u64).saturating_mul(mul_gas);
    undiscounted.saturating_mul(u64::from(discount)) / MSM_MULTIPLIER
}

/// Decodes a base field element from exactly [`FP_LEN`] bytes.
fn decode_fq(bytes: &[u8]) -> Result<Fq, PrecompileFailure> {
    debug_assert_eq!(bytes.len(), FP_LEN);
    let (padding, value) = bytes.split_at(FP_PADDING);
    if padding.iter().any(|byte| *byte != 0) {
        return Err(error("invalid field element top bytes"));
    }

    // Limbs are little-endian, the encoding is big-endian.
    let mut limbs = [0u64; 6];
    for (limb, chunk) in limbs.iter_mut().rev().zip(value.chunks_exact(8)) {
        let mut word = [0u8; 8];
        word.copy_from_slice(chunk);
        *limb = u64::from_be_bytes(word);
    }

    // `from_bigint` rejects values that are not below the modulus.
    Fq::from_bigint(BigInteger384::new(limbs)).ok_or_else(|| error("invalid field element"))
}

/// Decodes an element of the quadratic extension field from exactly `2 * FP_LEN` bytes.
fn decode_fq2(bytes: &[u8]) -> Result<Fq2, PrecompileFailure> {
    let (c0, c1) = bytes.split_at(FP_LEN);
    Ok(Fq2::new(decode_fq(c0)?, decode_fq(c1)?))
}

/// Decodes a scalar from exactly [`SCALAR_LEN`] bytes. Any value is accepted.
fn decode_scalar(bytes: &[u8]) -> Fr {
    Fr::from_be_bytes_mod_order(bytes)
}

/// Decodes a G1 point from exactly [`G1_LEN`] bytes, checking that it is on the curve.
fn decode_g1(bytes: &[u8]) -> Result<G1Affine, PrecompileFailure> {
    let (x, y) = bytes.split_at(FP_LEN);
    let x = decode_fq(x)?;
    let y = decode_fq(y)?;

    if x.is_zero() && y.is_zero() {
        return Ok(G1Affine::identity());
    }

    let point = G1Affine::new_unchecked(x, y);
    if !point.is_on_curve() {
        return Err(error("invalid point: not on curve"));
    }
    Ok(point)
}

/// Decodes a G2 point from exactly [`G2_LEN`] bytes, checking that it is on the curve.
fn decode_g2(bytes: &[u8]) -> Result<G2Affine, PrecompileFailure> {
    let (x, y) = bytes.split_at(2 * FP_LEN);
    let x = decode_fq2(x)?;
    let y = decode_fq2(y)?;

    if x.is_zero() && y.is_zero() {
        return Ok(G2Affine::identity());
    }

    let point = G2Affine::new_unchecked(x, y);
    if !point.is_on_curve() {
        return Err(error("invalid point: not on curve"));
    }
    Ok(point)
}

/// [`decode_g1`], also checking that the point is in the prime-order subgroup.
fn decode_g1_in_subgroup(bytes: &[u8]) -> Result<G1Affine, PrecompileFailure> {
    let point = decode_g1(bytes)?;
    if !point.is_in_correct_subgroup_assuming_on_curve() {
        return Err(error("g1 point is not in the correct subgroup"));
    }
    Ok(point)
}

/// [`decode_g2`], also checking that the point is in the prime-order subgroup.
fn decode_g2_in_subgroup(bytes: &[u8]) -> Result<G2Affine, PrecompileFailure> {
    let point = decode_g2(bytes)?;
    if !point.is_in_correct_subgroup_assuming_on_curve() {
        return Err(error("g2 point is not in the correct subgroup"));
    }
    Ok(point)
}

/// Encodes a base field element into exactly [`FP_LEN`] bytes of `out`, which must be zeroed.
fn encode_fq(value: &Fq, out: &mut [u8]) {
    debug_assert_eq!(out.len(), FP_LEN);
    let limbs = value.into_bigint().0;
    let words = out[FP_PADDING..].chunks_exact_mut(8);
    for (limb, chunk) in limbs.iter().rev().zip(words) {
        chunk.copy_from_slice(&limb.to_be_bytes());
    }
}

fn encode_g1(point: &G1Affine) -> Vec<u8> {
    let mut out = alloc::vec![0u8; G1_LEN];
    if !point.is_zero() {
        let (x, y) = out.split_at_mut(FP_LEN);
        encode_fq(&point.x, x);
        encode_fq(&point.y, y);
    }
    out
}

fn encode_g2(point: &G2Affine) -> Vec<u8> {
    let mut out = alloc::vec![0u8; G2_LEN];
    if !point.is_zero() {
        let mut fields = out.chunks_exact_mut(FP_LEN);
        for value in [&point.x.c0, &point.x.c1, &point.y.c0, &point.y.c1] {
            if let Some(field) = fields.next() {
                encode_fq(value, field);
            }
        }
    }
    out
}

/// `BLS12_G1ADD` at `0x0b`: adds two G1 points.
pub struct Bls12381G1Add<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381G1Add<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(G1_ADD_GAS.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.len() != 2 * G1_LEN {
            return Err(error("invalid input length"));
        }
        let (a, b) = input.split_at(G1_LEN);

        let sum = G1Projective::from(decode_g1(a)?) + G1Projective::from(decode_g1(b)?);

        Ok(returned(encode_g1(&sum.into_affine())))
    }
}

/// `BLS12_G1MSM` at `0x0c`: multi-scalar multiplication in G1.
pub struct Bls12381G1Msm<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381G1Msm<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        let gas = msm_gas(
            handle.input().len(),
            G1_MSM_PAIR_LEN,
            G1_MUL_GAS,
            &G1_MSM_DISCOUNTS,
        );
        handle.record_cost(gas.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.is_empty() || input.len() % G1_MSM_PAIR_LEN != 0 {
            return Err(error("invalid input length"));
        }

        let pairs = input.len() / G1_MSM_PAIR_LEN;
        let mut points = Vec::with_capacity(pairs);
        let mut scalars = Vec::with_capacity(pairs);
        for pair in input.chunks_exact(G1_MSM_PAIR_LEN) {
            let (point, scalar) = pair.split_at(G1_LEN);
            points.push(decode_g1_in_subgroup(point)?);
            scalars.push(decode_scalar(scalar));
        }

        let result = G1Projective::msm(&points, &scalars).map_err(|_| error("msm failed"))?;

        Ok(returned(encode_g1(&result.into_affine())))
    }
}

/// `BLS12_G2ADD` at `0x0d`: adds two G2 points.
pub struct Bls12381G2Add<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381G2Add<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(G2_ADD_GAS.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.len() != 2 * G2_LEN {
            return Err(error("invalid input length"));
        }
        let (a, b) = input.split_at(G2_LEN);

        let sum = G2Projective::from(decode_g2(a)?) + G2Projective::from(decode_g2(b)?);

        Ok(returned(encode_g2(&sum.into_affine())))
    }
}

/// `BLS12_G2MSM` at `0x0e`: multi-scalar multiplication in G2.
pub struct Bls12381G2Msm<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381G2Msm<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        let gas = msm_gas(
            handle.input().len(),
            G2_MSM_PAIR_LEN,
            G2_MUL_GAS,
            &G2_MSM_DISCOUNTS,
        );
        handle.record_cost(gas.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.is_empty() || input.len() % G2_MSM_PAIR_LEN != 0 {
            return Err(error("invalid input length"));
        }

        let pairs = input.len() / G2_MSM_PAIR_LEN;
        let mut points = Vec::with_capacity(pairs);
        let mut scalars = Vec::with_capacity(pairs);
        for pair in input.chunks_exact(G2_MSM_PAIR_LEN) {
            let (point, scalar) = pair.split_at(G2_LEN);
            points.push(decode_g2_in_subgroup(point)?);
            scalars.push(decode_scalar(scalar));
        }

        let result = G2Projective::msm(&points, &scalars).map_err(|_| error("msm failed"))?;

        Ok(returned(encode_g2(&result.into_affine())))
    }
}

/// `BLS12_PAIRING_CHECK` at `0x0f`: checks that the product of the pairings of the given
/// (G1, G2) pairs is the identity. Returns a 32-byte word holding 1 if so and 0 otherwise.
pub struct Bls12381PairingCheck<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381PairingCheck<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        let pairs = handle.input().len() / PAIRING_PAIR_LEN;
        let gas = PAIRING_PER_PAIR_GAS
            .saturating_mul(pairs as u64)
            .saturating_add(PAIRING_BASE_GAS);
        handle.record_cost(gas.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.is_empty() || input.len() % PAIRING_PAIR_LEN != 0 {
            return Err(error("invalid input length"));
        }

        let mut g1_points = Vec::with_capacity(pairs);
        let mut g2_points = Vec::with_capacity(pairs);
        for pair in input.chunks_exact(PAIRING_PAIR_LEN) {
            let (g1, g2) = pair.split_at(G1_LEN);
            g1_points.push(decode_g1_in_subgroup(g1)?);
            g2_points.push(decode_g2_in_subgroup(g2)?);
        }

        let mut output = alloc::vec![0u8; 32];
        if Bls12_381::multi_pairing(g1_points, g2_points).is_zero() {
            output[31] = 1;
        }

        Ok(returned(output))
    }
}

/// `BLS12_MAP_FP_TO_G1` at `0x10`: maps a base field element to a G1 point.
pub struct Bls12381MapFpToG1<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381MapFpToG1<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(MAP_FP_TO_G1_GAS.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.len() != FP_LEN {
            return Err(error("invalid input length"));
        }
        let element = decode_fq(input)?;

        let point = WBMap::<G1Config>::new()
            .and_then(|map| map.map_to_curve(element))
            .map_err(|_| error("map to curve failed"))?
            .clear_cofactor();

        Ok(returned(encode_g1(&point)))
    }
}

/// `BLS12_MAP_FP2_TO_G2` at `0x11`: maps an element of the quadratic extension field to a G2
/// point.
pub struct Bls12381MapFp2ToG2<const GAS_MULTIPLIER: u64 = 1>;

impl<const GAS_MULTIPLIER: u64> Precompile for Bls12381MapFp2ToG2<GAS_MULTIPLIER> {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        handle.record_cost(MAP_FP2_TO_G2_GAS.saturating_mul(GAS_MULTIPLIER))?;

        let input = handle.input();
        if input.len() != 2 * FP_LEN {
            return Err(error("invalid input length"));
        }
        let element = decode_fq2(input)?;

        let point = WBMap::<G2Config>::new()
            .and_then(|map| map.map_to_curve(element))
            .map_err(|_| error("map to curve failed"))?
            .clear_cofactor();

        Ok(returned(encode_g2(&point)))
    }
}

#[cfg(test)]
mod tests;
