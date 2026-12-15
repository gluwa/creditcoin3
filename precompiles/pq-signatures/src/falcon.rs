//! Falcon-512 verification arithmetic for the EIP-8052 precompiles.
//!
//! Encodings follow the original Falcon specification (round 3), as the NIST reference code and
//! PQClean implement it: big-endian bit packing of public keys and of the compressed signature,
//! and a big-endian reading of the SHAKE256 output in hash-to-point. FIPS 206 (FN-DSA) is still a
//! draft and may change these, so nothing here claims FN-DSA compliance.
//!
//! Verification needs no secret and runs on public data only, so none of this is constant-time.

use sha3::{
    digest::{ExtendableOutput, Update, XofReader},
    Shake256,
};

/// Polynomial degree of Falcon-512.
pub const N: usize = 512;
/// Falcon modulus.
pub const Q: u32 = 12289;
/// Length of the salt (nonce) `r` at the start of a signature.
pub const SALT_LEN: usize = 40;
/// Length of the compressed `s2` in the EIP-8052 signature layout, zero-padded.
pub const COMPRESSED_LEN: usize = 626;
/// EIP-8052 signature layout: `r (40) || s2_compressed (626)`.
pub const SIGNATURE_LEN: usize = SALT_LEN + COMPRESSED_LEN;
/// Public key: 512 coefficients of 14 bits, without the header byte of the Falcon encoding.
pub const PUBLIC_KEY_LEN: usize = N * 14 / 8;
/// Challenge polynomial: 512 coefficients of 14 bits.
pub const CHALLENGE_LEN: usize = N * 14 / 8;
/// Acceptance bound on the squared norm of `(s1, s2)` for Falcon-512.
pub const L2_BOUND: u64 = 34_034_726;

/// Largest absolute value a coefficient of `s2` may take in the compressed encoding.
const MAX_COMPRESSED_ABS: u32 = 2047;
/// Primitive 1024-th root of unity modulo `Q` (`11^12`): `PSI^512 = -1`.
const PSI: u32 = 10302;

/// A polynomial with coefficients in `[0, Q)`.
pub type Poly = [u32; N];

/// Decodes 512 coefficients packed big-endian on 14 bits each. Fails on a value `>= Q`.
pub fn decode_modq(bytes: &[u8]) -> Option<Poly> {
    if bytes.len() != PUBLIC_KEY_LEN {
        return None;
    }
    let mut out = [0u32; N];
    let mut acc: u32 = 0;
    let mut acc_len = 0;
    let mut i = 0;
    for &byte in bytes {
        acc = (acc << 8) | u32::from(byte);
        acc_len += 8;
        if acc_len >= 14 {
            acc_len -= 14;
            let w = (acc >> acc_len) & 0x3FFF;
            if w >= Q {
                return None;
            }
            out[i] = w;
            i += 1;
        }
    }
    // 896 bytes hold exactly 512 * 14 bits, so every coefficient was filled.
    Some(out)
}

/// Packs 512 coefficients big-endian on 14 bits each: the inverse of [`decode_modq`].
pub fn encode_modq(poly: &Poly) -> [u8; CHALLENGE_LEN] {
    let mut out = [0u8; CHALLENGE_LEN];
    let mut acc: u32 = 0;
    let mut acc_len = 0;
    let mut j = 0;
    for &x in poly {
        acc = (acc << 14) | x;
        acc_len += 14;
        while acc_len >= 8 {
            acc_len -= 8;
            out[j] = (acc >> acc_len) as u8;
            j += 1;
        }
    }
    out
}

