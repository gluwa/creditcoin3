// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./PqSignatures.sol";

/// @title HybridWallet
/// @notice Example wallet that only acts when both a classical and a post-quantum signature agree.
/// @dev The classical signature is the ECDSA (secp256k1) signature of the transaction itself,
///      checked through `msg.sender == owner`. The post-quantum signature is an ML-DSA-65 signature
///      over `operationHash`, checked by the EIP-8051 precompile. Funds stay safe while at least
///      one of the two schemes holds.
///
///      This is an example, not an audited wallet: it has no key rotation, recovery or batching.
contract HybridWallet {
    /// @notice The classical key: the only address allowed to submit operations.
    address public immutable owner;
    /// @notice The post-quantum key: an ML-DSA-65 public key that must sign every operation.
    bytes public pqPublicKey;
    /// @notice Number of executed operations; part of every signed hash, so none can be replayed.
    uint256 public nonce;

    event Executed(uint256 indexed nonce, address indexed to, uint256 value, bytes data);

    error NotOwner();
    error InvalidPublicKey();
    error InvalidPqSignature();
    error CallFailed(bytes returnData);

    constructor(address owner_, bytes memory pqPublicKey_) payable {
        if (pqPublicKey_.length != PqSignatures.MLDSA65_PUBLIC_KEY_LENGTH) {
            revert InvalidPublicKey();
        }
        owner = owner_;
        pqPublicKey = pqPublicKey_;
    }

    receive() external payable {}

    /// @notice The 32 bytes the post-quantum key signs for one operation.
    /// @dev Binds the chain, this wallet and the current nonce, so a signature works once, here.
    function operationHash(address to, uint256 value, bytes calldata data) public view returns (bytes32) {
        return keccak256(abi.encode(block.chainid, address(this), nonce, to, value, keccak256(data)));
    }

    /// @notice Calls `to` with `value` and `data`, if the owner sent it and the PQ key signed it.
    function execute(address to, uint256 value, bytes calldata data, bytes calldata pqSignature)
        external
        returns (bytes memory)
    {
        if (msg.sender != owner) {
            revert NotOwner();
        }
        bytes32 hash = operationHash(to, value, data);
        if (!PqSignatures.verifyMlDsa65(hash, pqSignature, pqPublicKey)) {
            revert InvalidPqSignature();
        }
        uint256 executed = nonce;
        nonce = executed + 1;

        (bool ok, bytes memory returnData) = to.call{value: value}(data);
        if (!ok) {
            revert CallFailed(returnData);
        }
        emit Executed(executed, to, value, data);
        return returnData;
    }
}
