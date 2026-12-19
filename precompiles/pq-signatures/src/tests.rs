use crate::mock::*;
use crate::*;
use precompile_utils::testing::*;
use sp_core::H160;

#[derive(serde::Deserialize)]
struct Vector {
    msg: String,
    pk: String,
    sig: String,
}

#[derive(serde::Deserialize)]
struct VectorFile {
    vectors: Vec<Vector>,
}

struct Decoded {
    msg: Vec<u8>,
    pk: Vec<u8>,
    sig: Vec<u8>,
}

fn load(json: &str) -> Vec<Decoded> {
    let file: VectorFile = serde_json::from_str(json).unwrap();
    file.vectors
        .into_iter()
        .map(|v| Decoded {
            msg: hex::decode(v.msg).unwrap(),
            pk: hex::decode(v.pk).unwrap(),
            sig: hex::decode(v.sig).unwrap(),
        })
        .collect()
}

/// EIP-8051 vectors with 32-byte messages, entries 0 to 3 of each file.
fn mldsa65_vectors() -> Vec<Decoded> {
    load(include_str!("../testdata/eip8051_mldsa65_32_subset.json"))
}

fn mldsa87_vectors() -> Vec<Decoded> {
    load(include_str!("../testdata/eip8051_mldsa87_32_subset.json"))
}

/// Original Falcon-512 signatures from PQClean, independent of this crate's verifier.
fn falcon_vectors() -> Vec<Decoded> {
    load(include_str!("../testdata/falcon512_pqclean_32.json"))
}

fn precompiles() -> Precompiles<Runtime> {
    PrecompilesValue::get()
}

fn call(address: u64, input: Vec<u8>) -> PrecompilesTester<'static, Precompiles<Runtime>> {
    // The precompile set is a zero-sized value, so leaking it costs nothing in tests.
    let set: &'static Precompiles<Runtime> = Box::leak(Box::new(precompiles()));
    set.prepare_test(
        H160::from(Account::Alice),
        H160::from_low_u64_be(address),
        input,
    )
}

fn word(value: u8) -> Vec<u8> {
    let mut out = vec![0u8; 32];
    out[31] = value;
    out
}

fn invalid(reason: &str) -> ExitError {
    ExitError::Other(reason.to_string().into())
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

mod ml_dsa {
    use super::*;

    #[test]
    fn eip_8051_vectors_verify() {
        ExtBuilder::default().build().execute_with(|| {
            for v in mldsa65_vectors() {
                call(VERIFY_MLDSA65_ADDRESS, concat(&[&v.msg, &v.sig, &v.pk]))
                    .expect_cost(ML_DSA_65_EIP_GAS)
                    .expect_no_logs()
                    .execute_returns_raw(word(1));
            }
            for v in mldsa87_vectors() {
                call(VERIFY_MLDSA87_ADDRESS, concat(&[&v.msg, &v.sig, &v.pk]))
                    .expect_cost(ML_DSA_87_EIP_GAS)
                    .expect_no_logs()
                    .execute_returns_raw(word(1));
            }
        });
    }

    #[test]
    fn tampered_message_or_signature_returns_zero() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &mldsa65_vectors()[0];
            let mut msg = v.msg.clone();
            msg[0] ^= 1;
            call(VERIFY_MLDSA65_ADDRESS, concat(&[&msg, &v.sig, &v.pk]))
                .execute_returns_raw(word(0));

            let mut sig = v.sig.clone();
            sig[100] ^= 1;
            call(VERIFY_MLDSA65_ADDRESS, concat(&[&v.msg, &sig, &v.pk]))
                .execute_returns_raw(word(0));

            let v = &mldsa87_vectors()[0];
            let mut msg = v.msg.clone();
            msg[31] ^= 0x80;
            call(VERIFY_MLDSA87_ADDRESS, concat(&[&msg, &v.sig, &v.pk]))
                .execute_returns_raw(word(0));
        });
    }

    #[test]
    fn signature_under_another_key_returns_zero() {
        ExtBuilder::default().build().execute_with(|| {
            let vectors = mldsa65_vectors();
            let (a, b) = (&vectors[0], &vectors[1]);
            call(VERIFY_MLDSA65_ADDRESS, concat(&[&a.msg, &a.sig, &b.pk]))
                .execute_returns_raw(word(0));
        });
    }

    #[test]
    fn parameter_sets_do_not_mix() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &mldsa65_vectors()[0];
            call(VERIFY_MLDSA87_ADDRESS, concat(&[&v.msg, &v.sig, &v.pk]))
                .execute_error(invalid("invalid input length"));
        });
    }

    #[test]
    fn wrong_input_length_is_an_error() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &mldsa65_vectors()[0];
            let mut input = concat(&[&v.msg, &v.sig, &v.pk]);
            input.push(0);
            call(VERIFY_MLDSA65_ADDRESS, input).execute_error(invalid("invalid input length"));
            call(VERIFY_MLDSA65_ADDRESS, Vec::new()).execute_error(invalid("invalid input length"));
        });
    }

    #[test]
    fn insufficient_gas_fails_before_verification() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &mldsa65_vectors()[0];
            call(VERIFY_MLDSA65_ADDRESS, concat(&[&v.msg, &v.sig, &v.pk]))
                .with_target_gas(Some(ML_DSA_65_EIP_GAS - 1))
                .execute_error(ExitError::OutOfGas);
        });
    }
}

