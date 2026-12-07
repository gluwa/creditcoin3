import { SubmittableExtrinsic } from '@polkadot/api/types';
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
    // The first 20 bytes of `caller`: the address it may still withdraw from.
    let source: string;
    let baseFee: bigint;

    // Signs and sends `tx` as `caller`, resolving once it's in a block with the name of its
    // dispatch error, if any.
    const send = (tx: SubmittableExtrinsic<'promise'>): Promise<string | null> =>
        new Promise((resolve, reject) => {
            let unsubscribe: (() => void) | undefined;
            tx.signAndSend(caller.keyring, { nonce: -1 }, ({ dispatchError, status }) => {
                if (status.isInBlock || status.isFinalized) {
                    unsubscribe?.();
                    if (!dispatchError) {
                        resolve(null);
                    } else if (dispatchError.isModule) {
                        const { section, name } = api.registry.findMetaError(dispatchError.asModule);
                        resolve(`${section}.${name}`);
                    } else {
                        resolve(dispatchError.toString());
                    }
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

        // Fund both accounts, so that a missing balance can't be what makes the calls fail.
        caller = randomTestAccount();
        source = substrateAddressToEvmAddress(caller.address);
        const funding = await sudoInBlock(
            api,
            root,
            api.tx.utility.batchAll([
                api.tx.balances.forceSetBalance(caller.address, parseAmount('100').toString()),
                api.tx.balances.forceSetBalance(evmAddressToSubstrateAddress(source), parseAmount('100').toString()),
            ]),
        );
        expect(dispatchErrorName(api, funding.innerError)).toBeNull();
    }, 60_000);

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

    test('EVM.withdraw still works', async () => {
        expect(await send(api.tx.evm.withdraw(source, parseAmount('1').toString()))).toBeNull();
    }, 60_000);
});
