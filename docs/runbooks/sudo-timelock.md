# Sudo timelock: operator manual

Root calls go through two multisigs with the same five signers. Neither holds the sudo key directly.

| Path | Signers | Proxy type | What it can do |
| --- | --- | --- | --- |
| Regular | 3 of 5 | `Timelock` | Schedule any call at least 72 hours ahead, or cancel a scheduled one |
| Emergency | 4 of 5 | `Emergency` | Run any sudo call immediately, or cancel a scheduled one |

The sudo key is a pure proxy account, called **P** below. It has no private key and can only be
used through these two delegates. A scheduled call runs by itself when its time comes.

The emergency path accepts every call of the sudo pallet except `sudo.removeKey`. Four signers hold full root with no
delay and no review window: the 72 hours only protect against three compromised keys, not four. The
chain cannot tell an emergency from anything else, so signers must check that the call really
cannot wait.

The delay is counted in blocks (`SUDO_DELAY`), so missed blocks make it longer, never shorter:

| Runtime build | Block time | 72 hours |
| --- | --- | --- |
| Mainnet and testnet | 15 s | 17280 blocks |
| Devnet | 5 s | 51840 blocks |

## Before you start

- Every signer needs a funded account for fees. Whoever opens a multisig operation also reserves a
  small deposit, returned when the operation executes or is cancelled.
- The examples use polkadot.js notation. The same calls are under **Developer > Extrinsics** in the
  polkadot.js Apps.
- Every call to P is wrapped the same way. `<inner call>` is what each section below gives you:

```text
multisig.asMulti(
  threshold,             // 3 for Timelock, 4 for Emergency
  otherSignatories,      // the other four signers, sorted by public key
  maybeTimepoint,        // null for the first signer, then the timepoint of the opened operation
  proxy.proxy(P, proxyType, <inner call>),
  maxWeight              // at least the weight of the proxy.proxy call
)
```

All signers must submit exactly the same call. The last approval executes it.

## Run a regular root call

1. Build the inner call, using the block count for the network:

   ```text
   scheduler.scheduleAfter(17280, null, 0, sudo.sudo(<root call>))
   ```

   The third argument is the priority; 0 is the highest. Periodic, named and absolute-block
   scheduling are refused.
2. Collect 3 of 5 approvals with proxy type `Timelock`.
3. In the block of the last approval, check that `proxy.ProxyExecuted` is `Ok` and note `when` and
   `index` from `scheduler.Scheduled`. They identify the call if you need to cancel it.
4. Announce the call, its purpose and the block it runs in.
5. At block `when`, check that `sudo.Sudid` is `Ok`.

If the root call fails, it is not retried. Schedule it again, which takes another 72 hours.

## Review a scheduled call

Anyone can inspect what is waiting. Do this for every `scheduler.Scheduled` event you did not expect.

1. Query `scheduler.agenda(when)` and find the entry at `index`.
2. A short call is stored `Inline`: decode its bytes under **Developer > Extrinsics > Decode**.
3. A call over 128 bytes is stored as `Lookup` with a hash and length. Get its bytes from
   `preimage.preimageFor([hash, len])` and decode them.

If the content is not what was announced, cancel it.

## Cancel a scheduled call

Either multisig can do this, before the call runs:

```text
scheduler.cancel(when, index)
```

Use `Timelock` with 3 approvals or `Emergency` with 4. Check for `scheduler.Canceled`.

