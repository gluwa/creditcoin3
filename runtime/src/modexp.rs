//! Modular exponentiation precompile with a minimum charge.
//!
//! The exponentiation routine works on a fixed four-bit window: it builds a table of powers of
//! the base and then makes a full pass over every digit of the exponent. That work depends on the
//! size of the modulus and on the length of the exponent, so the charge applied here is never
//! lower than a price derived from those two sizes.
//!
//! The price counts the exponent in 64-bit limbs and the modulus in 64-bit words. On wasm32 the
//! big-integer digits are 32 bits, but the number of window steps per 64 bits of exponent is the
//! same, and the constants below were fitted to timings of the wasm runtime, not native code.

use fp_evm::{ExitError, Precompile, PrecompileFailure, PrecompileHandle, PrecompileResult};
use pallet_evm_precompile_modexp::Modexp as Inner;

/// Largest length accepted for the base, the exponent and the modulus.
const MAX_LENGTH: usize = 1024;

/// Multiplications made regardless of the exponent: table of powers, conversions and reductions.
const FIXED_MULTIPLICATIONS: u64 = 40;

/// Multiplications made for each 64-bit limb of the exponent.
const MULTIPLICATIONS_PER_LIMB: u64 = 80;

/// Divisor applied to the squared modulus size, in 64-bit words, to price one multiplication.
const MULTIPLICATION_DIVISOR: u64 = 4;

pub struct Modexp;

/// Reads a big-endian length word starting at `offset`, treating missing bytes as zero.
///
/// Returns `None` when the value is above [`MAX_LENGTH`].
fn read_length(input: &[u8], offset: usize) -> Option<usize> {
    let mut word = [0u8; 32];
    if let Some(available) = input.get(offset..) {
        let len = available.len().min(32);
        word[..len].copy_from_slice(&available[..len]);
    }

    if word[..24].iter().any(|byte| *byte != 0) {
        return None;
    }

    let mut low = [0u8; 8];
    low.copy_from_slice(&word[24..]);
    usize::try_from(u64::from_be_bytes(low))
        .ok()
        .filter(|len| *len <= MAX_LENGTH)
}

/// Number of 64-bit limbs needed to hold the exponent found at `offset`.
fn exponent_limbs(input: &[u8], offset: usize, len: usize) -> u64 {
    let end = offset.saturating_add(len).min(input.len());
    let present = input.get(offset..end).unwrap_or_default();
    // Bytes past the end of the input are zero and sit at the low end of the exponent.
    let missing = len.saturating_sub(present.len());

    match present.iter().position(|byte| *byte != 0) {
        Some(first) => {
            let significant = present.len().saturating_sub(first).saturating_add(missing);
            (significant as u64).div_ceil(8)
        }
        None => 0,
    }
}

/// Lowest charge for the given input.
pub(crate) fn minimum_cost(input: &[u8]) -> u64 {
    let (Some(base_len), Some(exp_len), Some(mod_len)) = (
        read_length(input, 0),
        read_length(input, 32),
        read_length(input, 64),
    ) else {
        return 0;
    };

    if mod_len == 0 {
        return 0;
    }

    let words = (mod_len as u64).div_ceil(8);
    let limbs = exponent_limbs(input, 96usize.saturating_add(base_len), exp_len);
    let multiplications =
        FIXED_MULTIPLICATIONS.saturating_add(MULTIPLICATIONS_PER_LIMB.saturating_mul(limbs));

    words
        .saturating_mul(words)
        .saturating_mul(multiplications)
        .saturating_div(MULTIPLICATION_DIVISOR)
}