/// Decodes the compressed `s2` (Falcon `comp_decode`). Every byte after the encoded values must
/// be zero, so each `s2` has exactly one valid encoding.
pub fn decompress(bytes: &[u8]) -> Option<[i32; N]> {
    let mut out = [0i32; N];
    let mut acc: u32 = 0;
    let mut acc_len = 0;
    let mut v = 0;
    for coefficient in out.iter_mut() {
        // Sign bit and the seven low bits of the absolute value.
        let byte = *bytes.get(v)?;
        v += 1;
        acc = (acc << 8) | u32::from(byte);
        let b = acc >> acc_len;
        let negative = b & 0x80 != 0;
        let mut m = b & 0x7F;
        // High bits in unary: a run of zeros closed by a one.
        loop {
            if acc_len == 0 {
                let byte = *bytes.get(v)?;
                v += 1;
                acc = (acc << 8) | u32::from(byte);
                acc_len = 8;
            }
            acc_len -= 1;
            if (acc >> acc_len) & 1 != 0 {
                break;
            }
            m += 128;
            if m > MAX_COMPRESSED_ABS {
                return None;
            }
        }
        // "-0" is not a valid encoding.
        if negative && m == 0 {
            return None;
        }
        *coefficient = if negative { -(m as i32) } else { m as i32 };
    }
    if acc & ((1 << acc_len) - 1) != 0 {
        return None;
    }
    if bytes[v..].iter().any(|&b| b != 0) {
        return None;
    }
    Some(out)
}

/// Falcon `HashToPoint` with SHAKE256 over `salt || message`.
pub fn hash_to_point(salt: &[u8], message: &[u8]) -> Poly {
    let mut shake = Shake256::default();
    shake.update(salt);
    shake.update(message);
    let mut reader = shake.finalize_xof();
    let mut out = [0u32; N];
    let mut i = 0;
    while i < N {
        let mut buf = [0u8; 2];
        reader.read(&mut buf);
        let w = (u32::from(buf[0]) << 8) | u32::from(buf[1]);
        // Rejection sampling: 61445 = 5 * Q keeps the result uniform modulo Q.
        if w < 5 * Q {
            out[i] = w % Q;
            i += 1;
        }
    }
    out
}

/// Falcon core verification: with `s1 = c - s2 * h mod (Q, X^512 + 1)`, accepts when
/// `||(s1, s2)||^2 <= L2_BOUND`, the bound of the Falcon specification.
pub fn verify_core(s2: &[i32; N], public_key: &Poly, challenge: &Poly) -> bool {
    let mut s2_mod_q = [0u32; N];
    for (out, &x) in s2_mod_q.iter_mut().zip(s2.iter()) {
        *out = x.rem_euclid(Q as i32) as u32;
    }
    let product = negacyclic_mul(&s2_mod_q, public_key);

    let mut norm: u64 = 0;
    for i in 0..N {
        let s1 = (challenge[i] + Q - product[i]) % Q;
        let centered = if s1 > Q / 2 {
            s1 as i64 - Q as i64
        } else {
            s1 as i64
        };
        norm += (centered * centered) as u64;
        norm += (s2[i] as i64 * s2[i] as i64) as u64;
    }
    norm <= L2_BOUND
}

const fn mul_mod(a: u32, b: u32) -> u32 {
    // Both operands are below Q < 2^14, so the product fits in u32; `%` by the constant Q
    // compiles to a multiply and shift.
    a * b % Q
}

const fn pow_mod(mut base: u32, mut exp: u32) -> u32 {
    let mut result = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            result = mul_mod(result, base);
        }
        base = mul_mod(base, base);
        exp >>= 1;
    }
    result
}

/// `ZETAS[k] = PSI^bitrev9(k)`: the twiddle factors of the negacyclic NTT, in the order the
/// butterflies use them, computed at compile time.
const ZETAS: [u32; N] = {
    let mut table = [0u32; N];
    let mut k = 0;
    while k < N {
        table[k] = pow_mod(PSI, (k as u32).reverse_bits() >> (32 - 9));
        k += 1;
    }
    table
};

/// `N^-1 mod Q`, folded into the pointwise product so the inverse transform needs no final pass.
const N_INV: u32 = pow_mod(N as u32, Q - 2);

