import { WebSocketProvider as EthersWebSocketProvider } from 'ethers';

// When its last listener is removed, which is also how `wait()` and `waitForTransaction()` end,
// ethers sends `eth_unsubscribe` without handling a failure. If `destroy()` runs before the node's
// answer is processed, that request is rejected with "provider destroyed; cancelled request" and,
// as nothing handles the rejection, it takes the whole jest process down after the tests passed.
// The subscription is gone together with the connection, so that one rejection can be ignored.
export class WebSocketProvider extends EthersWebSocketProvider {
    override send(method: string, params: any[] | Record<string, any>): Promise<any> {
        const response = super.send(method, params);
        if (method !== 'eth_unsubscribe') return response;

        return response.catch((error) => {
            if (this.destroyed) return true;
            throw error;
        });
    }
}
