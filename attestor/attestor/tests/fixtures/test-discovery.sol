// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.26;
contract TestDiscovery {
    event OutboxRegistered(uint32 indexed chainKey, address indexed outbox, address indexed registrar);
    mapping(address => bool) public active;
    address[] private registered;
    // The e2e test uses chain key 7.
    function setActive(address outbox, bool yes) external {
        if (yes && !active[outbox]) {
            registered.push(outbox);
            emit OutboxRegistered(7, outbox, msg.sender);
        }
        active[outbox] = yes;
    }
    function isActiveOutbox(uint32, address outbox) external view returns (bool) { return active[outbox]; }
    function activeOutboxes(uint32) external view returns (address[] memory out) {
        out = new address[](registered.length);
        uint256 n;
        for (uint256 i; i < registered.length; i++) if (active[registered[i]]) out[n++] = registered[i];
        assembly { mstore(out, n) }
    }
    function get_outbox_discovery_address(uint64) external view returns (address, bool) { return (address(this), true); }
}
