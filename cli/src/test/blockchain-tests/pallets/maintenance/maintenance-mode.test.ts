import type { ApiDecoration, SubmittableExtrinsic } from '@polkadot/api/types';
import type { SpRuntimeDispatchError } from '@polkadot/types/lookup';
import { ethers } from 'ethers';
import { WebSocketProvider } from '../../../webSocketProvider';

import { newApi, ApiPromise, KeyringPair } from '../../../../lib';
import { parseAmount } from '../../../../commands/options';
import { randomTestAccount } from '../../../integration-tests/helpers';
import { describeIf, dispatchErrorName, sudoInBlock, testIf } from '../../../utils';

// These tests halt user transactions network-wide. Only do that on a node we started ourselves,
// never on a shared network a global setup points at with a real sudo seed.
const IS_LOCAL_NODE = /^wss?:\/\/(127\.0\.0\.1|localhost)[:/]/.test((global as any).CREDITCOIN_API_URL ?? '');

describeIf((global as any).CREDITCOIN_HAS_SUDO, 'maintenance mode', (): void => {
    let api: ApiPromise;
    let provider: WebSocketProvider;
    let alith: ethers.Wallet;
    let root: KeyringPair;
    let user: KeyringPair;
    let operator: KeyringPair;

    // `TxPause` names a call by its (pallet, call) pair.
    const TRANSFER_KEEP_ALIVE: [string, string] = ['Balances', 'transfer_keep_alive'];

    // The block the last included transaction went into; `untilFinalized` waits for it.
    let lastIncluded = '';

    // Signs and sends `tx`, resolving with its dispatch error (null on success) once it is in a block.
    const inBlock = (tx: SubmittableExtrinsic<'promise'>, signer: KeyringPair): Promise<string | null> =>
        new Promise((resolve, reject) => {
            let unsubscribe: (() => void) | undefined;
            tx.signAndSend(signer, { nonce: -1 }, ({ dispatchError, status }) => {
                if (status.isInBlock || status.isFinalized) {
                    unsubscribe?.();
                    lastIncluded = (status.isInBlock ? status.asInBlock : status.asFinalized).toHex();
                    resolve(dispatchErrorName(api, (dispatchError as SpRuntimeDispatchError | undefined) ?? null));
                } else if (status.isDropped || status.isInvalid || status.isUsurped) {
                    unsubscribe?.();
                    reject(new Error(`extrinsic was not included: ${status.type}`));
                }
            })
                .then((unsub) => {
                    unsubscribe = unsub;
                })
                .catch((error) => reject(new Error(error)));
        });

    // A call the filter refuses is never included, so it is never charged. The pool refuses it at
    // submission, or, if the node's best block did not have the pause yet, drops it as invalid on
    // the next block.
    const expectRefused = (tx: SubmittableExtrinsic<'promise'>, signer: KeyringPair) =>
        expect(inBlock(tx, signer)).rejects.toThrow(/Transaction call is not expected|not included: Invalid/);

    const sudo = async (call: SubmittableExtrinsic<'promise'>) => {
        const { innerError, blockHash } = await sudoInBlock(api, root, call);
        lastIncluded = blockHash;
        expect(dispatchErrorName(api, innerError)).toBeNull();
    };

    const transfer = () => api.tx.balances.transferKeepAlive(randomTestAccount().address, parseAmount('1').toString());

    const sendEth = async () => {
        const latest = (await provider.getBlock('latest'))!;
        return alith.sendTransaction({
            to: ethers.Wallet.createRandom().address,
            value: 1n,
            gasLimit: 21_000n,
            maxFeePerGas: latest.baseFeePerGas! * 2n,
            maxPriorityFeePerGas: 0n,
        });
    };

    const safeModeEntered = async (at: ApiDecoration<'promise'> = api) =>
        (await at.query.safeMode.enteredUntil()).isSome;
    const transferPaused = async (at: ApiDecoration<'promise'> = api) =>
        (await at.query.txPause.pausedCalls(TRANSFER_KEEP_ALIVE)).isSome;

    // With several validators the block a change went into may sit on a fork, and the pool
    // validates the next transaction against the node's best block, which may not have it yet.
    // Every best block builds on the finalized one, so wait until the block holding the last
    // change is finalized, not merely until the finalized state looks right: a finalized head
    // that never saw a pause also reads as "not paused".
    const untilFinalized = async (what: string, holds: (at: ApiDecoration<'promise'>) => Promise<boolean>) => {
        const included = await api.rpc.chain.getHeader(lastIncluded);
        for (let i = 0; i < 120; i++) {
            const finalized = await api.rpc.chain.getFinalizedHead();
            const finalizedNumber = (await api.rpc.chain.getHeader(finalized)).number.toNumber();
            if (finalizedNumber >= included.number.toNumber()) {
                const canonical = (await api.rpc.chain.getBlockHash(included.number.toNumber())).toHex();
                if (canonical !== lastIncluded) {
                    throw new Error(`${what}: block ${lastIncluded} was not finalized, ${canonical} was`);
                }
                if (await holds(await api.at(finalized))) {
                    return;
                }
                throw new Error(`${what}: finalized, but the state does not show it`);
            }
            await new Promise((r) => setTimeout(r, 1_000));
        }
        throw new Error(`not finalized after 120 s: ${what}`);
    };
    const safeModeIs = (on: boolean) =>
        untilFinalized(`safe mode ${on ? 'on' : 'off'}`, async (at) => (await safeModeEntered(at)) === on);
    const transferPausedIs = (on: boolean) =>
        untilFinalized(`transfer ${on ? 'paused' : 'unpaused'}`, async (at) => (await transferPaused(at)) === on);

    // Lift whatever a failed test left behind, so it does not fail the tests after it too. A fork
    // can drop the lift before it is finalized, so check the state again and retry.
    const LIFT_ATTEMPTS = 3;
    const liftAll = async () => {
        for (let attempt = 1; ; attempt++) {
            try {
                if (await safeModeEntered()) {
                    await sudo(api.tx.safeMode.forceExit());
                    await safeModeIs(false);
                }
                if (await transferPaused()) {
                    await sudo(api.tx.txPause.unpause(TRANSFER_KEEP_ALIVE));
                    await transferPausedIs(false);
                }
                return;
            } catch (error) {
                if (attempt === LIFT_ATTEMPTS) {
                    throw error;
                }
                console.warn(`lifting maintenance mode failed (attempt ${attempt}), retrying: ${String(error)}`);
            }
        }
    };

    const isOperator = async () =>
        (await api.query.maintenanceOperators.members()).some((m) => m.toString() === operator.address);

    beforeAll(async () => {
        ({ api } = await newApi((global as any).CREDITCOIN_API_URL));
        provider = new WebSocketProvider((global as any).CREDITCOIN_API_URL);
        alith = new ethers.Wallet((global as any).CREDITCOIN_EVM_PRIVATE_KEY('alice'), provider);
        root = (global as any).CREDITCOIN_CREATE_SIGNER('sudo');
        user = randomTestAccount().keyring;
        operator = randomTestAccount().keyring;
        await sudo(
            api.tx.utility.batchAll(
                [user, operator].map((a) => api.tx.balances.forceSetBalance(a.address, parseAmount('100').toString())),
            ),
        );
    }, 120_000);

    // Each attempt can wait up to 120 s for finality per lift.
    beforeEach(liftAll, 800_000);

    afterAll(async () => {
        // If a test failed half way, lift the pause so later suites can still transact.
        try {
            await liftAll();
        } finally {
            if (await isOperator()) {
                await sudoInBlock(api, root, api.tx.maintenanceOperators.removeMember(operator.address));
            }
            await api.disconnect();
            await provider.destroy();
        }
    }, 860_000);

    testIf(
        IS_LOCAL_NODE,
        'tx-pause blocks one call until it is unpaused',
        async () => {
            await sudo(api.tx.txPause.pause(TRANSFER_KEEP_ALIVE));
            await transferPausedIs(true);

            await expectRefused(transfer(), user);
            // Other calls in the pallet still go through.
            const allowDeath = api.tx.balances.transferAllowDeath(
                randomTestAccount().address,
                parseAmount('1').toString(),
            );
            expect(await inBlock(allowDeath, user)).toBeNull();

            await sudo(api.tx.txPause.unpause(TRANSFER_KEEP_ALIVE));
            await transferPausedIs(false);
            expect(await inBlock(transfer(), user)).toBeNull();
        },
        480_000,
    );

    testIf(
        IS_LOCAL_NODE,
        'safe mode blocks substrate and EVM transactions until root exits it',
        async () => {
            await sudo(api.tx.safeMode.forceEnter());
            await safeModeIs(true);

            await expectRefused(transfer(), user);
            // EVM transactions are refused at submission rather than included for free.
            await expect(sendEth()).rejects.toThrow();
            // Blocks keep coming and sudo still works while safe mode is on.
            await sudo(api.tx.system.remark('maintenance'));

            await sudo(api.tx.safeMode.forceExit());
            await safeModeIs(false);

            expect(await inBlock(transfer(), user)).toBeNull();
            expect((await (await sendEth()).wait())!.status).toBe(1);
        },
        480_000,
    );

    testIf(
        IS_LOCAL_NODE,
        'a maintenance operator halts the network without sudo but only root lifts it',
        async () => {
            // Not on the list yet.
            expect(await inBlock(api.tx.safeMode.forceEnter(), operator)).toEqual('BadOrigin');

            await sudo(api.tx.maintenanceOperators.addMember(operator.address));
            expect(await isOperator()).toBe(true);

            expect(await inBlock(api.tx.safeMode.forceEnter(), operator)).toBeNull();
            await safeModeIs(true);
            await expectRefused(transfer(), user);
            // Other accounts still cannot lift it.
            expect(await inBlock(api.tx.safeMode.forceExit(), user)).toEqual('BadOrigin');
            // Only root ends safe mode early, so an operator cannot undo one root entered.
            expect(await inBlock(api.tx.safeMode.forceExit(), operator)).toEqual('BadOrigin');
            await sudo(api.tx.safeMode.forceExit());
            await safeModeIs(false);

            expect(await inBlock(api.tx.txPause.pause(TRANSFER_KEEP_ALIVE), operator)).toBeNull();
            await transferPausedIs(true);
            await expectRefused(transfer(), user);
            // Only root lifts a pause, too.
            expect(await inBlock(api.tx.txPause.unpause(TRANSFER_KEEP_ALIVE), operator)).toEqual('BadOrigin');
            await sudo(api.tx.txPause.unpause(TRANSFER_KEEP_ALIVE));
            await transferPausedIs(false);
            expect(await inBlock(transfer(), user)).toBeNull();

            await sudo(api.tx.maintenanceOperators.removeMember(operator.address));
            expect(await inBlock(api.tx.safeMode.forceEnter(), operator)).toEqual('BadOrigin');
        },
        480_000,
    );
});
