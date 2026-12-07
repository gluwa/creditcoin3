use crate::mock::*;
use crate::*;
use fips204::traits::{KeyGen, SerDes, Signer};
use precompile_utils::testing::*;
use sp_core::H160;

const MESSAGE: &[u8] = b"Hello, post-quantum Creditcoin!";
const CONTEXT: &[u8] = b"CTC-PQ-v1";

fn precompiles() -> Precompiles<Runtime> {
    PrecompilesValue::get()
}

fn caller() -> H160 {
    Account::Alice.into()
}

/// Signs with `fips204`, an implementation independent of the verifier's `libcrux-ml-dsa`.
fn sign_44(seed: u8, message: &[u8], context: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (pk, sk) = fips204::ml_dsa_44::KG::keygen_from_seed(&[seed; 32]);
    let sig = sk
        .try_sign_with_seed(&[seed; 32], message, context)
        .unwrap();
    (pk.into_bytes().to_vec(), sig.to_vec())
}

fn sign_65(seed: u8, message: &[u8], context: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (pk, sk) = fips204::ml_dsa_65::KG::keygen_from_seed(&[seed; 32]);
    let sig = sk
        .try_sign_with_seed(&[seed; 32], message, context)
        .unwrap();
    (pk.into_bytes().to_vec(), sig.to_vec())
}

fn call_44(message: &[u8], context: &[u8], signature: Vec<u8>, public_key: Vec<u8>) -> PCall {
    PCall::verify_ml_dsa_44 {
        message: message.to_vec().into(),
        context: context.to_vec().into(),
        signature: signature.into(),
        public_key: public_key.into(),
    }
}

fn call_65(message: &[u8], context: &[u8], signature: Vec<u8>, public_key: Vec<u8>) -> PCall {
    PCall::verify_ml_dsa_65 {
        message: message.to_vec().into(),
        context: context.to_vec().into(),
        signature: signature.into(),
        public_key: public_key.into(),
    }
}

fn returns(call: PCall, expected: bool) {
    precompiles()
        .prepare_test(caller(), Account::Precompile, call)
        .expect_no_logs()
        .execute_returns(expected);
}

fn reverts_with(call: PCall, reason: &str) {
    precompiles()
        .prepare_test(caller(), Account::Precompile, call)
        .execute_reverts(|output| output == reason.as_bytes());
}

#[test]
fn valid_signatures_verify() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, sig) = sign_44(1, MESSAGE, CONTEXT);
        returns(call_44(MESSAGE, CONTEXT, sig, pk), true);

        let (pk, sig) = sign_65(1, MESSAGE, CONTEXT);
        returns(call_65(MESSAGE, CONTEXT, sig, pk), true);
    });
}

#[test]
fn empty_message_and_context_verify() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, sig) = sign_65(2, b"", b"");
        returns(call_65(b"", b"", sig, pk), true);
    });
}

#[test]
fn tampered_signature_is_rejected() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, mut sig) = sign_65(3, MESSAGE, CONTEXT);
        sig[100] ^= 1;
        returns(call_65(MESSAGE, CONTEXT, sig, pk), false);

        let (pk, mut sig) = sign_44(3, MESSAGE, CONTEXT);
        let last = sig.len() - 1;
        sig[last] ^= 0xff;
        returns(call_44(MESSAGE, CONTEXT, sig, pk), false);
    });
}

#[test]
fn wrong_message_context_or_key_is_rejected() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, sig) = sign_65(4, MESSAGE, CONTEXT);
        returns(
            call_65(b"another message", CONTEXT, sig.clone(), pk.clone()),
            false,
        );
        returns(
            call_65(MESSAGE, b"CTC-PQ-v2", sig.clone(), pk.clone()),
            false,
        );
        returns(call_65(MESSAGE, b"", sig.clone(), pk), false);

        let (other_pk, _) = sign_65(5, MESSAGE, CONTEXT);
        returns(call_65(MESSAGE, CONTEXT, sig, other_pk), false);
    });
}

#[test]
fn tampered_public_key_is_rejected() {
    ExtBuilder::default().build().execute_with(|| {
        let (mut pk, sig) = sign_65(6, MESSAGE, CONTEXT);
        pk[40] ^= 1;
        returns(call_65(MESSAGE, CONTEXT, sig, pk), false);
    });
}

#[test]
fn parameter_set_mismatch_reverts() {
    ExtBuilder::default().build().execute_with(|| {
        // An ML-DSA-65 signature and key sent to the ML-DSA-44 entry point.
        let (pk, sig) = sign_65(7, MESSAGE, CONTEXT);
        reverts_with(
            call_44(MESSAGE, CONTEXT, sig, pk),
            "Invalid signature length for ML-DSA-44",
        );

        // An ML-DSA-44 signature and key sent to the ML-DSA-65 entry point.
        let (pk, sig) = sign_44(7, MESSAGE, CONTEXT);
        reverts_with(
            call_65(MESSAGE, CONTEXT, sig, pk),
            "Invalid signature length for ML-DSA-65",
        );
    });
}