/// Forward negacyclic NTT (Cooley-Tukey, natural order in, bit-reversed order out). Evaluating at
/// the odd powers of `PSI` makes the product modulo `X^512 + 1` pointwise, with no twisting.
fn ntt(a: &mut Poly) {
    let mut k = 1;
    let mut len = N / 2;
    while len > 0 {
        let mut start = 0;
        while start < N {
            let zeta = ZETAS[k];
            k += 1;
            for j in start..start + len {
                let t = mul_mod(zeta, a[j + len]);
                a[j + len] = (a[j] + Q - t) % Q;
                a[j] = (a[j] + t) % Q;
            }
            start += 2 * len;
        }
        len >>= 1;
    }
}

/// Inverse of [`ntt`] (Gentleman-Sande, bit-reversed order in, natural order out), without the
/// `N^-1` scaling, which the caller has already applied.
fn inverse_ntt(a: &mut Poly) {
    let mut k = N;
    let mut len = 1;
    while len < N {
        let mut start = 0;
        while start < N {
            k -= 1;
            // Multiplying by -ZETAS[k] undoes the forward butterfly that used ZETAS[k].
            let zeta = Q - ZETAS[k];
            for j in start..start + len {
                let t = a[j];
                a[j] = (t + a[j + len]) % Q;
                a[j + len] = mul_mod(zeta, (t + Q - a[j + len]) % Q);
            }
            start += 2 * len;
        }
        len <<= 1;
    }
}

/// Product of `a` and `b` in `Z_Q[X] / (X^512 + 1)`.
fn negacyclic_mul(a: &Poly, b: &Poly) -> Poly {
    let mut fa = *a;
    let mut fb = *b;
    ntt(&mut fa);
    ntt(&mut fb);
    for (x, &y) in fa.iter_mut().zip(fb.iter()) {
        *x = mul_mod(mul_mod(*x, y), N_INV);
    }
    inverse_ntt(&mut fa);
    fa
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schoolbook(a: &Poly, b: &Poly) -> Poly {
        let mut out = [0u64; N];
        let q = u64::from(Q);
        for (i, &ai) in a.iter().enumerate() {
            for (j, &bj) in b.iter().enumerate() {
                let p = u64::from(ai) * u64::from(bj) % q;
                let k = i + j;
                if k < N {
                    out[k] = (out[k] + p) % q;
                } else {
                    out[k - N] = (out[k - N] + q - p) % q;
                }
            }
        }
        out.map(|x| x as u32)
    }

    fn pseudo_random_poly(seed: u32) -> Poly {
        let mut state = seed;
        core::array::from_fn(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 8) % Q
        })
    }

    #[test]
    fn psi_is_a_primitive_1024th_root_of_unity() {
        assert_eq!(pow_mod(PSI, 512), Q - 1);
    }

    #[test]
    fn ntt_product_matches_schoolbook() {
        for seed in 0..4 {
            let a = pseudo_random_poly(seed);
            let b = pseudo_random_poly(seed + 100);
            assert_eq!(negacyclic_mul(&a, &b), schoolbook(&a, &b));
        }
    }

    #[test]
    fn modq_round_trips() {
        let p = pseudo_random_poly(7);
        assert_eq!(decode_modq(&encode_modq(&p)), Some(p));
    }

    #[test]
    fn modq_rejects_out_of_range_coefficient() {
        // The first 14 bits all set: 16383 >= Q.
        let mut bytes = [0u8; PUBLIC_KEY_LEN];
        bytes[0] = 0xFF;
        bytes[1] = 0xFC;
        assert_eq!(decode_modq(&bytes), None);
    }

    #[test]
    fn decompress_rejects_negative_zero_and_trailing_data() {
        // 0x80: sign bit set, low bits zero, then the unary terminator in the next byte.
        let mut bytes = [0u8; COMPRESSED_LEN];
        bytes[0] = 0x80;
        bytes[1] = 0x80;
        assert_eq!(decompress(&bytes), None);
        // All zero: the unary run never terminates within the buffer.
        assert_eq!(decompress(&[0u8; COMPRESSED_LEN]), None);
    }
}
