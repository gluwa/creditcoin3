//! Measures whole EVM blocks: executing their Ethereum transactions and then
//! `pallet_ethereum`'s `on_finalize`, which builds the block's receipts, bloom
//! and roots.
//!
//! Every Ethereum transaction is charged `gas_to_weight(used_gas)` and nothing
//! else, so the finalize work has to be paid for out of that same per-gas
//! weight. Each benchmark fills a block with one shape of transaction that buys
//! a lot of finalize work per unit of gas, so its fitted weight divided by the
//! gas the shape uses (see `shape_gas` in the tests) is that shape's real
//! ref_time per gas, which `tests::per_gas_charge_covers_execution_and_finalize`
//! checks against `WeightPerGas` using the committed `weights::evm_block`.

use alloc::vec;
use alloc::vec::Vec;
#[cfg(feature = "runtime-benchmarks")]
use core::marker::PhantomData;
use ethereum::{legacy::TransactionSignature, LegacyTransaction, ReceiptV4 as Receipt};
use frame_support::traits::Hooks;
use frame_system::pallet_prelude::BlockNumberFor;
use pallet_ethereum::{Transaction, TransactionAction};
use pallet_evm::FeeCalculator;
use sp_core::{H160, H256, U256};

#[cfg(feature = "runtime-benchmarks")]
pub struct Pallet<T: Config>(PhantomData<T>);

pub trait Config: pallet_ethereum::Config {
    /// Gives `who` enough balance to pay for any transaction a block can hold.
    fn fund(who: H160);
    /// Applies `transaction` from `from` as a block author would, after the
    /// signature has been checked.
    fn transact(from: H160, transaction: Transaction);
}

impl Config for crate::Runtime {
    fn fund(who: H160) {
        use frame_support::traits::Currency;
        use pallet_evm::AddressMapping;
        let account = crate::AddressMapping::into_account_id(who);
        crate::Balances::make_free_balance_be(&account, 1_000_000_000_000_000_000_000_000);
    }

    fn transact(from: H160, transaction: Transaction) {
        crate::Ethereum::transact(
            pallet_ethereum::RawOrigin::EthereumTransaction(from).into(),
            transaction,
        )
        .expect("benchmarked transactions apply; qed");
    }
}

const KIB: usize = 1024;
use crate::BLOCK_GAS_LIMIT;
const CONTRACT: H160 = H160::repeat_byte(0xcc);
const SENDER: H160 = H160::repeat_byte(0xaa);

/// How many times the loop body is repeated per iteration in `looped` code, for
/// each looped shape. Unrolling keeps the loop's own ~40 gas per iteration small
/// next to the body, as an attacker writing the contract would.
const LOG0_UNROLL: usize = 64;
const LOG4_UNROLL: usize = 16;

/// `PUSH0 PUSH0 LOG0`: an empty, topic-less log for 379 gas.
const LOG0: &[u8] = &[0x5f, 0x5f, 0xa0];
/// Six `PUSH0`s and `LOG4`: an empty log with four topics for 1887 gas.
const LOG4: &[u8] = &[0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0xa4];
/// `GAS GAS SSTORE`: writes a new slot. The remaining gas differs on every
/// iteration, so every key is fresh, and it is never zero.
const SSTORE_NEW: &[u8] = &[0x5a, 0x5a, 0x55];
/// `DUP1 DUP1 SSTORE`: writes the loop counter to the slot it names. With slots
/// `1..=k` already set to something else, this changes an existing slot.
const SSTORE_CHANGE: &[u8] = &[0x80, 0x80, 0x55];

/// Code that runs `body` `unroll` times per iteration, for as many iterations as
/// the first calldata word says. The counter stays on top of the stack, so a
/// body may read it with `DUP1`, but must leave the stack as it found it.
fn looped(body: &[u8], unroll: usize) -> Vec<u8> {
    looped_after(&[], body, unroll)
}