If three signer keys are stolen, the two remaining signers cannot cancel on their own. Treat a lost
key as urgent and [replace the signer](#replace-a-signer) while three honest keys remain.

## Upgrade the runtime

1. Take the compressed wasm from the release and compute its BLAKE2-256 hash. Every signer should
   check the hash independently.
2. Schedule `system.authorizeUpgrade(codeHash)` as a [regular root call](#run-a-regular-root-call).
   The chain shows only the hash, so publish the wasm and its source revision in the announcement.
   Without them nobody can review the upgrade during the 72 hours.
3. After it runs, check for `system.UpgradeAuthorized` with the same hash.
4. Submit the wasm with `system.applyAuthorizedUpgrade(code)` as a **signed** transaction. The
   timelock does not do this step for you. Any account can do it. The fee is taken up front and
   refunded when the upgrade applies, so the account needs a balance to cover it: about 140 CTC for
   a 1.4 MB wasm in our rehearsal.
   Unsigned submission also works, but if anyone submitted the same wasm before step 3, nodes ban
   that exact transaction for about 30 minutes. A signed one is not affected.
5. Check for `system.CodeUpdated` and the new `specVersion`.

The new runtime must have a higher `specVersion`. A later authorization replaces an earlier one that
has not been applied. After an upgrade, [review](#review-a-scheduled-call) every call still waiting:
if the upgrade changed how that call is encoded, cancel it and schedule it again.

## Use the emergency path

Collect 4 of 5 approvals with proxy type `Emergency`. There is no delay. The inner call is
usually `sudo.sudo(<root call>)` with any root call. Common ones:

| Goal | Inner call |
| --- | --- |
| Authorize a security upgrade | `sudo.sudo(system.authorizeUpgrade(codeHash))` |
| Stop user transactions | `sudo.sudo(safeMode.forceEnter())` |
| Keep safe mode on for longer | `sudo.sudo(safeMode.forceExtend())` |
| Resume user transactions | `sudo.sudo(safeMode.forceExit())` |
| Block one call | `sudo.sudo(txPause.pause([pallet, call]))` |
| Unblock it | `sudo.sudo(txPause.unpause([pallet, call]))` |
| Move funds back | `sudo.sudo(balances.forceTransfer(source, dest, value))` |
| Write storage | `sudo.sudo(system.setStorage(items))` |

- To run several root calls at once, put the batch inside: `sudo.sudo(utility.batchAll([...]))`.
  A batch around `sudo.sudo` is refused.
- The other sudo calls work too: `sudo.sudoUncheckedWeight`, `sudo.sudoAs` and `sudo.setKey`.
  Before moving the key, read the warning under [Replace a signer](#replace-a-signer).
- `sudo.removeKey` submitted directly is refused. Deleting the key would end root calls and
  upgrades for good. Wrapped in another sudo call it still runs, as does any other root call that
  clears the key, so check every call for it before signing.
- Calls that are not in the sudo pallet are refused, apart from `scheduler.cancel`. To change P's
  delegates without the delay, use `sudo.sudoAs(P, proxy.addProxy(...))`.
- Root calls run while safe mode is on, so a recovery can be done with the network stopped: enter
  safe mode, run the calls, then `forceExit`.
- For an upgrade, continue from step 3 of [Upgrade the runtime](#upgrade-the-runtime).
- Safe mode ends by itself after about one day unless extended. A pause stays until it is lifted.
- A single maintenance operator can also enter safe mode or pause a call, which is faster than
  collecting four approvals. Only root can lift either early.
- Afterwards, publish what was done and why it could not wait 72 hours.

## Replace a signer

A new signer set gives both multisigs new addresses, so P's delegates have to change.

1. Compute the new 3-of-5 and 4-of-5 addresses. Have two people do it independently.
2. Schedule this with the old 3-of-5. It acts as P itself, so it is **not** wrapped in `sudo.sudo`:

   ```text
   scheduler.scheduleAfter(17280, null, 0, utility.batchAll([
     proxy.addProxy(new3of5, Timelock, 0),
     proxy.addProxy(new4of5, Emergency, 0),
     proxy.removeProxy(old3of5, Timelock, 0),
     proxy.removeProxy(old4of5, Emergency, 0),
   ]))
   ```

3. After it runs, check that `scheduler.Dispatched` is `Ok` and that `proxy.proxies(P)` lists exactly
   the two new delegates.

The batch fails if safe mode is on or `utility.batchAll` is paused when it runs, and a single
maintenance operator can cause either. If that is a risk, schedule the four `proxy` calls one by
one instead, the two `addProxy` calls first: `Proxy` cannot be paused.

Never schedule `proxy.removeProxies` or `proxy.killPure` for P: either one leaves nobody able to
use the sudo key.

Before a scheduled `sudo.setKey` moves the sudo key away from P, cancel every other waiting call.
Once the key has moved, nobody can cancel them, and those not wrapped in `sudo.sudo` still run as P.

## First-time setup

Rehearse all of this on a fork first. A mistake in the last step can lock everyone out of root.

1. Release a runtime that includes the `Timelock` and `Emergency` proxy types.
2. Compute the 3-of-5 and 4-of-5 addresses. Same signers, different threshold, different address.
3. Fund the 3-of-5 address with about 1 CTC for deposits. From it, submit
   `proxy.createPure(All, 0, 0)`. The `proxy.PureCreated` event gives P's address.
4. Fund P with about 1 CTC for its proxy deposits.
5. From the 3-of-5, call `proxy.proxy(P, All, <batch>)` with this batch:

   ```text
   utility.batchAll([
     proxy.addProxy(threeOfFive, Timelock, 0),
     proxy.addProxy(fourOfFive, Emergency, 0),
     proxy.removeProxy(threeOfFive, All, 0),
   ])
   ```

6. Check that `proxy.proxies(P)` lists exactly two delegates: the 3-of-5 with `Timelock` and the
   4-of-5 with `Emergency`. **A leftover `All` delegate bypasses the delay.** The zero proxy delay is
   correct: the 72 hours are enforced by the `Timelock` type.
7. Prove that both multisigs reach P. From each, with its own proxy type, submit
   `scheduler.cancel(1, 0)` through `proxy.proxy`. `proxy.ProxyExecuted` must report `BadOrigin`,
   because P is not the sudo key yet. Any other result means the setup is wrong: stop.
8. With the current sudo key, submit `sudo.setKey(P)`. From here on, only the two paths above work.
9. Schedule a harmless call such as `sudo.sudo(system.remark("timelock test"))`, then
   cancel it. Schedule it again and let it run.

## Monitoring

The outer transaction succeeds even when the call inside it fails, so watch these events:

| Event | Meaning |
| --- | --- |
| `scheduler.Scheduled` | A root call is waiting. Review it. |
| `scheduler.Canceled` | A waiting call was cancelled. |
| `proxy.ProxyExecuted` with an error | The call to P was refused or failed. |
| `sudo.Sudid` with an error | The root call ran and failed. |
| `scheduler.PermanentlyOverweight` | The call is too heavy for one block and will not run. Split it and schedule it again. |
| `scheduler.CallUnavailable` | The stored call could not be read and will not run. |
| `proxy.ProxyAdded` or `ProxyRemoved` for P | The delegates changed. |
| `sudo.KeyChanged` | The sudo key moved. |

## Troubleshooting

| Error | Likely cause |
| --- | --- |
| `system.CallFiltered` | The call is not allowed on that path: a delay that is too short, a batch around `sudo.sudo`, or a call outside the sudo pallet. |
| `proxy.NotProxy` | Wrong proxy type for this multisig, wrong threshold or wrong signer set. |
| `BadOrigin` from the scheduler | The account is not the current sudo key. |
| `multisig.NoTimepoint` or `WrongTimepoint` | Use the timepoint of the operation that is already open. |
| `multisig.MaxWeightTooLow` | Raise `maxWeight` to at least the weight of the wrapped call. |
| `1012: Transaction is temporarily banned` | The unsigned `applyAuthorizedUpgrade` was submitted before the authorization. Submit it signed. |
| `scheduler.NotFound` | The call already ran or was cancelled, or `when` or `index` is wrong. |
