import { readFileSync } from 'fs';
import { resolve } from 'path';
import { ethers } from 'ethers';
import { WebSocketProvider } from '../../webSocketProvider';

// The EIP-2537 test vectors the precompile crate's unit tests also run.
const VECTORS_DIR = resolve(__dirname, '../../../../../precompiles/bls12-381/testdata');

type Vector = { name: string; input: string; expected: string; gas: bigint };

// The files use capitalised keys: Name, Input, Expected, Gas (and ExpectedError in the fail- files).
const load = (file: string): Vector[] => {
    const entries = JSON.parse(readFileSync(resolve(VECTORS_DIR, file), 'utf8')) as Record<string, string | number>[];
    return entries.map((entry) => ({
        name: String(entry.Name),
        input: `0x${entry.Input}`,
        expected: String(entry.Expected ?? entry.ExpectedError),
        gas: BigInt(entry.Gas ?? 0),
    }));
};

// The addresses Ethereum assigned in Prague, and the least the runtime multiplies Ethereum's gas
// by: production's BLS_GAS_MULTIPLIER and BLS_ADD_GAS_MULTIPLIER, see runtime/src/precompiles.rs.
// Devnet and fast-runtime nodes multiply by more.
const PRECOMPILES = [
    { name: 'BLS12_G1ADD', address: 0x0b, gasMultiplier: 5n, vectors: 'add_G1_bls.json' },
    { name: 'BLS12_G1MSM', address: 0x0c, gasMultiplier: 12n, vectors: 'msm_G1_bls.json' },
    { name: 'BLS12_G2ADD', address: 0x0d, gasMultiplier: 5n, vectors: 'add_G2_bls.json' },
    { name: 'BLS12_G2MSM', address: 0x0e, gasMultiplier: 12n, vectors: 'msm_G2_bls.json' },
    { name: 'BLS12_PAIRING_CHECK', address: 0x0f, gasMultiplier: 12n, vectors: 'pairing_check_bls.json' },
    { name: 'BLS12_MAP_FP_TO_G1', address: 0x10, gasMultiplier: 12n, vectors: 'map_fp_to_G1_bls.json' },
    { name: 'BLS12_MAP_FP2_TO_G2', address: 0x11, gasMultiplier: 12n, vectors: 'map_fp2_to_G2_bls.json' },
];

// A base transaction, before calldata and the precompile's own charge.
const TRANSFER = 21_000n;

describe('Precompiles: BLS12-381 (EIP-2537)', (): void => {
    let provider: WebSocketProvider;

    beforeAll(() => {
        provider = new WebSocketProvider((global as any).CREDITCOIN_API_URL);
    });

    afterAll(async () => {
        await provider.destroy();
    });

    describe.each(PRECOMPILES)('$name', ({ address, gasMultiplier, vectors }): void => {
        const to = ethers.zeroPadValue(ethers.toBeHex(address), 20);

        test('returns the expected output for every valid vector', async () => {
            for (const { name, input, expected } of load(vectors)) {
                const output = await provider.call({ to, data: input });
                expect({ name, output }).toEqual({ name, output: `0x${expected}` });
            }
        });

        test('charges at least its gas cost', async () => {
            const [vector] = load(vectors);
            const gas = await provider.estimateGas({ to, data: vector.input });
            expect(gas).toBeGreaterThanOrEqual(TRANSFER + gasMultiplier * vector.gas);
        });

        test('fails on every invalid vector', async () => {
            for (const vector of load(`fail-${vectors}`)) {
                let output: string | undefined;
                try {
                    output = await provider.call({ to, data: vector.input });
                } catch {
                    continue;
                }
                throw new Error(`${vector.name}: expected "${vector.expected}", got ${output}`);
            }
        });
    });
});
