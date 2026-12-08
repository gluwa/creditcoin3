/**
 * Runtime upgrade under live attestors, used by the `attestor-runtime-upgrade`
 * CI workflow.
 *
 * Long-running attestors cache the runtime version and metadata they connected
 * with. After a `setCode` they have to pick up the new `spec_version`, or every
 * `commit_attestation` they sign is rejected by the pool as a bad signature
 * (`CheckSpecVersion` is part of the signed payload) and attestation stops
 * until the attestors are restarted. This happened on cc3-devnet on
 * 2026-12-07.
 *
 *   run --node-url <ws> --wasm <path> [--sudo-uri //Alice] [--chain-key 2]
 *       [--before 2] [--after 3] [--timeout-min 20]
 *
 *     1. waits for `--before` BlockAttested events for the chain key, so the
 *        attestor set is known to be live before the upgrade;
 *     2. sets the code to `--wasm` through sudo and checks that the chain's
 *        spec_version went up;
 *     3. waits for `--after` BlockAttested events in blocks after the one that
 *        set the code. Attestations signed for the old runtime cannot be valid
 *        in those blocks, so each one proves an attestor signed for the new
 *        runtime.
 *
 *     Each wait is bounded by `--timeout-min`. With fast-runtime and Anvil at
 *     6 s blocks the attestation interval is ~60 s.
 */
import * as fs from 'fs';
import { Command } from 'commander';
import { ApiPromise, BN, newApi } from '../lib';
import { initKeyringPair } from '../lib/account/keyring';
import { u8aToHex } from '../lib/common';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Finalized blocks, in order, from `fromBlock` (inclusive) onwards. */
async function* finalizedBlocks(api: ApiPromise, fromBlock: number, deadline: number) {
    let next = fromBlock;
    while (Date.now() < deadline) {
        const head = await api.rpc.chain.getFinalizedHead();
        const finalized = (await api.rpc.chain.getHeader(head)).number.toNumber();
        while (next <= finalized) {
            const hash = await api.rpc.chain.getBlockHash(next);
            yield { height: next, hash };
            next += 1;
        }
        await sleep(2_000);
    }
}

async function bestFinalizedNumber(api: ApiPromise): Promise<number> {
    const head = await api.rpc.chain.getFinalizedHead();
    return (await api.rpc.chain.getHeader(head)).number.toNumber();
}

/**
 * Waits until `count` BlockAttested events for `chainKey` appear in finalized blocks numbered
 * `fromBlock` or later. Returns the attested source-chain header numbers.
 */
async function waitForAttestations(
    api: ApiPromise,
    chainKey: number,
    fromBlock: number,
    count: number,
    timeoutMin: number,
    label: string,
): Promise<number[]> {
    const deadline = Date.now() + timeoutMin * 60_000;
    const attested: number[] = [];
    for await (const block of finalizedBlocks(api, fromBlock, deadline)) {
        const events = await (await api.at(block.hash)).query.system.events();
        for (const { event } of events) {
            if (event.section !== 'attestation' || event.method !== 'BlockAttested') continue;
            const [key, header] = event.data as unknown as [BN, BN];
            if (key.toNumber() !== chainKey) continue;
            attested.push(header.toNumber());
            console.log(
                `INFO: ${label}: attestation ${attested.length}/${count} ` +
                    `(source block ${header.toString()}, in CC3 block ${block.height})`,
            );
        }
        if (attested.length >= count) return attested;
    }
    throw new Error(
        `${label}: only ${attested.length}/${count} attestation(s) for chain key ${chainKey} ` +
            `after CC3 block ${fromBlock} within ${timeoutMin} min`,
    );
}

