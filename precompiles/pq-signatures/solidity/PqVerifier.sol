// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./PqSignatures.sol";

/// @title PqVerifier
/// @notice Example contract exposing the post-quantum signature checks of `PqSignatures`.
contract PqVerifier {
    function verifyMlDsa65(bytes32 message, bytes calldata signature, bytes calldata publicKey)
        external
        view
        returns (bool)
    {
        return PqSignatures.verifyMlDsa65(message, signature, publicKey);
    }

    function verifyMlDsa87(bytes32 message, bytes calldata signature, bytes calldata publicKey)
        external
        view
        returns (bool)
    {
        return PqSignatures.verifyMlDsa87(message, signature, publicKey);
    }

    function verifyFalcon512(bytes32 message, bytes calldata signature, bytes calldata publicKey)
        external
        view
        returns (bool)
    {
        return PqSignatures.verifyFalcon512(message, signature, publicKey);
    }
}