/// `looped`, with `prefix` run once before the loop. `prefix` must leave the
/// stack empty.
fn looped_after(prefix: &[u8], body: &[u8], unroll: usize) -> Vec<u8> {
    let mut code = prefix.to_vec();
    // PUSH0 CALLDATALOAD; loop: JUMPDEST DUP1 ISZERO PUSH2 <end> JUMPI
    let loop_at = u8::try_from(code.len() + 2).expect("short prefix; qed");
    let end_at = code.len() + 6;
    code.extend_from_slice(&[0x5f, 0x35, 0x5b, 0x80, 0x15, 0x61, 0, 0, 0x57]);
    for _ in 0..unroll {
        code.extend_from_slice(body);
    }
    // PUSH1 1 SWAP1 SUB PUSH1 <loop> JUMP; end: JUMPDEST STOP
    code.extend_from_slice(&[0x60, 0x01, 0x90, 0x03, 0x60, loop_at, 0x56]);
    let end = code.len();
    code.extend_from_slice(&[0x5b, 0x00]);
    code[end_at..end_at + 2].copy_from_slice(&(end as u16).to_be_bytes());
    code
}

/// Input to the modexp precompile at `0x05`: a 1024-byte base, the exponent 1
/// and an odd 1024-byte modulus. The largest operands the precompile accepts
/// with the shortest exponent: almost all of the work is the fixed setup per
/// call, which its price has to cover.
fn modexp_input() -> Vec<u8> {
    let mut input = Vec::with_capacity(MODEXP_INPUT_LEN);
    for len in [1024u32, 1, 1024] {
        input.extend_from_slice(&U256::from(len).to_big_endian());
    }
    input.extend_from_slice(&[0xff; 1024]);
    input.push(0x01);
    let mut modulus = [0xff; 1024];
    modulus[0] = 0xfd;
    modulus[1023] = 0xfd;
    input.extend_from_slice(&modulus);
    input
}

/// The length of `modexp_input`: three length words and the operands.
const MODEXP_INPUT_LEN: usize = 96 + 1024 + 1 + 1024;

/// `PUSH2 <len> PUSH1 32 PUSH0 CALLDATACOPY`: copies the modexp input, which
/// follows the iteration count in calldata, to memory offset 0.
const MODEXP_PREFIX: &[u8] = &[
    0x61,
    (MODEXP_INPUT_LEN >> 8) as u8,
    MODEXP_INPUT_LEN as u8,
    0x60,
    0x20,
    0x5f,
    0x37,
];
/// `STATICCALL(GAS, 0x05, 0, <len>, 0x0880, 1024) POP`: one modexp call on the
/// input in memory, with the result written past it.
const MODEXP_CALL: &[u8] = &[
    0x61,
    0x04,
    0x00,
    0x61,
    0x08,
    0x80,
    0x61,
    (MODEXP_INPUT_LEN >> 8) as u8,
    MODEXP_INPUT_LEN as u8,
    0x5f,
    0x60,
    0x05,
    0x5a,
    0xfa,
    0x50,
];

/// Input to the ed25519 verifier: RFC 8032's first test vector. The signature is valid, so the
/// whole verification runs, and the message is empty, so the call buys the most work per gas.
fn ed25519_input() -> Vec<u8> {
    pallet_evm_precompile_ed25519_verifier::Ed25519VerifierPrecompileCall::<crate::Runtime>::verify {
        message: Vec::new().into(),
        signature: ED25519_SIGNATURE.to_vec().into(),
        public_key: H256(ED25519_PUBLIC_KEY),
    }
    .into()
}

