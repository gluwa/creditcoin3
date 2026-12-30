# Vendored crates

## sp-trie 42.0.1

A local copy of `sp-trie` from paritytech/polkadot-sdk `stable2512` at `3b3ed75`
(the commit `Cargo.lock` pins). The root `Cargo.toml` swaps it in through
`[patch."https://github.com/paritytech/polkadot-sdk"]`. Only the node uses the
trie cache, so a change here needs a new node binary, not a runtime upgrade.

What differs from upstream, all in `src/cache/`:

- `shared_cache.rs`: the shared value cache keeps only the hash of values
  larger than `MAX_SHARED_VALUE_CACHE_DATA_SIZE` (4 KiB), not a weak reference
  to their data, and skips values whose data is already gone. The cache's
  limiter counts storage keys only, so data kept alive through those weak
  references was memory outside `--trie-cache-size`. This relies on state
  version 1, where every value over 32 bytes is a trie node of its own.
- `mod.rs`, `shared_cache.rs`: tests for the above.
- `Cargo.toml`: the fields and dependency versions upstream inherits from the
  polkadot-sdk workspace are written out.

To see the full difference, diff this directory against
`substrate/primitives/trie` at that commit. Keep it as close to upstream as
possible: it is excluded from the workspace, taplo, MegaLinter and the repo
checks, and is formatted with upstream's `rustfmt.toml`.

Remove it, together with the `[patch]` entry and the workspace `exclude`, once
the polkadot-sdk release in use bounds the value cache, or move the change to
the new `sp-trie` version on the next polkadot-sdk upgrade.