mod falcon_precompiles {
    use super::*;

    /// PQClean public key `0x09 || h` to the EIP-8052 layout `h`.
    fn eip_public_key(pk: &[u8]) -> Vec<u8> {
        assert_eq!(pk[0], 0x09);
        pk[1..].to_vec()
    }

    /// PQClean padded signature `0x39 || r || s2 (625)` to the EIP-8052 layout
    /// `r || s2 (626)`, zero-padded.
    fn eip_signature(sig: &[u8]) -> Vec<u8> {
        assert_eq!(sig[0], 0x39);
        let mut out = sig[1..].to_vec();
        out.push(0);
        assert_eq!(out.len(), falcon::SIGNATURE_LEN);
        out
    }

    fn challenge(msg: &[u8], sig: &[u8]) -> Vec<u8> {
        let sig = eip_signature(sig);
        let salt = &sig[..falcon::SALT_LEN];
        falcon::encode_modq(&falcon::hash_to_point(salt, msg)).to_vec()
    }

    #[test]
    fn pqclean_signatures_verify_through_both_precompiles() {
        ExtBuilder::default().build().execute_with(|| {
            for v in falcon_vectors() {
                let sig = eip_signature(&v.sig);
                let c = challenge(&v.msg, &v.sig);
                call(
                    FALCON_HASH_TO_POINT_SHAKE256_ADDRESS,
                    concat(&[&v.msg, &sig]),
                )
                .expect_cost(FALCON_HASH_TO_POINT_EIP_GAS)
                .expect_no_logs()
                .execute_returns_raw(c.clone());
                call(
                    FALCON_CORE_ADDRESS,
                    concat(&[&sig, &eip_public_key(&v.pk), &c]),
                )
                .expect_cost(FALCON_CORE_EIP_GAS)
                .expect_no_logs()
                .execute_returns_raw(word(1));
            }
        });
    }

    #[derive(serde::Deserialize)]
    struct Case {
        msg: String,
        sig: String,
        pk: String,
        challenge: String,
        valid: bool,
    }

    #[derive(serde::Deserialize)]
    struct CaseFile {
        vectors: Vec<Case>,
    }

    /// Valid and tampered signatures in the EIP-8052 layout, with the outputs PQClean's verifier
    /// gives for them.
    #[test]
    fn eip8052_cases_match_pqclean() {
        let file: CaseFile =
            serde_json::from_str(include_str!("../testdata/eip8052_falcon512_cases.json")).unwrap();
        assert!(file.vectors.iter().any(|c| c.valid) && file.vectors.iter().any(|c| !c.valid));
        ExtBuilder::default().build().execute_with(|| {
            for c in file.vectors {
                let [msg, sig, pk, challenge] =
                    [c.msg, c.sig, c.pk, c.challenge].map(|h| hex::decode(h).unwrap());
                call(FALCON_HASH_TO_POINT_SHAKE256_ADDRESS, concat(&[&msg, &sig]))
                    .execute_returns_raw(challenge.clone());
                call(FALCON_CORE_ADDRESS, concat(&[&sig, &pk, &challenge]))
                    .execute_returns_raw(if c.valid { word(1) } else { Vec::new() });
            }
        });
    }

