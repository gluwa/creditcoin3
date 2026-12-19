// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title PqSignatures
/// @notice Calls the post-quantum signature precompiles of Creditcoin.
/// @dev The precompiles follow the draft EIP-8051 (ML-DSA) and EIP-8052 (Falcon) interfaces.
///      Both EIPs are drafts: interfaces and addresses may change before they are final.
library PqSignatures {
    /// @dev EIP-8051 `VERIFY_MLDSA65`, at its provisional address.
    address internal constant VERIFY_MLDSA65 = address(0x25);
    /// @dev EIP-8051 `VERIFY_MLDSA87`, at its provisional address.
    address internal constant VERIFY_MLDSA87 = address(0x26);
    /// @dev EIP-8052 `FALCON_HASH_TO_POINT_SHAKE256`. EIP-8052 has not set addresses yet.
    address internal constant FALCON_HASH_TO_POINT_SHAKE256 = address(5052);
    /// @dev EIP-8052 `FALCON_CORE`. EIP-8052 has not set addresses yet.
    address internal constant FALCON_CORE = address(5053);

    uint256 internal constant MLDSA65_PUBLIC_KEY_LENGTH = 1952;
    uint256 internal constant MLDSA65_SIGNATURE_LENGTH = 3309;
    uint256 internal constant MLDSA87_PUBLIC_KEY_LENGTH = 2592;
    uint256 internal constant MLDSA87_SIGNATURE_LENGTH = 4627;
    uint256 internal constant FALCON512_PUBLIC_KEY_LENGTH = 896;
    uint256 internal constant FALCON512_SIGNATURE_LENGTH = 666;

    /// @notice Verifies an ML-DSA-65 (FIPS 204) signature over a 32-byte message, empty context.
    function verifyMlDsa65(bytes32 message, bytes memory signature, bytes memory publicKey)
        internal
        view
        returns (bool)
    {
        if (signature.length != MLDSA65_SIGNATURE_LENGTH || publicKey.length != MLDSA65_PUBLIC_KEY_LENGTH) {
            return false;
        }
        return _isOne(VERIFY_MLDSA65, abi.encodePacked(message, signature, publicKey));
    }

    /// @notice Verifies an ML-DSA-87 (FIPS 204) signature over a 32-byte message, empty context.
    function verifyMlDsa87(bytes32 message, bytes memory signature, bytes memory publicKey)
        internal
        view
        returns (bool)
    {
        if (signature.length != MLDSA87_SIGNATURE_LENGTH || publicKey.length != MLDSA87_PUBLIC_KEY_LENGTH) {
            return false;
        }
        return _isOne(VERIFY_MLDSA87, abi.encodePacked(message, signature, publicKey));
    }

    /// @notice Verifies a Falcon-512 signature over a 32-byte message.
    /// @param signature `salt (40) || s2_compressed (626)`: a padded Falcon-512 signature without
    ///        its header byte, followed by one zero byte.
    /// @param publicKey The 896-byte Falcon-512 public key, without its header byte.
    function verifyFalcon512(bytes32 message, bytes memory signature, bytes memory publicKey)
        internal
        view
        returns (bool)
    {
        if (signature.length != FALCON512_SIGNATURE_LENGTH || publicKey.length != FALCON512_PUBLIC_KEY_LENGTH) {
            return false;
        }
        (bool ok, bytes memory challenge) =
            FALCON_HASH_TO_POINT_SHAKE256.staticcall(abi.encodePacked(message, signature));
        if (!ok) {
            return false;
        }
        return _isOne(FALCON_CORE, abi.encodePacked(signature, publicKey, challenge));
    }

    function _isOne(address precompile, bytes memory input) private view returns (bool) {
        (bool ok, bytes memory output) = precompile.staticcall(input);
        return ok && output.length == 32 && abi.decode(output, (uint256)) == 1;
    }
}
