import { newApi, ApiPromise, KeyringPair } from '../../lib';
import { getChainStatus } from '../../lib/chain/status';
import { forElapsedBlocks, randomIntBetween } from '../utils';
import { chainNow, graphQLQuery } from './common';

describe('handleEventPendingAttestationIntervalSet()', () => {
    let api: ApiPromise;
    let root: KeyringPair;
    let startingBlock: bigint;
    // unique integer to serve as chain id during testing
    const newChainId = Date.now();
    const newChainName = `Test Chain ${newChainId}`;
    const newInterval = BigInt(randomIntBetween(10, 100));
    const encoding = 'V1';
    let newChainKey = 0n;

    beforeAll(async () => {
        ({ api } = await newApi((global as any).CREDITCOIN_API_URL));
        root = (global as any).CREDITCOIN_CREATE_SIGNER('sudo');

        await api.tx.sudo
            .sudo(
                api.tx.supportedChains.registerChain(
                    newChainId,
                    newChainName,
                    null,
                    null,
                    null,
                    null,
                    null,
                    null,
                    encoding,
                    null,
                    'OpenToAny',
                ),
            )
            .signAndSend(root, { nonce: await api.rpc.system.accountNextIndex(root.address) });
        await forElapsedBlocks(api, { minBlocks: 1 });

        // will fail if the query returns None
        newChainKey = (await api.query.supportedChains.chainIdAndNameToUniqKey(newChainId, newChainName))
            .unwrap()
            .toBigInt();
        expect(newChainKey).toBeGreaterThan(0n);
    }, 30_000);

    afterAll(async () => {
        await api.tx.sudo
            .sudo(api.tx.supportedChains.removeChain(newChainKey, true))
            .signAndSend(root, { nonce: await api.rpc.system.accountNextIndex(root.address) });

        await api.disconnect();
    });

    describe('when a new chain attestation interval is set', () => {
        beforeAll(async () => {
            startingBlock = BigInt((await getChainStatus(api)).bestNumber);
            expect(startingBlock).toBeGreaterThan(0n);

            await api.tx.sudo
                .sudo(api.tx.attestation.setChainAttestationInterval(newChainKey, newInterval))
                .signAndSend(root, { nonce: await api.rpc.system.accountNextIndex(root.address) });

            await forElapsedBlocks(api, { minBlocks: 3 });
        }, 30_000);

        it('graphQL returns known PendingAttestationIntervalSet entity', async () => {
            const response = await graphQLQuery(
                `query {
                    pendingAttestationIntervalSets(
                        filter: { chainKey: { equalTo: "${newChainKey}" }},
                        orderBy: BLOCK_NUMBER_ASC,
                        last: 1
                    ) { nodes { id, blockNumber, date, chainKey, interval, whoId }}}`,
            );
            expect(response.data.pendingAttestationIntervalSets.nodes).toBeTruthy();
            expect(response.data.pendingAttestationIntervalSets.nodes.length).toBeGreaterThanOrEqual(1);

            for (const node of response.data.pendingAttestationIntervalSets.nodes) {
                expect(node.id).toBeTruthy();
                // note: inspecting only last record
                expect(BigInt(node.blockNumber)).toBeGreaterThan(startingBlock);
                expect(Date.parse(node.date)).toBeGreaterThan(0);
                expect(Date.parse(node.date)).toBeLessThanOrEqual(await chainNow(api));
                expect(BigInt(node.chainKey)).toEqual(newChainKey);
                expect(BigInt(node.interval)).toEqual(newInterval);
                expect(node.whoId).toEqual(root.address);
            }
        });
    });
});