#[test]
fn wrong_public_key_length_reverts() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, sig) = sign_65(8, MESSAGE, CONTEXT);
        reverts_with(
            call_65(MESSAGE, CONTEXT, sig, pk[..pk.len() - 1].to_vec()),
            "Invalid public key length for ML-DSA-65",
        );
    });
}

#[test]
fn oversized_inputs_revert_before_verification() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, sig) = sign_65(9, MESSAGE, CONTEXT);

        let mut long_sig = sig.clone();
        long_sig.push(0);
        precompiles()
            .prepare_test(
                caller(),
                Account::Precompile,
                call_65(MESSAGE, CONTEXT, long_sig, pk.clone()),
            )
            .execute_reverts(|output| output.starts_with(b"signature: Value is too large"));

        let long_context = vec![0u8; MAX_CONTEXT_LEN as usize + 1];
        precompiles()
            .prepare_test(
                caller(),
                Account::Precompile,
                call_65(MESSAGE, &long_context, sig, pk),
            )
            .execute_reverts(|output| output.starts_with(b"context: Value is too large"));
    });
}

#[test]
fn max_context_length_is_accepted() {
    ExtBuilder::default().build().execute_with(|| {
        let context = vec![0x5a; MAX_CONTEXT_LEN as usize];
        let (pk, sig) = sign_44(10, MESSAGE, &context);
        returns(call_44(MESSAGE, &context, sig, pk), true);
    });
}

#[test]
fn gas_follows_weight_and_input_length() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, sig) = sign_65(11, MESSAGE, CONTEXT);
        let expected =
            verify_gas::<Runtime>(ML_DSA_65_VERIFY_REF_TIME, MESSAGE.len() + CONTEXT.len());
        // 250 µs plus 5 ns per hashed byte at the production 50_000 ref_time per gas.
        assert_eq!(expected, (250_000_000 + 5_000 * 40) / 50_000);
        precompiles()
            .prepare_test(
                caller(),
                Account::Precompile,
                call_65(MESSAGE, CONTEXT, sig, pk),
            )
            .expect_cost(expected)
            .execute_returns(true);

        let (pk, sig) = sign_44(11, MESSAGE, CONTEXT);
        precompiles()
            .prepare_test(
                caller(),
                Account::Precompile,
                call_44(MESSAGE, CONTEXT, sig, pk),
            )
            .expect_cost(verify_gas::<Runtime>(
                ML_DSA_44_VERIFY_REF_TIME,
                MESSAGE.len() + CONTEXT.len(),
            ))
            .execute_returns(true);
    });
}

#[test]
fn invalid_signature_is_charged_like_a_valid_one() {
    ExtBuilder::default().build().execute_with(|| {
        let (pk, mut sig) = sign_65(12, MESSAGE, CONTEXT);
        sig[0] ^= 1;
        precompiles()
            .prepare_test(
                caller(),
                Account::Precompile,
                call_65(MESSAGE, CONTEXT, sig, pk),
            )
            .expect_cost(verify_gas::<Runtime>(
                ML_DSA_65_VERIFY_REF_TIME,
                MESSAGE.len() + CONTEXT.len(),
            ))
            .execute_returns(false);
    });
}

#[derive(serde::Deserialize)]
struct AcvpCase {
    set: String,
    tc: u32,
    ok: bool,
    pk: String,
    msg: String,
    ctx: String,
    sig: String,
    reason: String,
}

/// NIST ACVP ML-DSA sigVer vectors (FIPS 204, external interface, pure), one valid pair per
/// parameter set plus one case for every failure reason in the published test groups.
#[test]
fn nist_acvp_sigver_vectors() {
    let cases: Vec<AcvpCase> =
        serde_json::from_str(include_str!("../testdata/acvp_ml_dsa_sigver_subset.json")).unwrap();
    assert_eq!(cases.len(), 12);
    ExtBuilder::default().build().execute_with(|| {
        for case in cases {
            let h = |s: &str| hex::decode(s).unwrap();
            let call = match case.set.as_str() {
                "ML-DSA-44" => call_44(&h(&case.msg), &h(&case.ctx), h(&case.sig), h(&case.pk)),
                "ML-DSA-65" => call_65(&h(&case.msg), &h(&case.ctx), h(&case.sig), h(&case.pk)),
                other => panic!("unexpected parameter set {other}"),
            };
            println!(
                "ACVP tc {} {}: {} (expect {})",
                case.tc, case.set, case.reason, case.ok
            );
            precompiles()
                .prepare_test(caller(), Account::Precompile, call)
                .execute_returns(case.ok);
        }
    });
}
