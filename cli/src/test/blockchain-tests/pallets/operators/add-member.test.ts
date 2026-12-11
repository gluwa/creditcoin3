import { newApi, ApiPromise, KeyringPair } from '../../../../lib';
import { describeIf, extractFee, forElapsedBlocks } from '../../../utils';
import { randomFundedAccount } from '../../../integration-tests/helpers';

describeIf(process.env.SKIP_ON_PURPOSE === undefined, 'addMember', (): void => {
    let root: KeyringPair;
    let operator: KeyringPair;
    let api: ApiPromise;

    beforeAll(async () => {
        ({ api } = await newApi((global as any).CREDITCOIN_API_URL));

        root = (global as any).CREDITCOIN_CREATE_SIGNER('sudo');
        operator = (await randomFundedAccount(api, root)).keyring;

        const members = await api.query.operators.members();

        // todo: the operators pallet doesn't currently expose this as a constant
        expect(members.length).toBeLessThan(5);
        // note: using .toJSON() b/c when treated as an array the toContain() method
        // will fail even when the address is actually contained in result
        expect(members.toJSON()).not.toContain(operator.address);
    }, 60_000);

    afterAll(async () => {
        await api.tx.sudo
            .sudo(api.tx.operators.resetMembers([]))
            .signAndSend(root, { nonce: await api.rpc.system.accountNextIndex(root.address) });
        await forElapsedBlocks(api, { minBlocks: 1 });

        await api.disconnect();
    });

    test('should register a new member who can execute privileged extrinsic', async (): Promise<void> => {
        await api.tx.sudo
            .sudo(api.tx.operators.addMember(operator.address))
            .signAndSend(root, { nonce: await api.rpc.system.accountNextIndex(root.address) });
        await forElapsedBlocks(api, { minBlocks: 1 });

        // operator is registered
        const members = await api.query.operators.members();

        expect(members.length).toBeGreaterThanOrEqual(1);
        // note: using .toJSON() b/c when treated as an array the toContain() method
        // will fail even when the address is actually contained in result
        expect(members.toJSON()).toContain(operator.address);

        // unique integer to serve as chain id during testing
        const chainId = Date.now();

        // operator can exercise privileged extrinsic
        const nonce = await api.rpc.system.accountNextIndex(operator.address);
        return new Promise((resolve, reject): void => {
            const unsubscribe = api.tx.supportedChains
                .registerChain(
                    chainId,
                    `Test Chain ${chainId}`,
                    null,
                    null,
                    null,
                    null,
                    null,
                    null,
                    'V1',
                    null,
                    'OpenToAny',
                )
                .signAndSend(operator, { nonce }, async ({ dispatchError, events, status }) => {
                    // note: also checks for dispatch error(s)
                    await extractFee(resolve, reject, unsubscribe, api, dispatchError, events, status);
                })
                .catch((error) => reject(new Error(error)));
        }).then((fee) => {
            expect(fee).toBeGreaterThanOrEqual((global as any).CREDITCOIN_MINIMUM_TXN_FEE);
        });
    }, 60_000);
});