    #[test]
    fn challenge_of_another_message_is_rejected() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &falcon_vectors()[0];
            let mut msg = v.msg.clone();
            msg[0] ^= 1;
            let c = challenge(&msg, &v.sig);
            call(
                FALCON_CORE_ADDRESS,
                concat(&[&eip_signature(&v.sig), &eip_public_key(&v.pk), &c]),
            )
            .execute_returns_raw(Vec::new());
        });
    }

    #[test]
    fn signature_under_another_key_is_rejected() {
        ExtBuilder::default().build().execute_with(|| {
            let vectors = falcon_vectors();
            let (a, b) = (&vectors[0], &vectors[1]);
            call(
                FALCON_CORE_ADDRESS,
                concat(&[
                    &eip_signature(&a.sig),
                    &eip_public_key(&b.pk),
                    &challenge(&a.msg, &a.sig),
                ]),
            )
            .execute_returns_raw(Vec::new());
        });
    }

    #[test]
    fn malformed_signature_is_an_error() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &falcon_vectors()[0];
            // Zeroed compressed s2: the unary run never ends.
            let mut sig = eip_signature(&v.sig);
            sig[falcon::SALT_LEN..].fill(0);
            call(
                FALCON_HASH_TO_POINT_SHAKE256_ADDRESS,
                concat(&[&v.msg, &sig]),
            )
            .execute_error(invalid("invalid signature encoding"));
            call(
                FALCON_CORE_ADDRESS,
                concat(&[&sig, &eip_public_key(&v.pk), &challenge(&v.msg, &v.sig)]),
            )
            .execute_error(invalid("invalid signature encoding"));

            // Non-zero padding after the encoded values.
            let mut sig = eip_signature(&v.sig);
            *sig.last_mut().unwrap() = 1;
            call(
                FALCON_HASH_TO_POINT_SHAKE256_ADDRESS,
                concat(&[&v.msg, &sig]),
            )
            .execute_error(invalid("invalid signature encoding"));
        });
    }

    #[test]
    fn out_of_range_public_key_is_an_error() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &falcon_vectors()[0];
            let mut pk = eip_public_key(&v.pk);
            pk[0] = 0xFF;
            pk[1] |= 0xFC;
            call(
                FALCON_CORE_ADDRESS,
                concat(&[&eip_signature(&v.sig), &pk, &challenge(&v.msg, &v.sig)]),
            )
            .execute_error(invalid("invalid public key encoding"));
        });
    }

    #[test]
    fn wrong_input_length_is_an_error() {
        ExtBuilder::default().build().execute_with(|| {
            let v = &falcon_vectors()[0];
            // The PQClean layout, header byte included, is one byte short of the EIP layout.
            call(
                FALCON_HASH_TO_POINT_SHAKE256_ADDRESS,
                concat(&[&v.msg, &v.sig[..665]]),
            )
            .execute_error(invalid("invalid input length"));
            call(FALCON_CORE_ADDRESS, vec![0u8; 100])
                .execute_error(invalid("invalid input length"));
        });
    }
}

/// Runs `solidity/HybridWallet.sol`, compiled, in the mock EVM against the real precompiles.
mod hybrid_wallet {
    use super::*;
    use libcrux_ml_dsa::ml_dsa_65;
    use pallet_evm::Runner;
    use precompile_utils::solidity::codec::{
        encode_arguments, encode_with_selector, Address, UnboundedBytes,
    };
    use sp_core::{H256, U256};

    // `solc 0.8.39 --optimize --bin solidity/HybridWallet.sol solidity/PqVerifier.sol`.
    const WALLET_BYTECODE: &str = include_str!("../testdata/HybridWallet.bin");
    const VERIFIER_BYTECODE: &str = include_str!("../testdata/PqVerifier.bin");
    const GAS_LIMIT: u64 = 60_000_000;