const ED25519_PUBLIC_KEY: [u8; 32] =
    hex_literal::hex!("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
const ED25519_SIGNATURE: [u8; 64] = hex_literal::hex!(
    "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"
    "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
);

/// How many verifier calls one iteration of `ed25519_code` makes.
const ED25519_UNROLL: usize = 16;

/// Code that copies the verifier input, which follows the iteration count in calldata, to memory
/// and then calls the verifier on it in a loop.
fn ed25519_code() -> Vec<u8> {
    let len = u8::try_from(ed25519_input().len()).expect("short input; qed");
    // PUSH1 <len> PUSH1 32 PUSH0 CALLDATACOPY
    let prefix = [0x60, len, 0x60, 0x20, 0x5f, 0x37];
    // STATICCALL(GAS, 5050, 0, <len>, 0, 0) POP
    let call = [
        0x5f, 0x5f, 0x60, len, 0x5f, 0x61, 0x13, 0xba, 0x5a, 0xfa, 0x50,
    ];
    looped_after(&prefix, &call, ED25519_UNROLL)
}

fn transaction<T: Config>(
    nonce: u32,
    gas_limit: u64,
    to: H160,
    value: U256,
    input: Vec<u8>,
) -> Transaction {
    Transaction::Legacy(LegacyTransaction {
        nonce: nonce.into(),
        gas_price: <T as pallet_evm::Config>::FeeCalculator::min_gas_price().0,
        gas_limit: gas_limit.into(),
        action: TransactionAction::Call(to),
        value,
        input,
        signature: TransactionSignature::new(38, H256::repeat_byte(1), H256::repeat_byte(2))
            .expect("valid signature; qed"),
    })
}

fn deploy<T: Config>(code: Vec<u8>) {
    pallet_evm::Pallet::<T>::create_account(CONTRACT, code, None)
        .expect("installing contract code cannot fail; qed");
}

/// One transaction that runs the looped contract for `iterations` iterations.
fn call_looped<T: Config>(iterations: u32) {
    let input = U256::from(iterations).to_big_endian().to_vec();
    T::transact(
        SENDER,
        transaction::<T>(0, BLOCK_GAS_LIMIT, CONTRACT, U256::zero(), input),
    );
}

fn prepare<T: Config>() {
    frame_system::Pallet::<T>::set_block_number(BlockNumberFor::<T>::from(2u32));
    T::fund(SENDER);
}

fn finalize<T: Config>() {
    pallet_ethereum::Pallet::<T>::on_finalize(frame_system::Pallet::<T>::block_number());
}

/// Every transaction in the finalized block succeeded and the block stayed
/// within its gas limit. Returns the gas it used.
pub fn block_gas<T: Config>() -> u64 {
    let receipts = pallet_ethereum::CurrentReceipts::<T>::get().unwrap_or_default();
    assert!(!receipts.is_empty(), "the block holds no transactions");
    let mut used = U256::zero();
    for receipt in &receipts {
        let Receipt::Legacy(data) = receipt else {
            panic!("only legacy transactions are benchmarked")
        };
        assert_eq!(data.status_code, 1, "a benchmarked transaction failed");
        used = data.used_gas;
    }
    let used = used.as_u64();
    assert!(
        used <= BLOCK_GAS_LIMIT,
        "{used} gas is over the block gas limit"
    );
    used
}

/// Sets `k` storage slots of `CONTRACT`, keyed `1..=k`, to a value
/// `SSTORE_CHANGE` never writes.
fn create_storage<T: Config>(k: u32) {
    for i in 1..=k {
        pallet_evm::AccountStorages::<T>::insert(
            CONTRACT,
            H256::from_low_u64_be(i as u64),
            H256::repeat_byte(0xff),
        );
    }
}

/// Sets up and runs a block of the named shape at size `x`, without
/// finalizing it. Shared with the tests, which measure each shape's gas.
pub mod shapes {
    use super::*;

    /// The largest size of each shape, shared by its benchmark range and the
    /// per-gas test so the two cannot drift apart.
    pub const TRANSFERS_MAX: u32 = 3_571;
    pub const LOG0_MAX: u32 = 3_000;
    pub const LOG4_MAX: u32 = 2_400;
    pub const SSTORE_NEW_MAX: u32 = 3_300;
    pub const SSTORE_CHANGE_MAX: u32 = 14_400;
    pub const CALLDATA_MAX_KIB: u32 = 5_000;
    pub const MODEXP_MAX: u32 = 150;
    /// Not a full block: the cost is linear, and native debug builds verify slowly.
    pub const ED25519_MAX: u32 = 100;

    /// `n` plain value transfers, each from its own sender to a new account.
    /// 75M gas / 21k gas caps a block at 3571.
    pub fn transfers_setup<T: Config>(n: u32) -> Vec<H160> {
        prepare::<T>();
        (0..n)
            .map(|i| {
                let sender = H160::from_low_u64_be(0x1_0000_0000 + i as u64);
                T::fund(sender);
                sender
            })
            .collect()
    }

    pub fn transfers_run<T: Config>(senders: Vec<H160>) {
        for (i, sender) in senders.into_iter().enumerate() {
            let to = H160::from_low_u64_be(0x2_0000_0000 + i as u64);
            T::transact(
                sender,
                transaction::<T>(0, 21_000, to, U256::one(), Vec::new()),
            );
        }
    }

    pub fn log0_setup<T: Config>() {
        prepare::<T>();
        deploy::<T>(looped(LOG0, LOG0_UNROLL));
    }

    pub fn log4_setup<T: Config>() {
        prepare::<T>();
        deploy::<T>(looped(LOG4, LOG4_UNROLL));
    }

    pub fn sstore_new_setup<T: Config>() {
        prepare::<T>();
        deploy::<T>(looped(SSTORE_NEW, 1));
    }

    pub fn sstore_change_setup<T: Config>(k: u32) {
        prepare::<T>();
        deploy::<T>(looped(SSTORE_CHANGE, 1));
        create_storage::<T>(k);
    }

    pub fn run_looped<T: Config>(iterations: u32) {
        call_looped::<T>(iterations);
    }

    pub fn modexp_setup<T: Config>() {
        prepare::<T>();
        deploy::<T>(looped_after(MODEXP_PREFIX, MODEXP_CALL, 1));
    }

    /// One transaction making `i` modexp calls on `modexp_input`.
    pub fn modexp_run<T: Config>(i: u32) {
        let mut input = U256::from(i).to_big_endian().to_vec();
        input.extend_from_slice(&modexp_input());
        T::transact(
            SENDER,
            transaction::<T>(0, BLOCK_GAS_LIMIT, CONTRACT, U256::zero(), input),
        );
    }

    pub fn ed25519_setup<T: Config>() {
        prepare::<T>();
        deploy::<T>(ed25519_code());
    }

    /// One transaction making `i * ED25519_UNROLL` verifier calls on `ed25519_input`.
    pub fn ed25519_run<T: Config>(i: u32) {
        let mut input = U256::from(i).to_big_endian().to_vec();
        input.extend_from_slice(&ed25519_input());
        T::transact(
            SENDER,
            transaction::<T>(0, BLOCK_GAS_LIMIT, CONTRACT, U256::zero(), input),
        );
    }

    pub fn calldata_setup<T: Config>() {
        prepare::<T>();
    }

    /// One transfer carrying `s` KiB of zero calldata, the cheapest bytes to
    /// buy under the EIP-7623 floor of 10 gas each.
    pub fn calldata_run<T: Config>(s: u32) {
        T::transact(
            SENDER,
            transaction::<T>(
                0,
                BLOCK_GAS_LIMIT,
                H160::repeat_byte(0xdd),
                U256::zero(),
                vec![0; s as usize * KIB],
            ),
        );
    }
}

/// Blocks of calls to the BLS12-381 precompiles of EIP-2537, one kind of call
/// per shape. Ethereum's gas for them assumes a native implementation, so each
/// shape's time per gas is what tells whether `BLS_GAS_MULTIPLIER` covers the
/// wasm one. Change a multiplier and the `max` sizes below have to follow.
pub mod bls {
    use super::*;
    use pallet_evm::Runner;

    const MAP_FP_TO_G1: u8 = 0x10;
    const MAP_FP2_TO_G2: u8 = 0x11;
    /// Makes the calls that build the inputs, so `SENDER`'s nonce stays at 0.
    const BUILDER: H160 = H160::repeat_byte(0xbb);

    /// What every call in a block is given. The numbers are pairs per call.
    #[derive(Clone, Copy)]
    pub enum Call {
        G1Add,
        G1Msm(u32),
        G2Add,
        G2Msm(u32),
        Pairing(u32),
        MapFpToG1,
        MapFp2ToG2,
    }

    /// A block shape: `unroll` calls per loop iteration, up to `max` iterations.
    ///
    /// `max` fills a block. Devnet and fast-runtime multiply the gas of these calls by more
    /// (see `BLS_GAS_MULTIPLIER`), so fewer of them fit there.
    pub struct Shape {
        pub call: Call,
        pub unroll: usize,
        pub max: u32,
    }

    pub const G1_ADD: Shape = shape(Call::G1Add, 1, 29_000, 5_000);
    pub const G1_MSM_1: Shape = shape(Call::G1Msm(1), 1, 484, 163);
    pub const G1_MSM_128: Shape = shape(Call::G1Msm(128), 1, 7, 2);
    pub const G2_ADD: Shape = shape(Call::G2Add, 1, 20_000, 3_100);
    pub const G2_MSM_1: Shape = shape(Call::G2Msm(1), 1, 256, 88);
    pub const G2_MSM_128: Shape = shape(Call::G2Msm(128), 1, 4, 1);
    pub const PAIRING_1: Shape = shape(Call::Pairing(1), 1, 82, 27);
    pub const PAIRING_16: Shape = shape(Call::Pairing(16), 1, 10, 3);
    pub const MAP_FP_TO_G1_SHAPE: Shape = shape(Call::MapFpToG1, 4, 262, 88);
    pub const MAP_FP2_TO_G2_SHAPE: Shape = shape(Call::MapFp2ToG2, 1, 244, 81);

    /// `max` in production, `small_max` in devnet and fast-runtime.
    const fn shape(call: Call, unroll: usize, max: u32, small_max: u32) -> Shape {
        let max = if cfg!(any(feature = "devnet", feature = "fast-runtime")) {
            small_max
        } else {
            max
        };
        Shape { call, unroll, max }
    }

    impl Call {
        fn address(self) -> u8 {
            match self {
                Call::G1Add => 0x0b,
                Call::G1Msm(_) => 0x0c,
                Call::G2Add => 0x0d,
                Call::G2Msm(_) => 0x0e,
                Call::Pairing(_) => 0x0f,
                Call::MapFpToG1 => MAP_FP_TO_G1,
                Call::MapFp2ToG2 => MAP_FP2_TO_G2,
            }
        }

        fn output_len(self) -> u16 {
            match self {
                Call::G1Add | Call::G1Msm(_) | Call::MapFpToG1 => 128,
                Call::G2Add | Call::G2Msm(_) | Call::MapFp2ToG2 => 256,
                Call::Pairing(_) => 32,
            }
        }

        /// The input every call gets: distinct points of the right subgroups
        /// and scalars with most bits set.
        fn input<T: Config>(self) -> Vec<u8> {
            let pairs = |k: u32, pair: &dyn Fn(u32) -> Vec<u8>| (0..k).flat_map(pair).collect();
            match self {
                Call::G1Add => [g1::<T>(0), g1::<T>(1)].concat(),
                Call::G2Add => [g2::<T>(0), g2::<T>(1)].concat(),
                Call::G1Msm(k) => pairs(k, &|i| [g1::<T>(i), scalar(i)].concat()),
                Call::G2Msm(k) => pairs(k, &|i| [g2::<T>(i), scalar(i)].concat()),
                Call::Pairing(k) => pairs(k, &|i| [g1::<T>(i), g2::<T>(i)].concat()),
                Call::MapFpToG1 => fp(0),
                Call::MapFp2ToG2 => [fp(0), fp(1)].concat(),
            }
        }
    }

    /// A field element that differs for every `i`.
    fn fp(i: u32) -> Vec<u8> {
        let mut element = vec![0; 64];
        element[60..].copy_from_slice(&(i + 1).to_be_bytes());
        element
    }

    fn scalar(i: u32) -> Vec<u8> {
        let mut scalar = vec![0xff; 32];
        scalar[28..].copy_from_slice(&i.to_be_bytes());
        scalar
    }

    fn g1<T: Config>(i: u32) -> Vec<u8> {
        output::<T>(MAP_FP_TO_G1, fp(i))
    }

    fn g2<T: Config>(i: u32) -> Vec<u8> {
        output::<T>(MAP_FP2_TO_G2, [fp(i), fp(i + 1_000)].concat())
    }

    /// What the precompile at `address` returns for `input`.
    fn output<T: Config>(address: u8, input: Vec<u8>) -> Vec<u8> {
        let info = <T as pallet_evm::Config>::Runner::call(
            BUILDER,
            H160::from_low_u64_be(address.into()),
            input,
            U256::zero(),
            1_000_000,
            None,
            None,
            None,
            Vec::new(),
            Vec::new(),
            false,
            false,
            None,
            None,
            <T as pallet_evm::Config>::config(),
        )
        .unwrap_or_else(|_| panic!("building a benchmark input failed"));
        assert!(info.exit_reason.is_succeed(), "a map precompile failed");
        info.value
    }

    /// Code that copies the input, which follows the iteration count in
    /// calldata, to memory once, then calls the precompile on it in a loop.
    fn code(shape: &Shape, input_len: usize) -> Vec<u8> {
        let [len_high, len_low] = u16::try_from(input_len)
            .expect("inputs are shorter than 64 KiB; qed")
            .to_be_bytes();
        let [out_high, out_low] = shape.call.output_len().to_be_bytes();
        // PUSH2 <len> PUSH1 32 PUSH0 CALLDATACOPY
        let prefix = [0x61, len_high, len_low, 0x60, 0x20, 0x5f, 0x37];
        // STATICCALL(GAS, <address>, 0, <len>, <len>, <output len>) POP
        let call = [
            0x61,
            out_high,
            out_low,
            0x61,
            len_high,
            len_low,
            0x61,
            len_high,
            len_low,
            0x5f,
            0x60,
            shape.call.address(),
            0x5a,
            0xfa,
            0x50,
        ];
        looped_after(&prefix, &call, shape.unroll)
    }

    /// Installs the shape's contract and returns the input its calls take.
    pub fn setup<T: Config>(shape: &Shape) -> Vec<u8> {
        prepare::<T>();
        let input = shape.call.input::<T>();
        deploy::<T>(code(shape, input.len()));
        input
    }

    /// One transaction running `i` iterations of the shape's calls on `input`.
    pub fn run<T: Config>(i: u32, input: Vec<u8>) {
        let mut data = U256::from(i).to_big_endian().to_vec();
        data.extend_from_slice(&input);
        T::transact(
            SENDER,
            transaction::<T>(0, BLOCK_GAS_LIMIT, CONTRACT, U256::zero(), data),
        );
    }
}

#[cfg(test)]
pub fn new_test_ext() -> sp_io::TestExternalities {
    use sp_runtime::BuildStorage;

    frame_system::GenesisConfig::<crate::Runtime>::default()
        .build_storage()
        .expect("frame_system genesis builds; qed")
        .into()
}

#[cfg(feature = "runtime-benchmarks")]
#[frame_benchmarking::v2::benchmarks]
mod benchmarks {
    use super::shapes::*;
    use super::*;
    use frame_benchmarking::v2::*;

    /// `n` value transfers. 75M gas / 21k caps a block at 3571.
    #[benchmark]
    fn evm_block_transfers(n: Linear<1, TRANSFERS_MAX>) {
        let senders = transfers_setup::<T>(n);

        #[block]
        {
            transfers_run::<T>(senders);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `i` iterations of 64 LOG0s, ~24.3k gas each, so 3000 is ~73M gas.
    #[benchmark]
    fn evm_block_log0(i: Linear<1, LOG0_MAX>) {
        log0_setup::<T>();

        #[block]
        {
            run_looped::<T>(i);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `i` iterations of 16 LOG4s, ~30.2k gas each, so 2400 is ~73M gas.
    #[benchmark]
    fn evm_block_log4(i: Linear<1, LOG4_MAX>) {
        log4_setup::<T>();

        #[block]
        {
            run_looped::<T>(i);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `i` new storage slots, ~22.1k gas each, so 3300 is ~73M gas.
    #[benchmark]
    fn evm_block_sstore_new(i: Linear<1, SSTORE_NEW_MAX>) {
        sstore_new_setup::<T>();

        #[block]
        {
            run_looped::<T>(i);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `i` changed existing storage slots, ~5k gas each, so 14400 is ~73M gas.
    /// Every changed slot is a dirty key for the intermediate state root.
    #[benchmark]
    fn evm_block_sstore_change(i: Linear<1, SSTORE_CHANGE_MAX>) {
        sstore_change_setup::<T>(i);

        #[block]
        {
            run_looped::<T>(i);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `s` KiB of zero calldata in one transaction. The 5 MiB block length caps
    /// it below 5120 KiB, well before the gas limit does.
    #[benchmark]
    fn evm_block_calldata(s: Linear<1, CALLDATA_MAX_KIB>) {
        calldata_setup::<T>();

        #[block]
        {
            calldata_run::<T>(s);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `i` modexp calls at ~492k gas each, so 150 is ~74M gas.
    #[benchmark]
    fn evm_block_modexp(i: Linear<1, MODEXP_MAX>) {
        modexp_setup::<T>();

        #[block]
        {
            modexp_run::<T>(i);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    /// `i` iterations of 16 ed25519 verifications, ~127k gas each, so 100 is ~13M gas.
    #[benchmark]
    fn evm_block_ed25519(i: Linear<1, ED25519_MAX>) {
        ed25519_setup::<T>();

        #[block]
        {
            ed25519_run::<T>(i);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_g1_add(i: Linear<1, { bls::G1_ADD.max }>) {
        let input = bls::setup::<T>(&bls::G1_ADD);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_g1_msm_1(i: Linear<1, { bls::G1_MSM_1.max }>) {
        let input = bls::setup::<T>(&bls::G1_MSM_1);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_g1_msm_128(i: Linear<1, { bls::G1_MSM_128.max }>) {
        let input = bls::setup::<T>(&bls::G1_MSM_128);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_g2_add(i: Linear<1, { bls::G2_ADD.max }>) {
        let input = bls::setup::<T>(&bls::G2_ADD);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_g2_msm_1(i: Linear<1, { bls::G2_MSM_1.max }>) {
        let input = bls::setup::<T>(&bls::G2_MSM_1);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_g2_msm_128(i: Linear<1, { bls::G2_MSM_128.max }>) {
        let input = bls::setup::<T>(&bls::G2_MSM_128);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_pairing_1(i: Linear<1, { bls::PAIRING_1.max }>) {
        let input = bls::setup::<T>(&bls::PAIRING_1);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_pairing_16(i: Linear<1, { bls::PAIRING_16.max }>) {
        let input = bls::setup::<T>(&bls::PAIRING_16);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_map_fp_to_g1(i: Linear<1, { bls::MAP_FP_TO_G1_SHAPE.max }>) {
        let input = bls::setup::<T>(&bls::MAP_FP_TO_G1_SHAPE);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    #[benchmark]
    fn evm_block_bls_map_fp2_to_g2(i: Linear<1, { bls::MAP_FP2_TO_G2_SHAPE.max }>) {
        let input = bls::setup::<T>(&bls::MAP_FP2_TO_G2_SHAPE);

        #[block]
        {
            bls::run::<T>(i, input);
            finalize::<T>();
        }

        block_gas::<T>();
    }

    impl_benchmark_test_suite!(
        Pallet,
        crate::evm_block_benchmarking::new_test_ext(),
        crate::Runtime
    );
}

/// For the EVM's own shapes only production pricing is checked. Devnet and
/// fast-runtime fit 75M gas into a third of the weight, which underprices EVM
/// execution itself; with nothing of value at stake there, that is accepted,
/// and that test is not built. The BLS12-381 precompiles are priced per profile
/// (see `BLS_GAS_MULTIPLIER`), so theirs is built in every one.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Runtime;
    use frame_support::weights::Weight;

    type W = crate::weights::evm_block::WeightInfo<Runtime>;

    /// Checks that a shape, benchmarked at `weight`, costs no more ref_time per
    /// gas than `WeightPerGas` charges: both for each further unit of it and
    /// for a block full of it.
    fn check(shape: &str, max: u32, gas: &dyn Fn(u32) -> u64, weight: fn(u32) -> Weight) {
        let per_gas = crate::WeightPerGas::get().ref_time();
        let (gas_low, gas_high) = (gas(1), gas(max));
        let (low, high) = (weight(1).ref_time(), weight(max).ref_time());

        let full = high / gas_high;
        // A shape that fits a block only once has no further unit to price.
        let marginal = if max > 1 {
            (high - low) / (gas_high - gas_low)
        } else {
            full
        };
        println!("{shape}: {marginal} marginal, {full} full block, {per_gas} charged ref_time/gas");
        assert!(
            marginal <= per_gas && full <= per_gas,
            "{shape} costs more ref_time per gas than WeightPerGas charges"
        );
    }

    /// Gas each shape uses at size `x`, in a fresh block.
    fn shape_gas(shape: &str, x: u32) -> u64 {
        use super::shapes::*;
        new_test_ext().execute_with(|| {
            match shape {
                "transfers" => transfers_run::<Runtime>(transfers_setup::<Runtime>(x)),
                "log0" => {
                    log0_setup::<Runtime>();
                    run_looped::<Runtime>(x)
                }
                "log4" => {
                    log4_setup::<Runtime>();
                    run_looped::<Runtime>(x)
                }
                "sstore_new" => {
                    sstore_new_setup::<Runtime>();
                    run_looped::<Runtime>(x)
                }
                "sstore_change" => {
                    sstore_change_setup::<Runtime>(x);
                    run_looped::<Runtime>(x)
                }
                "calldata" => {
                    calldata_setup::<Runtime>();
                    calldata_run::<Runtime>(x)
                }
                "modexp" => {
                    modexp_setup::<Runtime>();
                    modexp_run::<Runtime>(x)
                }
                "ed25519" => {
                    ed25519_setup::<Runtime>();
                    ed25519_run::<Runtime>(x)
                }
                _ => unreachable!(),
            }
            finalize::<Runtime>();
            block_gas::<Runtime>()
        })
    }

    /// The verifier shape measures a successful verification, not an early exit.
    #[test]
    fn ed25519_shape_verifies_a_valid_signature() {
        assert!(sp_io::crypto::ed25519_verify(
            &sp_core::ed25519::Signature::from_raw(ED25519_SIGNATURE),
            &[],
            &sp_core::ed25519::Public::from_raw(ED25519_PUBLIC_KEY),
        ));
        // A failing call would burn all the gas it is given instead.
        let per_call = (shape_gas("ed25519", 2) - shape_gas("ed25519", 1)) / ED25519_UNROLL as u64;
        assert!(per_call < 10_000, "{per_call} gas per verifier call");
    }

    /// Every benchmarked block shape costs less ref_time, executing and
    /// finalizing, than the weight its gas is charged. `on_initialize` reserves
    /// only the fixed part of `on_finalize`, so this is what keeps the rest of
    /// it inside the block's normal budget.
    #[cfg(not(any(feature = "devnet", feature = "fast-runtime")))]
    #[test]
    fn per_gas_charge_covers_execution_and_finalize() {
        use super::shapes::*;
        /// A block shape, its largest size and its benchmarked weight function.
        type Shape = (&'static str, u32, fn(u32) -> Weight);

        let shapes: [Shape; 8] = [
            ("transfers", TRANSFERS_MAX, W::evm_block_transfers),
            ("log0", LOG0_MAX, W::evm_block_log0),
            ("log4", LOG4_MAX, W::evm_block_log4),
            ("sstore_new", SSTORE_NEW_MAX, W::evm_block_sstore_new),
            (
                "sstore_change",
                SSTORE_CHANGE_MAX,
                W::evm_block_sstore_change,
            ),
            ("calldata", CALLDATA_MAX_KIB, W::evm_block_calldata),
            ("modexp", MODEXP_MAX, W::evm_block_modexp),
            ("ed25519", ED25519_MAX, W::evm_block_ed25519),
        ];
        for (shape, max, weight) in shapes {
            check(shape, max, &|x| shape_gas(shape, x), weight);
        }
    }

    /// The same for blocks of BLS12-381 precompile calls, in every profile: the
    /// multipliers on their gas differ between profiles, as `WeightPerGas` does.
    #[test]
    fn per_gas_charge_covers_the_bls12_381_precompiles() {
        /// A block of BLS12-381 precompile calls and its benchmarked weight function.
        type BlsShape = (&'static str, &'static bls::Shape, fn(u32) -> Weight);

        let bls_shapes: [BlsShape; 10] = [
            ("bls_g1_add", &bls::G1_ADD, W::evm_block_bls_g1_add),
            ("bls_g1_msm_1", &bls::G1_MSM_1, W::evm_block_bls_g1_msm_1),
            (
                "bls_g1_msm_128",
                &bls::G1_MSM_128,
                W::evm_block_bls_g1_msm_128,
            ),
            ("bls_g2_add", &bls::G2_ADD, W::evm_block_bls_g2_add),
            ("bls_g2_msm_1", &bls::G2_MSM_1, W::evm_block_bls_g2_msm_1),
            (
                "bls_g2_msm_128",
                &bls::G2_MSM_128,
                W::evm_block_bls_g2_msm_128,
            ),
            ("bls_pairing_1", &bls::PAIRING_1, W::evm_block_bls_pairing_1),
            (
                "bls_pairing_16",
                &bls::PAIRING_16,
                W::evm_block_bls_pairing_16,
            ),
            (
                "bls_map_fp_to_g1",
                &bls::MAP_FP_TO_G1_SHAPE,
                W::evm_block_bls_map_fp_to_g1,
            ),
            (
                "bls_map_fp2_to_g2",
                &bls::MAP_FP2_TO_G2_SHAPE,
                W::evm_block_bls_map_fp2_to_g2,
            ),
        ];
        for (name, shape, weight) in bls_shapes {
            let gas = |x: u32| {
                new_test_ext().execute_with(|| {
                    let input = bls::setup::<Runtime>(shape);
                    bls::run::<Runtime>(x, input);
                    finalize::<Runtime>();
                    block_gas::<Runtime>()
                })
            };
            check(name, shape.max, &gas, weight);
        }
    }
}
