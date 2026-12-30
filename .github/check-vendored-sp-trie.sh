#!/bin/bash

# vendor/sp-trie replaces the sp-trie of the polkadot-sdk commit pinned in Cargo.lock.
# Check that vendor/README.md names that commit and that the replacement is in use.

set -euo pipefail

VENDORED=$(sed -nE 's/^A local copy of .sp-trie.* at .([0-9a-f]{7,40})[^0-9a-f].*$/\1/p' vendor/README.md)
if [ -z "$VENDORED" ]; then
    echo "FAIL: vendor/README.md doesn't name the polkadot-sdk commit sp-trie was copied from"
    exit 1
fi

PINNED=$(grep -oE 'paritytech/polkadot-sdk\?[^#"]*#[0-9a-f]{40}' Cargo.lock | cut -d'#' -f2 | sort -u || true)
if [ -z "$PINNED" ]; then
    echo "FAIL: Cargo.lock has no paritytech/polkadot-sdk source in the expected form"
    exit 1
fi
for commit in $PINNED; do
    if [[ "$commit" != "$VENDORED"* ]]; then
        echo "FAIL: Cargo.lock pins polkadot-sdk at $commit but vendor/sp-trie is from $VENDORED"
        echo "TODO: port the change in vendor/sp-trie to the new commit, see vendor/README.md"
        exit 1
    fi
done

# A vendored package is the only sp-trie in Cargo.lock and has no source.
if [ "$(grep -A2 '^name = "sp-trie"$' Cargo.lock | grep -cE '^(name|source) = ')" -ne 1 ]; then
    echo "FAIL: Cargo.lock doesn't use vendor/sp-trie as the only sp-trie"
    exit 1
fi

echo "PASS: vendor/sp-trie matches the polkadot-sdk commit in Cargo.lock"
