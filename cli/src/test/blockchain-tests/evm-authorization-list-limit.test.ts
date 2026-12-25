import { ethers } from 'ethers';
import { WebSocketProvider } from '../webSocketProvider';

import { newApi, ApiPromise, KeyringPair } from '../../lib';
import { parseAmount } from '../../commands/options';
import { evmAddressToSubstrateAddress } from '../../lib/evm/address';
import { dispatchErrorName, sudoInBlock } from '../utils';

// An EIP-7702 authorization list longer than 255 entries must be rejected up front, before any
// per-entry work such as recovering signatures, at every entry point. Only the size is checked
// first, so the entries below carry junk signatures.
describe('EIP-7702 authorization list size limit', (): void => {
    let api: ApiPromise;
    let provider: WebSocketProvider;
    let root: KeyringPair;
    let chainId: number;
    // The EVM `source` of the requests. `EVM.call` is Root only, which may use any address.
    let source: string;

    // `MAX_AUTHORIZATION_LIST_SIZE` in frontier's primitives/evm.
    const MAX = 255;
    const JUNK = `0x${'11'.repeat(32)}`;

    // `eth_call` / `eth_estimateGas` request with `count` authorizations. Frontier's RPC takes
    // `chainId` as a number and `yParity` as a boolean.
    const rpcRequest = (count: number) => ({
        from: source,
        to: ethers.Wallet.createRandom().address,
        authorizationList: Array.from({ length: count }, () => ({
            chainId,
            address: ethers.Wallet.createRandom().address,
            nonce: '0x0',
            yParity: false,
            r: JUNK,
            s: JUNK,
        })),
    });

    // The JSON-RPC error a request with `count` authorizations fails with, or `null`. ethers wraps
    // these methods' errors as `CALL_EXCEPTION` and keeps the node's error under `info.error`.
    const rpcError = async (method: string, count: number): Promise<{ code?: number; message?: string } | null> => {
        try {
            await provider.send(method, [rpcRequest(count), 'latest']);
            return null;
        } catch (error: any) {
            return error.info?.error ?? error.error ?? { message: String(error.message ?? error) };
        }
    };

    // Dispatches `EVM.call` with `count` authorizations as Root, resolving once it's in a block
    // with the `section.Name` of its dispatch error, if any.
    const evmCall = async (count: number): Promise<string | null> => {
        const baseFee = BigInt((await api.query.baseFee.baseFeePerGas()).toString());
        const authorizations = Array.from({ length: count }, () => ({
            chainId,
            address: ethers.Wallet.createRandom().address,
            nonce: 0,
            // The field name comes from the runtime's `MalleableTransactionSignature`.
            // eslint-disable-next-line @typescript-eslint/naming-convention
            signature: { oddYParity: false, r: JUNK, s: JUNK },
        }));
        const { innerError } = await sudoInBlock(
            api,
            root,
            api.tx.evm.call(
                source,
                ethers.Wallet.createRandom().address,
                '0x',
                0,
                10_000_000n,
                baseFee * 2n,
                null,
                null,
                [],
                authorizations,
            ),
        );
        return dispatchErrorName(api, innerError);
    };

    beforeAll(async () => {
        ({ api } = await newApi((global as any).CREDITCOIN_API_URL));
        provider = new WebSocketProvider((global as any).CREDITCOIN_API_URL);
        root = (global as any).CREDITCOIN_CREATE_SIGNER('sudo');
        chainId = Number((await provider.getNetwork()).chainId);

        // Fund the account the EVM maps `source` to, for gas.
        source = ethers.Wallet.createRandom().address;
        const funding = await sudoInBlock(
            api,
            root,
            api.tx.balances.forceSetBalance(evmAddressToSubstrateAddress(source), parseAmount('100').toString()),
        );
        expect(dispatchErrorName(api, funding.innerError)).toBeNull();
    }, 60_000);

    afterAll(async () => {
        await api.disconnect();
        await provider.destroy();
    });

    test.each(['eth_call', 'eth_estimateGas'])(
        '%s rejects more than 255 authorizations',
        async (method) => {
            const error = await rpcError(method, MAX + 1);
            expect(error?.code).toEqual(-32602);
            expect(error?.message).toContain(`authorization list too large: ${MAX + 1} > ${MAX}`);

            // At the limit the size check passes; whatever happens next isn't this rejection.
            expect((await rpcError(method, MAX))?.message ?? '').not.toContain('authorization list too large');
        },
        60_000,
    );

    test('EVM.call rejects more than 255 authorizations', async () => {
        expect(await evmCall(MAX + 1)).toEqual('evm.AuthorizationListTooLarge');
        expect(await evmCall(MAX)).not.toEqual('evm.AuthorizationListTooLarge');
    }, 120_000);
});
