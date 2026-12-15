import { SubmittableExtrinsic } from '@polkadot/api/types';
import { createKeyMulti, encodeAddress, sortAddresses } from '@polkadot/util-crypto';

import { newApi, ApiPromise, KeyringPair } from '../../../../lib';
import type { EventRecord } from '../../../../lib';
import { parseAmount } from '../../../../commands/options';
import { randomTestAccount } from '../../../integration-tests/helpers';
import { describeIf, dispatchErrorName, sudoInBlock, testIf } from '../../../utils';

const THRESHOLD = 2;

// The sudo test hands the sudo key to throwaway keys. Only do that on a node we started ourselves,
// never on a shared network a global setup points at with a real sudo seed.
const IS_LOCAL_NODE = /^wss?:\/\/(127\.0\.0\.1|localhost)[:/]/.test((global as any).CREDITCOIN_API_URL ?? '');

// A 2-of-3 multisig built from fresh accounts. The sudo test hands it the sudo key and hands the
// key back before it ends; the suite runs in band, so no other test sees sudo moved.
describeIf((global as any).CREDITCOIN_HAS_SUDO, 'multisig', (): void => {
    let api: ApiPromise;
    let root: KeyringPair;
    let signers: KeyringPair[];
    let multisig: string;

    // `as_multi` wants the other signatories sorted by public key, which isn't the order of their
    // SS58 strings.
    const others = (who: KeyringPair) =>
        sortAddresses(
            signers.filter((s) => s.address !== who.address).map((s) => s.address),
            api.registry.chainSS58,
        );

    const eventsOf = (events: EventRecord[], section: string, method: string) =>
        events.filter(({ event }) => event.section === section && event.method === method).map(({ event }) => event);

    // Signs and sends `tx`, resolving with the block's events once it's in a block. Rejects when
    // the extrinsic itself fails; a failing inner call only shows in the events.
    const inBlock = (tx: SubmittableExtrinsic<'promise'>, signer: KeyringPair): Promise<EventRecord[]> =>
        new Promise((resolve, reject) => {
            let unsubscribe: (() => void) | undefined;
            tx.signAndSend(signer, { nonce: -1 }, ({ dispatchError, events, status }) => {
                if (dispatchError) {
                    unsubscribe?.();
                    reject(new Error(`extrinsic failed: ${dispatchError.toString()}`));
                } else if (status.isInBlock || status.isFinalized) {
                    unsubscribe?.();
                    resolve(events);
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

    // Executes `call` through the 2-of-3 multisig. If no operation for it is pending, signers[0]
    // opens one; a signer who hasn't approved yet then supplies the second approval, which reaches
    // the threshold. Resuming a pending operation matters when an earlier attempt stopped after the
    // first approval: opening it again would fail with `NoTimepoint`.
    // Resolves with the executing block's events.
    const twoOfThree = async (call: SubmittableExtrinsic<'promise'>): Promise<EventRecord[]> => {
        const { weight } = await call.paymentInfo(multisig);
        const pendingOp = () => api.query.multisig.multisigs(multisig, call.method.hash) as Promise<any>;

        let pending = await pendingOp();
        if (pending.isNone) {
            await inBlock(
                api.tx.multisig.asMulti(THRESHOLD, others(signers[0]), null, call.method, weight),
                signers[0],
            );
            pending = await pendingOp();
        }
        expect(pending.isSome).toBe(true);
        const { when, approvals } = pending.unwrap();

        const next = signers.find((s) => !approvals.some((a: any) => a.eq(s.address)));
        if (!next) throw new Error('every signer already approved the pending operation');
        return inBlock(api.tx.multisig.asMulti(THRESHOLD, others(next), when, call.method, weight), next);
    };

    const expectExecuted = (events: EventRecord[]) => {
        const [executed] = eventsOf(events, 'multisig', 'MultisigExecuted');
        expect(executed).toBeDefined();
        expect(executed.data[2].toString()).toEqual(multisig);
        expect((executed.data[4] as any).isOk).toBe(true);
    };

    const sudoKey = async () => (await api.query.sudo.key()).unwrapOr(null)?.toString() ?? null;

    beforeAll(async () => {
        ({ api } = await newApi((global as any).CREDITCOIN_API_URL));
        root = (global as any).CREDITCOIN_CREATE_SIGNER('sudo');

        signers = Array.from({ length: 3 }, () => randomTestAccount().keyring);
        multisig = encodeAddress(
            createKeyMulti(
                signers.map((s) => s.address),
                THRESHOLD,
            ),
            api.registry.chainSS58,
        );

        const funding = await sudoInBlock(
            api,
            root,
            api.tx.utility.batchAll(
                signers.map((s) => api.tx.balances.forceSetBalance(s.address, parseAmount('100').toString())),
            ),
        );
        expect(dispatchErrorName(api, funding.innerError)).toBeNull();
    }, 120_000);

    afterAll(async () => {
        // If the sudo test failed half way, give the key back so later suites still have sudo.
        try {
            if ((await sudoKey()) === multisig) {
                await twoOfThree(api.tx.sudo.setKey(root.address));
            }
        } finally {
            await api.disconnect();
        }
    }, 120_000);

    test('executes a call once two of three signers approve', async () => {
        const call = api.tx.system.remarkWithEvent(`multisig ${Date.now()}`);
        const { weight } = await call.paymentInfo(multisig);
        const [first, second] = signers;

        // One approval opens the operation, reserves the deposit and executes nothing.
        const opened = await inBlock(
            api.tx.multisig.asMulti(THRESHOLD, others(first), null, call.method, weight),
            first,
        );
        expect(eventsOf(opened, 'multisig', 'NewMultisig')).toHaveLength(1);
        expect(eventsOf(opened, 'system', 'Remarked')).toHaveLength(0);
        expect((await api.query.system.account(first.address)).data.reserved.toBigInt()).toBeGreaterThan(0n);

        const pending: any = await api.query.multisig.multisigs(multisig, call.method.hash);
        const executed = await inBlock(
            api.tx.multisig.asMulti(THRESHOLD, others(second), pending.unwrap().when, call.method, weight),
            second,
        );

        expectExecuted(executed);
        const [remarked] = eventsOf(executed, 'system', 'Remarked');
        expect(remarked.data[0].toString()).toEqual(multisig);
        // The deposit is returned once the operation executes.
        expect((await api.query.system.account(first.address)).data.reserved.toBigInt()).toEqual(0n);
    }, 120_000);

    testIf(
        IS_LOCAL_NODE,
        'dispatches sudo calls once it holds the sudo key',
        async () => {
            expect(await sudoKey()).toEqual(root.address);

            const handover = await sudoInBlock(api, root, api.tx.sudo.setKey(multisig));
            expect(dispatchErrorName(api, handover.innerError)).toBeNull();
            expect(await sudoKey()).toEqual(multisig);

            // The previous key alone can no longer use sudo.
            await expect(sudoInBlock(api, root, api.tx.system.remark('not sudo'))).rejects.toThrow(
                'sudo extrinsic failed',
            );

            const target = randomTestAccount().address;
            const amount = parseAmount('7').toString();
            const funded = await twoOfThree(api.tx.sudo.sudo(api.tx.balances.forceSetBalance(target, amount)));
            expectExecuted(funded);
            const [sudid] = eventsOf(funded, 'sudo', 'Sudid');
            expect((sudid.data[0] as any).isOk).toBe(true);
            expect((await api.query.system.account(target)).data.free.toString()).toEqual(amount);

            // Hand the key back through the multisig itself. signers[1] opens the operation first, so
            // twoOfThree has to resume it (as afterAll would after a half-finished handback) and
            // pick the signer that hasn't approved yet.
            const handback = api.tx.sudo.setKey(root.address);
            const { weight } = await handback.paymentInfo(multisig);
            await inBlock(
                api.tx.multisig.asMulti(THRESHOLD, others(signers[1]), null, handback.method, weight),
                signers[1],
            );
            expect(await sudoKey()).toEqual(multisig);
            expectExecuted(await twoOfThree(handback));
            expect(await sudoKey()).toEqual(root.address);
        },
        240_000,
    );
});