impl Precompile for Modexp {
    fn execute(handle: &mut impl PrecompileHandle) -> PrecompileResult {
        let minimum = minimum_cost(handle.input());
        let available = handle.remaining_gas();

        if available < minimum {
            return Err(PrecompileFailure::Error {
                exit_status: ExitError::OutOfGas,
            });
        }

        let output = Inner::execute(handle)?;

        let charged = available.saturating_sub(handle.remaining_gas());
        handle.record_cost(minimum.saturating_sub(charged))?;

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fp_evm::{Context, ExitReason, ExitSucceed, Transfer};
    use sp_core::{H160, H256, U256};

    struct Handle {
        input: Vec<u8>,
        gas_limit: u64,
        gas_used: u64,
        context: Context,
    }

    impl Handle {
        fn new(input: Vec<u8>, gas_limit: u64) -> Self {
            Self {
                input,
                gas_limit,
                gas_used: 0,
                context: Context {
                    address: H160::from_low_u64_be(5),
                    caller: H160::zero(),
                    apparent_value: U256::zero(),
                },
            }
        }
    }

    impl PrecompileHandle for Handle {
        fn call(
            &mut self,
            _: H160,
            _: Option<Transfer>,
            _: Vec<u8>,
            _: Option<u64>,
            _: bool,
            _: &Context,
        ) -> (ExitReason, Vec<u8>) {
            unimplemented!()
        }

        fn record_cost(&mut self, cost: u64) -> Result<(), ExitError> {
            let used = self
                .gas_used
                .checked_add(cost)
                .filter(|used| *used <= self.gas_limit)
                .ok_or(ExitError::OutOfGas)?;
            self.gas_used = used;
            Ok(())
        }

        fn record_external_cost(
            &mut self,
            _: Option<u64>,
            _: Option<u64>,
            _: Option<u64>,
        ) -> Result<(), ExitError> {
            Ok(())
        }

        fn refund_external_cost(&mut self, _: Option<u64>, _: Option<u64>) {}

        fn remaining_gas(&self) -> u64 {
            self.gas_limit - self.gas_used
        }

        fn log(&mut self, _: H160, _: Vec<H256>, _: Vec<u8>) -> Result<(), ExitError> {
            Ok(())
        }

        fn code_address(&self) -> H160 {
            self.context.address
        }

        fn input(&self) -> &[u8] {
            &self.input
        }

        fn context(&self) -> &Context {
            &self.context
        }

        fn origin(&self) -> H160 {
            H160::zero()
        }

        fn is_static(&self) -> bool {
            true
        }

        fn gas_limit(&self) -> Option<u64> {
            Some(self.gas_limit)
        }

        fn is_contract_being_constructed(&self, _: H160) -> bool {
            false
        }
    }

    fn word(value: usize) -> [u8; 32] {
        let mut word = [0u8; 32];
        word[24..].copy_from_slice(&(value as u64).to_be_bytes());
        word
    }

    fn input(base: &[u8], exponent: &[u8], modulus: &[u8]) -> Vec<u8> {
        [
            &word(base.len())[..],
            &word(exponent.len())[..],
            &word(modulus.len())[..],
            base,
            exponent,
            modulus,
        ]
        .concat()
    }

    fn odd_modulus(len: usize) -> Vec<u8> {
        let mut modulus = vec![0xff; len];
        modulus[0] = 0xfd;
        modulus
    }

    /// Runs both precompiles on the same input and returns `(wrapped, inner)` gas and outputs.
    fn run(input: Vec<u8>) -> ((u64, Vec<u8>), (u64, Vec<u8>)) {
        const GAS: u64 = 100_000_000;

        let mut wrapped = Handle::new(input.clone(), GAS);
        let wrapped_output = Modexp::execute(&mut wrapped).expect("wrapped call succeeds");
        assert_eq!(wrapped_output.exit_status, ExitSucceed::Returned);

        let mut inner = Handle::new(input, GAS);
        let inner_output = Inner::execute(&mut inner).expect("inner call succeeds");

        (
            (wrapped.gas_used, wrapped_output.output),
            (inner.gas_used, inner_output.output),
        )
    }

    #[test]
    fn minimum_follows_modulus_size_and_exponent_limbs() {
        let base = vec![0xff; 1024];
        let modulus = odd_modulus(1024);

        // 128 words: 128 * 128 / 4 = 4096 per multiplication.
        assert_eq!(minimum_cost(&input(&base, &[], &modulus)), 4096 * 40);
        assert_eq!(minimum_cost(&input(&base, &[0], &modulus)), 4096 * 40);
        assert_eq!(minimum_cost(&input(&base, &[1], &modulus)), 4096 * 120);
        assert_eq!(
            minimum_cost(&input(&base, &[0, 0, 0, 1], &modulus)),
            4096 * 120
        );
        assert_eq!(minimum_cost(&input(&base, &[1; 8], &modulus)), 4096 * 120);
        assert_eq!(minimum_cost(&input(&base, &[1; 9], &modulus)), 4096 * 200);

        let small = odd_modulus(256);
        assert_eq!(minimum_cost(&input(&[2], &[1], &small)), 256 * 120);
    }

    #[test]
    fn minimum_is_zero_without_a_modulus_or_with_rejected_lengths() {
        assert_eq!(minimum_cost(&[]), 0);
        assert_eq!(minimum_cost(&input(&[2], &[1], &[])), 0);

        let mut oversized = input(&[2], &[1], &[7]);
        oversized[64..96].copy_from_slice(&word(1025));
        assert_eq!(minimum_cost(&oversized), 0);

        let mut huge = input(&[2], &[1], &[7]);
        huge[64] = 1;
        assert_eq!(minimum_cost(&huge), 0);
    }

    #[test]
    fn truncated_exponent_counts_its_declared_length() {
        let mut data = input(&[], &[], &[]);
        data[32..64].copy_from_slice(&word(16));
        data[64..96].copy_from_slice(&word(1024));
        // Only the top byte of a 16-byte exponent is present.
        data.push(1);

        assert_eq!(minimum_cost(&data), 4096 * (40 + 80 * 2));
    }

    #[test]
    fn short_exponent_on_large_modulus_pays_the_minimum() {
        let data = input(&vec![0xff; 1024], &[1], &odd_modulus(1024));
        let minimum = minimum_cost(&data);

        let ((wrapped_gas, wrapped_output), (inner_gas, inner_output)) = run(data);

        assert!(inner_gas < minimum);
        assert_eq!(wrapped_gas, minimum);
        assert_eq!(wrapped_output, inner_output);
    }

    #[test]
    fn long_exponent_keeps_the_inner_price() {
        let data = input(&vec![0xff; 256], &[0xff; 256], &odd_modulus(256));
        let minimum = minimum_cost(&data);

        let ((wrapped_gas, wrapped_output), (inner_gas, inner_output)) = run(data);

        assert!(inner_gas > minimum);
        assert_eq!(wrapped_gas, inner_gas);
        assert_eq!(wrapped_output, inner_output);
    }

    #[test]
    fn common_signature_shapes_keep_the_inner_price() {
        for len in [256usize, 384, 512] {
            let data = input(&vec![0xab; len], &[1, 0, 1], &odd_modulus(len));

            let ((wrapped_gas, wrapped_output), (inner_gas, inner_output)) = run(data);

            assert_eq!(wrapped_gas, inner_gas, "modulus of {len} bytes");
            assert_eq!(wrapped_output, inner_output);
        }
    }

    #[test]
    fn small_operands_keep_the_inner_price_and_result() {
        // 3 ^ 5 % 7 == 5
        let ((wrapped_gas, wrapped_output), (inner_gas, inner_output)) =
            run(input(&[3], &[5], &[7]));

        assert_eq!(wrapped_gas, inner_gas);
        assert_eq!(wrapped_output, vec![5]);
        assert_eq!(inner_output, vec![5]);
    }

    #[test]
    fn fails_before_computing_when_gas_is_below_the_minimum() {
        let data = input(&vec![0xff; 1024], &[1], &odd_modulus(1024));
        let minimum = minimum_cost(&data);

        let mut handle = Handle::new(data.clone(), minimum - 1);
        let result = Modexp::execute(&mut handle);

        assert!(matches!(
            result,
            Err(PrecompileFailure::Error {
                exit_status: ExitError::OutOfGas
            })
        ));
        assert_eq!(handle.gas_used, 0);

        let mut handle = Handle::new(data, minimum);
        assert!(Modexp::execute(&mut handle).is_ok());
        assert_eq!(handle.gas_used, minimum);
    }

    #[test]
    fn rejected_lengths_still_fail() {
        let mut data = input(&[2], &[1], &[7]);
        data[64..96].copy_from_slice(&word(1025));

        let mut handle = Handle::new(data, 1_000_000);
        assert!(Modexp::execute(&mut handle).is_err());
    }
}