    fn selector(signature: &str) -> u32 {
        let hash = sp_io::hashing::keccak_256(signature.as_bytes());
        u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]])
    }

    fn deploy_wallet(owner: H160, pq_public_key: &[u8]) -> H160 {
        let mut init = hex::decode(WALLET_BYTECODE.trim()).unwrap();
        init.extend(encode_arguments((
            Address(owner),
            UnboundedBytes::from(pq_public_key.to_vec()),
        )));
        deploy(owner, init)
    }

    fn deploy(owner: H160, init: Vec<u8>) -> H160 {
        let info = <Runtime as pallet_evm::Config>::Runner::create(
            owner,
            init,
            U256::zero(),
            GAS_LIMIT,
            None,
            None,
            None,
            Vec::new(),
            Vec::new(),
            // Not transactional: the mock has no fee market, so no gas price is set.
            false,
            false,
            None,
            None,
            <Runtime as pallet_evm::Config>::config(),
        )
        .expect("create runs");
        assert!(info.exit_reason.is_succeed(), "{:?}", info.exit_reason);
        info.value
    }

    fn call(from: H160, to: H160, input: Vec<u8>) -> (bool, Vec<u8>) {
        let info = <Runtime as pallet_evm::Config>::Runner::call(
            from,
            to,
            input,
            U256::zero(),
            GAS_LIMIT,
            None,
            None,
            None,
            Vec::new(),
            Vec::new(),
            // Not transactional: the mock has no fee market, so no gas price is set.
            false,
            false,
            None,
            None,
            <Runtime as pallet_evm::Config>::config(),
        )
        .expect("call runs");
        (info.exit_reason.is_succeed(), info.value)
    }

    fn operation_hash(wallet: H160, to: H160, data: &[u8]) -> [u8; 32] {
        let input = encode_with_selector(
            selector("operationHash(address,uint256,bytes)"),
            (
                Address(to),
                U256::zero(),
                UnboundedBytes::from(data.to_vec()),
            ),
        );
        let (ok, out) = call(H160::from(Account::Alice), wallet, input);
        assert!(ok);
        H256::from_slice(&out).0
    }

    fn execute(from: H160, wallet: H160, to: H160, data: &[u8], signature: &[u8]) -> bool {
        let input = encode_with_selector(
            selector("execute(address,uint256,bytes,bytes)"),
            (
                Address(to),
                U256::zero(),
                UnboundedBytes::from(data.to_vec()),
                UnboundedBytes::from(signature.to_vec()),
            ),
        );
        call(from, wallet, input).0
    }

    fn nonce(wallet: H160) -> U256 {
        let (ok, out) = call(
            H160::from(Account::Alice),
            wallet,
            encode_with_selector(selector("nonce()"), ()),
        );
        assert!(ok);
        U256::from_big_endian(&out)
    }

    #[test]
    fn acts_only_with_both_signatures() {
        ExtBuilder::default().build().execute_with(|| {
            let owner = H160::from(Account::Alice);
            let stranger = H160::from(Account::Bob);
            let keys = ml_dsa_65::generate_key_pair([7u8; 32]);
            let other_keys = ml_dsa_65::generate_key_pair([8u8; 32]);
            let wallet = deploy_wallet(owner, keys.verification_key.as_slice());
            let (to, data) = (stranger, b"post-quantum hello".to_vec());

            let hash = operation_hash(wallet, to, &data);
            let sign = |key: &ml_dsa_65::MLDSA65SigningKey| {
                ml_dsa_65::sign(key, &hash, b"", [9u8; 32])
                    .unwrap()
                    .as_slice()
                    .to_vec()
            };
            let signature = sign(&keys.signing_key);

            // Classical key alone: the owner with a post-quantum signature from another key.
            assert!(!execute(
                owner,
                wallet,
                to,
                &data,
                &sign(&other_keys.signing_key)
            ));
            // Post-quantum key alone: a valid signature submitted by someone else.
            assert!(!execute(stranger, wallet, to, &data, &signature));
            // Both keys.
            assert!(execute(owner, wallet, to, &data, &signature));
            assert_eq!(nonce(wallet), U256::one());
            // The nonce moved on, so the same signature cannot be replayed.
            assert!(!execute(owner, wallet, to, &data, &signature));
        });
    }

    fn verifies(
        verifier: H160,
        function: &str,
        message: &[u8],
        signature: &[u8],
        public_key: &[u8],
    ) -> bool {
        let input = encode_with_selector(
            selector(&format!("{function}(bytes32,bytes,bytes)")),
            (
                H256::from_slice(message),
                UnboundedBytes::from(signature.to_vec()),
                UnboundedBytes::from(public_key.to_vec()),
            ),
        );
        let (ok, out) = call(H160::from(Account::Alice), verifier, input);
        assert!(ok);
        out == word(1)
    }

    #[test]
    fn solidity_library_verifies_every_scheme() {
        ExtBuilder::default().build().execute_with(|| {
            let verifier = deploy(
                H160::from(Account::Alice),
                hex::decode(VERIFIER_BYTECODE.trim()).unwrap(),
            );
            for (function, v) in [
                ("verifyMlDsa65", &mldsa65_vectors()[0]),
                ("verifyMlDsa87", &mldsa87_vectors()[0]),
            ] {
                assert!(verifies(verifier, function, &v.msg, &v.sig, &v.pk));
                let mut msg = v.msg.clone();
                msg[0] ^= 1;
                assert!(!verifies(verifier, function, &msg, &v.sig, &v.pk));
            }

            let v = &falcon_vectors()[0];
            let mut sig = v.sig[1..].to_vec();
            sig.push(0);
            let pk = &v.pk[1..];
            assert!(verifies(verifier, "verifyFalcon512", &v.msg, &sig, pk));
            let mut msg = v.msg.clone();
            msg[0] ^= 1;
            assert!(!verifies(verifier, "verifyFalcon512", &msg, &sig, pk));
            // A malformed signature makes the precompile fail; the library returns false.
            assert!(!verifies(
                verifier,
                "verifyFalcon512",
                &v.msg,
                &[0u8; 666],
                pk
            ));
        });
    }
}