/** Sets the code through sudo and returns the number of the block that set it. */
async function setCode(api: ApiPromise, wasmPath: string, sudoUri: string): Promise<number> {
    const sudo = initKeyringPair(sudoUri);
    const code = u8aToHex(fs.readFileSync(wasmPath));
    // setCode declares the whole block's weight; sudo_unchecked_weight is the usual way to
    // dispatch it from sudo (as in runtimeUpgrade.ts).
    const tx = api.tx.sudo.sudoUncheckedWeight(api.tx.system.setCode(code), {
        refTime: new BN(1),
        proofSize: new BN(0),
    });

    const inBlock = await new Promise<string>((resolve, reject) => {
        let unsub: (() => void) | undefined;
        tx.signAndSend(sudo, ({ status, dispatchError, events }) => {
            if (dispatchError) {
                unsub?.();
                reject(new Error(`sudo setCode failed: ${dispatchError.toString()}`));
                return;
            }
            if (!status.isInBlock) return;
            for (const { event } of events) {
                if (api.events.sudo.Sudid.is(event) && event.data.sudoResult.isErr) {
                    unsub?.();
                    reject(new Error(`setCode failed inside sudo: ${event.data.sudoResult.asErr.toString()}`));
                    return;
                }
            }
            if (!events.some(({ event }) => api.events.system.CodeUpdated.is(event))) {
                unsub?.();
                reject(new Error('setCode was included without a CodeUpdated event'));
                return;
            }
            unsub?.();
            resolve(status.asInBlock.toHex());
        })
            .then((u) => {
                unsub = u;
            })
            .catch(reject);
    });
    return (await api.rpc.chain.getHeader(inBlock)).number.toNumber();
}

async function run(opts: {
    nodeUrl: string;
    wasm: string;
    sudoUri: string;
    chainKey: string;
    before: string;
    after: string;
    timeoutMin: string;
}): Promise<void> {
    const chainKey = Number(opts.chainKey);
    const timeoutMin = Number(opts.timeoutMin);
    const { api } = await newApi(opts.nodeUrl);
    try {
        await waitForAttestations(
            api,
            chainKey,
            await bestFinalizedNumber(api),
            Number(opts.before),
            timeoutMin,
            'before upgrade',
        );

        const specBefore = (await api.rpc.state.getRuntimeVersion()).specVersion.toNumber();
        console.log(`INFO: setting code to ${opts.wasm} (current spec_version ${specBefore})`);
        const upgradeBlock = await setCode(api, opts.wasm, opts.sudoUri);
        console.log(`INFO: code set in block ${upgradeBlock}`);

        // The new code runs from the next block on.
        const nextHash = await (async () => {
            const deadline = Date.now() + 5 * 60_000;
            for await (const block of finalizedBlocks(api, upgradeBlock + 1, deadline)) return block.hash;
            throw new Error(`block ${upgradeBlock + 1} was not finalized within 5 min of the upgrade`);
        })();
        const specAfter = (await api.rpc.state.getRuntimeVersion(nextHash)).specVersion.toNumber();
        if (specAfter <= specBefore) {
            throw new Error(`spec_version did not go up: ${specBefore} -> ${specAfter}`);
        }
        console.log(`OK: spec_version ${specBefore} -> ${specAfter} from block ${upgradeBlock + 1}`);
        fs.writeFileSync('upgrade-block.txt', `${upgradeBlock}\n`);

        await waitForAttestations(api, chainKey, upgradeBlock + 1, Number(opts.after), timeoutMin, 'after upgrade');
        console.log(`OK: attestors kept attesting on spec_version ${specAfter}`);
    } finally {
        await api.disconnect();
    }
}

async function main(): Promise<void> {
    const program = new Command();
    program
        .command('run')
        .description('Upgrade the runtime under live attestors and check that attestation continues')
        .requiredOption('--node-url <ws>', 'CC3 node WS url')
        .requiredOption('--wasm <path>', 'Runtime wasm with a higher spec_version')
        .option('--sudo-uri <uri>', 'Sudo account SURI', '//Alice')
        .option('--chain-key <n>', 'Source chain key', '2')
        .option('--before <n>', 'Attestations to see before upgrading', '2')
        .option('--after <n>', 'Attestations required after the upgrade', '3')
        .option('--timeout-min <n>', 'Max minutes for each wait', '20')
        .action(run);
    await program.parseAsync(process.argv);
}

main()
    .then(() => process.exit(0))
    .catch((err) => {
        console.error(err);
        process.exit(1);
    });
