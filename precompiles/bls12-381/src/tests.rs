//! Runs the precompiles against the test vectors published with EIP-2537
//! (<https://github.com/ethereum/EIPs/tree/master/assets/eip-2537>, CC0).
//!
//! The vectors in `testdata` are copied unchanged, except that the two MSM files only keep the
//! cases of at most 12 pairs; the larger ones add megabytes and exercise nothing but the gas
//! formula, which `msm_gas_follows_the_discount_tables` covers.

use super::*;
use fp_evm::{Context, ExitReason, Transfer};
use sp_core::{H160, H256, U256};

/// Gas given to every call; enough for any vector.
const GAS_LIMIT: u64 = 10_000_000;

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
                address: H160::zero(),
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

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Vector {
    name: String,
    input: String,
    expected: String,
    gas: u64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FailureVector {
    name: String,
    input: String,
}

fn load<T: serde::de::DeserializeOwned>(file: &str) -> Vec<T> {
    let path = format!("{}/testdata/{file}", env!("CARGO_MANIFEST_DIR"));
    let data = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {path}: {e}"));
    let vectors: Vec<T> =
        serde_json::from_str(&data).unwrap_or_else(|e| panic!("parsing {path}: {e}"));
    assert!(!vectors.is_empty(), "{path} holds no vectors");
    vectors
}

fn check_vectors<P: Precompile>(file: &str) {
    for vector in load::<Vector>(file) {
        let name = &vector.name;
        let input = hex::decode(&vector.input).expect("vector input is hex");
        let mut handle = Handle::new(input, GAS_LIMIT);

        let output = P::execute(&mut handle).unwrap_or_else(|e| panic!("{name}: failed: {e:?}"));

        assert_eq!(output.exit_status, ExitSucceed::Returned, "{name}");
        assert_eq!(
            hex::encode(output.output),
            vector.expected,
            "{name}: output"
        );
        assert_eq!(handle.gas_used, vector.gas, "{name}: gas");
    }
}

fn check_failure_vectors<P: Precompile>(file: &str) {
    for vector in load::<FailureVector>(file) {
        let name = &vector.name;
        let input = hex::decode(&vector.input).expect("vector input is hex");
        let mut handle = Handle::new(input, GAS_LIMIT);

        match P::execute(&mut handle) {
            // An error, as opposed to a revert, is what burns all the gas of the call.
            Err(PrecompileFailure::Error { .. }) => {}
            other => panic!("{name}: expected an error, got {other:?}"),
        }
    }
}

#[test]
fn g1_add_vectors() {
    check_vectors::<Bls12381G1Add>("add_G1_bls.json");
    check_failure_vectors::<Bls12381G1Add>("fail-add_G1_bls.json");
}

#[test]
fn g1_msm_vectors() {
    check_vectors::<Bls12381G1Msm>("msm_G1_bls.json");
    check_failure_vectors::<Bls12381G1Msm>("fail-msm_G1_bls.json");
}

#[test]
fn g2_add_vectors() {
    check_vectors::<Bls12381G2Add>("add_G2_bls.json");
    check_failure_vectors::<Bls12381G2Add>("fail-add_G2_bls.json");
}

#[test]
fn g2_msm_vectors() {
    check_vectors::<Bls12381G2Msm>("msm_G2_bls.json");
    check_failure_vectors::<Bls12381G2Msm>("fail-msm_G2_bls.json");
}

#[test]
fn pairing_check_vectors() {
    check_vectors::<Bls12381PairingCheck>("pairing_check_bls.json");
    check_failure_vectors::<Bls12381PairingCheck>("fail-pairing_check_bls.json");
}

#[test]
fn map_fp_to_g1_vectors() {
    check_vectors::<Bls12381MapFpToG1>("map_fp_to_G1_bls.json");
    check_failure_vectors::<Bls12381MapFpToG1>("fail-map_fp_to_G1_bls.json");
}

#[test]
fn map_fp2_to_g2_vectors() {
    check_vectors::<Bls12381MapFp2ToG2>("map_fp2_to_G2_bls.json");
    check_failure_vectors::<Bls12381MapFp2ToG2>("fail-map_fp2_to_G2_bls.json");
}

#[test]
fn msm_gas_follows_the_discount_tables() {
    let g1 = |pairs: usize| {
        msm_gas(
            pairs * G1_MSM_PAIR_LEN,
            G1_MSM_PAIR_LEN,
            G1_MUL_GAS,
            &G1_MSM_DISCOUNTS,
        )
    };
    let g2 = |pairs: usize| {
        msm_gas(
            pairs * G2_MSM_PAIR_LEN,
            G2_MSM_PAIR_LEN,
            G2_MUL_GAS,
            &G2_MSM_DISCOUNTS,
        )
    };

    // Gas values from the `discount_table_<k>` cases of the EIP's MSM vectors.
    assert_eq!(g1(1), 12_000);
    assert_eq!(g1(2), 22_776);
    assert_eq!(g1(46), 331_752);
    assert_eq!(g2(1), 22_500);
    assert_eq!(g2(3), 62_302);
    assert_eq!(g2(45), 620_662);

    // The last discount applies from 128 pairs on.
    assert_eq!(g1(128), 128 * 12_000 * 519 / 1_000);
    assert_eq!(g1(129), 129 * 12_000 * 519 / 1_000);
    assert_eq!(g2(128), 128 * 22_500 * 524 / 1_000);
    assert_eq!(g2(1_000), 1_000 * 22_500 * 524 / 1_000);
}

#[test]
fn msm_gas_rounds_the_pair_count_down() {
    let g1 = |len: usize| msm_gas(len, G1_MSM_PAIR_LEN, G1_MUL_GAS, &G1_MSM_DISCOUNTS);

    // Less than one pair costs nothing; the call is then rejected for its length.
    assert_eq!(g1(0), 0);
    assert_eq!(g1(G1_MSM_PAIR_LEN - 1), 0);
    assert_eq!(g1(2 * G1_MSM_PAIR_LEN - 1), 12_000);
}

#[test]
fn fails_with_out_of_gas_when_the_limit_is_below_the_cost() {
    let input = vec![0u8; 2 * G1_LEN];

    let mut handle = Handle::new(input.clone(), G1_ADD_GAS - 1);
    assert_eq!(
        <Bls12381G1Add>::execute(&mut handle),
        Err(PrecompileFailure::Error {
            exit_status: ExitError::OutOfGas
        })
    );

    let mut handle = Handle::new(input, G1_ADD_GAS);
    let output = <Bls12381G1Add>::execute(&mut handle).expect("infinity plus infinity is valid");
    assert_eq!(output.output, vec![0u8; G1_LEN]);
}

#[test]
fn the_gas_multiplier_scales_the_charge() {
    /// A vector file, a multiplier and the precompile charging it.
    type Case = (&'static str, u64, fn(&mut Handle) -> PrecompileResult);

    let cases: [Case; 7] = [
        ("add_G1_bls.json", 4, Bls12381G1Add::<4>::execute),
        ("add_G2_bls.json", 6, Bls12381G2Add::<6>::execute),
        ("msm_G1_bls.json", 7, Bls12381G1Msm::<7>::execute),
        ("msm_G2_bls.json", 7, Bls12381G2Msm::<7>::execute),
        (
            "pairing_check_bls.json",
            3,
            Bls12381PairingCheck::<3>::execute,
        ),
        ("map_fp_to_G1_bls.json", 2, Bls12381MapFpToG1::<2>::execute),
        (
            "map_fp2_to_G2_bls.json",
            5,
            Bls12381MapFp2ToG2::<5>::execute,
        ),
    ];

    for (file, multiplier, execute) in cases {
        for vector in load::<Vector>(file) {
            let name = &vector.name;
            let input = hex::decode(&vector.input).expect("input is hex");
            let gas = vector.gas * multiplier;

            let mut handle = Handle::new(input.clone(), gas - 1);
            assert_eq!(
                execute(&mut handle),
                Err(PrecompileFailure::Error {
                    exit_status: ExitError::OutOfGas
                }),
                "{name}"
            );

            let mut handle = Handle::new(input, gas);
            let output = execute(&mut handle).unwrap_or_else(|e| panic!("{name}: failed: {e:?}"));
            assert_eq!(hex::encode(output.output), vector.expected, "{name}");
            assert_eq!(handle.gas_used, gas, "{name}: gas");
        }
    }
}
