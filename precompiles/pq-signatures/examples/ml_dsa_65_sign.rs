//! Off-chain ML-DSA-65 signer for the `VERIFY_MLDSA65` precompile and `HybridWallet.sol`.
//!
//! ```text
//! cargo run -p pallet-evm-precompile-pq-signatures --example ml_dsa_65_sign -- <seed> [<message>]
//! ```
//!
//! `seed` is 32 bytes of hex: the key pair is derived from it, so keep it secret. With only the
//! seed, prints the public key to register in the wallet. With a 32-byte `message` (for example
//! `HybridWallet.operationHash(...)`), also prints a signature over it, with an empty context as
//! EIP-8051 requires. Signing is hedged: each run draws fresh randomness from the OS.
//!
//! This is a demonstration tool: it takes the seed on the command line, which a real wallet must
//! not do.

use libcrux_ml_dsa::ml_dsa_65;
use std::io::Read;

fn parse32(name: &str, value: &str) -> [u8; 32] {
    let bytes =
        hex::decode(value.trim_start_matches("0x")).unwrap_or_else(|_| panic!("{name} is not hex"));
    bytes
        .try_into()
        .unwrap_or_else(|_| panic!("{name} must be 32 bytes"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(seed) = args.first() else {
        eprintln!("usage: ml_dsa_65_sign <seed> [<message>]");
        std::process::exit(2);
    };
    let key_pair = ml_dsa_65::generate_key_pair(parse32("seed", seed));
    println!(
        "publicKey: 0x{}",
        hex::encode(key_pair.verification_key.as_slice())
    );

    if let Some(message) = args.get(1) {
        let message = parse32("message", message);
        let mut randomness = [0u8; 32];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut randomness))
            .expect("read randomness from the OS");
        let signature = ml_dsa_65::sign(&key_pair.signing_key, &message, b"", randomness)
            .expect("ML-DSA-65 signing");
        println!("signature: 0x{}", hex::encode(signature.as_slice()));
    }
}
