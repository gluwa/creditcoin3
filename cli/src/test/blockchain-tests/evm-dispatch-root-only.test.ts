import { SubmittableExtrinsic } from '@polkadot/api/types';
import { EventRecord, DispatchError } from '@polkadot/types/interfaces';
import { ethers } from 'ethers';

import { newApi, ApiPromise, KeyringPair } from '../../lib';
import { parseAmount } from '../../commands/options';
import { evmAddressToSubstrateAddress, substrateAddressToEvmAddress } from '../../lib/evm/address';
import { randomTestAccount, TestAccount } from '../integration-tests/helpers';
import { dispatchErrorName, sudoInBlock } from '../utils';

// `EVM.call`, `EVM.create` and `EVM.create2` are Root only: a signed account reaches the EVM only
// through an Ethereum transaction. A Substrate signer is refused even for its own truncated
// address, directly or wrapped in a batch. `EVM.withdraw` stays open to it.
describe('EVM dispatchables signed by Substrate accounts', (): void => {
    let api: ApiPromise;
    let root: KeyringPair;
    let caller: TestAccount;
    // An `All` proxy of `caller`.
    let delegate: TestAccount;
    // The first 20 bytes of `caller`: the address it may still withdraw from.
    let source: string;
    let baseFee: bigint;

    // The name of a dispatch error: `section.name` for a module error, the variant otherwise.
    const errorName = (error: DispatchError): string => {
        if (error.isModule) {
            const { section, name } = api.registry.findMetaError(error.asModule);
            return `${section}.${name}`;
        }
        return error.toString();
    };

    // Signs and sends `tx` as `signer`, resolving once it's in a block with the name of its
    // dispatch error, if any, and its events.
    const submit = (
        tx: SubmittableExtrinsic<'promise'>,
        signer: KeyringPair,
    ): Promise<{ error: string | null; events: EventRecord[] }> =>
        new Promise((resolve, reject) => {
            let unsubscribe: (() => void) | undefined;
            tx.signAndSend(signer, { nonce: -1 }, ({ dispatchError, events, status }) => {
                if (status.isInBlock || status.isFinalized) {
                    unsubscribe?.();
                    resolve({ error: dispatchError ? errorName(dispatchError) : null, events });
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

    // Signs and sends `tx` as `caller`, resolving with the name of its dispatch error, if any.
    const send = async (tx: SubmittableExtrinsic<'promise'>): Promise<string | null> =>
        (await submit(tx, caller.keyring)).error;

    const evmCall = () =>
        api.tx.evm.call(
            source,
            ethers.Wallet.createRandom().address,
            '0x',
            0,
            100_000n,
            baseFee * 2n,
            null,
            null,
            [],
            [],
        );
    const evmCreate = () => api.tx.evm.create(source, '0x00', 0, 200_000n, baseFee * 2n, null, null, [], []);
    const evmCreate2 = () =>
        api.tx.evm.create2(source, '0x00', ethers.ZeroHash, 0, 200_000n, baseFee * 2n, null, null, [], []);

    beforeAll(async () => {
        ({ api } = await newApi((global as any).CREDITCOIN_API_URL));
        root = (global as any).CREDITCOIN_CREATE_SIGNER('sudo');
        baseFee = BigInt((await api.query.baseFee.baseFeePerGas()).toString());

        // Fund all three accounts, so that a missing balance can't be what makes the calls fail.
        caller = randomTestAccount();
        delegate = randomTestAccount();
        source = substrateAddressToEvmAddress(caller.address);
        const funding = await sudoInBlock(
            api,
            root,
            api.tx.utility.batchAll([
                api.tx.balances.forceSetBalance(caller.address, parseAmount('100').toString()),
                api.tx.balances.forceSetBalance(delegate.address, parseAmount('100').toString()),
                api.tx.balances.forceSetBalance(evmAddressToSubstrateAddress(source), parseAmount('100').toString()),
            ]),
        );
        expect(dispatchErrorName(api, funding.innerError)).toBeNull();

        expect(await send(api.tx.proxy.addProxy(delegate.address, 'All', 0))).toBeNull();
    }, 120_000);

    afterAll(async () => {
        await api.disconnect();
    });

    test.each([
        ['EVM.call', evmCall],
        ['EVM.create', evmCreate],
        ['EVM.create2', evmCreate2],
    ])(
        '%s is refused',
        async (_name, build) => {
            expect(await send(build())).toEqual('BadOrigin');
        },
        60_000,
    );

    test('a batch cannot get around it', async () => {
        expect(await send(api.tx.utility.batchAll([evmCall()]))).toEqual('BadOrigin');
    }, 60_000);

    test('a proxy cannot get around it', async () => {
        // `proxy.proxy` itself succeeds; the proxied call's result is in `ProxyExecuted`.
        const { error, events } = await submit(api.tx.proxy.proxy(caller.address, null, evmCall()), delegate.keyring);
        expect(error).toBeNull();
        const executed = events.find(({ event }) => api.events.proxy.ProxyExecuted.is(event));
        expect(executed).toBeDefined();
        const result = (executed!.event as any).data.result;
        expect(result.isErr).toBe(true);
        expect(errorName(result.asErr)).toEqual('BadOrigin');
    }, 60_000);

    test('EVM.withdraw still works', async () => {
        expect(await send(api.tx.evm.withdraw(source, parseAmount('1').toString()))).toBeNull();
    }, 60_000);
});
