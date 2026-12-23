https://github.com/user-attachments/assets/2b623897-169a-4cb9-a103-b2bc1c0061cb

# Spec-Guard

Runtime invariants for OpenZeppelin Stellar vaults. When a call would break a vault's accounting or
take value from someone who did not agree to it, the whole call reverts and the error names the rule.

It is on by default: one line guards the vault's own entry points, and one attribute guards every
custom function next to them.

```rust
#[contractimpl(contracttrait)]
impl FungibleToken for MyVault {
    type ContractType = spec_guard::Guarded; // deposit, mint, withdraw, redeem
    // ...
}

#[spec_guard::guarded] // every pub fn in this block
#[contractimpl]
impl MyVault {
    #[signer(operator)]
    pub fn express_redeem(e: &Env, operator: Address, shares: i128,
                          receiver: Address, owner: Address) -> i128 { /* your code */ }
}
```

## The problem

[OpenZeppelin's Stellar vault](https://docs.openzeppelin.com/stellar-contracts/tokens/vault/vault)
gets its own share math right. Teams then add routers, instant exits, fees and zaps, and build them on
low-level helpers such as `Vault::withdraw_internal`. The library's source says that helper "assumes
prior authorization of the operator and validation of amounts". A custom function that gets this wrong
compiles, passes a happy-path test and can pay out other people's deposits.

This is a mistake real teams make. Code4rena's audit of SukukFi (November to December 2025) had one
high-severity finding,
[H-01 "Missing Authorization Check Allows Unauthorized Fund Withdrawal"](https://code4rena.com/reports/2025-11-sukukfi#h-01-missing-authorization-check-allows-unauthorized-fund-withdrawal):
`withdraw` and `redeem` took an `owner` argument and checked that owner's allowance, never the
caller's, so anyone could burn the shares of an owner who had approved the vault, and keep the assets. SukukFi is a Solidity vault. We
reproduce the same mistake on the Stellar vault: passing `owner` as the operator means no allowance is
spent, and our version needs no earlier approval. We found no public exploit of a Soroban vault, and we do not claim one.

A check on vault totals cannot see this bug: the shares are burned at exactly the fair price. It needs
a rule about **whose** shares moved.

**Who it is for:** Soroban teams that customise an OpenZeppelin vault and want a backstop for the bug
their review did not find.

## Three attacks, naive and guarded

Run on **Stellar testnet**. The naive and the guarded vault call the same buggy functions.

| attack | naive vault | guarded vault |
|---|---|---|
| Unauthorized redeem (SukukFi H-01 pattern) | [Mallory takes 1000 XLM](https://stellar.expert/explorer/testnet/tx/3c6691f94b98093c64bbc9b6f4e2cfb37046b8425d863ad15c0a91bd75601725) | [reverts, #903 SharesTakenWithoutConsent](https://stellar.expert/explorer/testnet/tx/c5cc7646901091f190edd99d7407d2c40192665acb1922ddc1719efa7b88f887) |
| Custom exit that uses shares as assets (our own bug) | [2 XLM in, 1980 out](https://stellar.expert/explorer/testnet/tx/71e6c1c5633ac0121dd06cf10b0e67e49197019e86899be8bdf94320147fe5cc) | [reverts, #901 SharePriceDecreased](https://stellar.expert/explorer/testnet/tx/9121642bf78d974d9230a795d55848663c4b91e328c88219a42e369ee7a5c79c) |
| Rounding at decimals offset 0, library entry points only | [deposit of 199 is worth 121](https://stellar.expert/explorer/testnet/tx/2a30a5d587cdb614966250256a76d442886db3a79fe8bbd882b9648c1ec38354) | [reverts, #902 ExchangeLossTooHigh](https://stellar.expert/explorer/testnet/tx/c47ee343d05ba5fe769c92a80da93ae87b927bcbd657673b71866d1efc522323) |

Balances before and after, every transaction and every contract ID are in
[docs/testnet/EVIDENCE.md](docs/testnet/EVIDENCE.md).

The third attack is a variant of the inflation attack. OpenZeppelin's source describes it, and a
non-zero decimals offset or a dead-share deposit defends against it. Use those first. The guard is for
the vault that shipped without them.

## Run it

**Live page:** <https://dnxcore.github.io/spec-guard/> runs the attacks with nothing to install.

```bash
git clone https://github.com/dnxcore/spec-guard
cd spec-guard
```

| command | what it does | needs |
|---|---|---|
| `./demo.sh` | The three attacks on a local ledger. | [Rust](https://rustup.rs) |
| `./demo.sh test` | Builds the wasm and runs all tests, including against that wasm. | Rust, [Stellar CLI](https://developers.stellar.org/docs/tools/cli) 25.2+ |
| `./demo.sh web` | A page at <http://127.0.0.1:5173> that runs each attack on testnet. | Node 22.12+ |
| `./demo.sh testnet` | Redeploys to testnet, attacks, extends lifetimes, records new evidence. | Rust, Stellar CLI, Node |

The toolchain in `rust-toolchain.toml` (Rust 1.95.0) installs itself. No command needs a wallet, a key
or an environment variable.

**In the web page**, press "Run on testnet". Your browser makes throwaway keys, funds them from
friendbot, deploys two fresh vaults from the recorded wasm, attacks both and shows the balances it read
back, with a link for every transaction. A run takes about a minute.

## Use it in your vault

```toml
[dependencies]
spec-guard = { git = "https://github.com/dnxcore/spec-guard" }
stellar-tokens = "=0.8.0"
soroban-sdk = "28.0.0"

[profile.release]
overflow-checks = true   # without this, contract arithmetic wraps silently
panic = "abort"
```

Build with **`stellar contract build`**. Plain `cargo build` fails: soroban-sdk 28 requires Stellar CLI
25.2 or later to build a contract.

`stellar-tokens` 0.8.0 requires soroban-sdk 28. It cannot be combined with SDK 30.

1. **Library entry points.** Set `type ContractType = spec_guard::Guarded;` where you had
   `Compose<(Vault, TotalSupply)>`.
2. **Your functions.** Put `#[spec_guard::guarded]` above `#[contractimpl]`. Every `pub fn` in the
   block is guarded unless it says `#[unguarded]`.
3. **Say who signs.** `#[signer(name)]` names the argument that authorizes the call. The guard calls
   `require_auth` on it, so **remove your own `require_auth` for that address**: Soroban rejects a
   second one. A function without `#[signer]` may not take value from anyone, so a forgotten
   `#[signer]` fails the first time the function moves value.

The complete example is [fixtures/guarded-vault](fixtures/guarded-vault/src/lib.rs).

### Choosing limits, and fee shares

The default rules (`Standard`) let a caller lose at most 1 % per operation and allow no fee shares.
A vault that mints fee shares to a treasury would otherwise be stopped, so declare it:

```rust
struct MyRules;

impl spec_guard::Rules for MyRules {
    const POLICY: Policy = Policy {
        max_loss_bps: 100,      // the largest loss a caller may take
        max_fee_share_bps: 50,  // fee shares per operation, in basis points of the supply
    };

    fn fee_recipient(e: &Env) -> Option<Address> {
        e.storage().instance().get(&DataKey::Treasury)
    }
}
// type ContractType = spec_guard::Guarded<MyRules>;
// #[spec_guard::guarded(MyRules)]
```

Without this, minting to the treasury reverts with #905 (the treasury is not an argument of the call)
or #901 (it is, and the share price fell).

## What it checks

The guard reads balances before and after the operation.

| error | the call reverts when |
|---|---|
| #901 `SharePriceDecreased` | holders who took no part ended up with less per share |
| #902 `ExchangeLossTooHigh` | the caller got back less than the rules allow |
| #903 `SharesTakenWithoutConsent` | an account lost shares, did not sign and granted no share allowance that was spent |
| #904 `AssetsTakenWithoutConsent` | the same for the underlying asset, for example pulled through an allowance given to the vault |
| #905 `UnaccountedShares` | shares were minted or burned for an account the guard was not told about |

#901 and #902 compare `(assets + 1) / (supply + 10^offset)`, the vault's own price, cross-multiplied in
256 bits, so there is no rounding. #903 to #905 watch every `Address` argument of the function, plus
the fee recipient.

Tests show each rule passing on correct use and firing on a mistake:
[crates/spec-guard/src/test_vault.rs](crates/spec-guard/src/test_vault.rs). The attacks also run
against the built wasm: [scenarios/tests/side_by_side.rs](scenarios/tests/side_by_side.rs).

## Limits

- **It is not an audit** and nobody has audited it.
- **A missing signature is caught only when value moves.** The guard cannot see who signed. It relies
  on `#[signer]` naming the address it authorizes.
- **Anything outside the guard.** A `pub fn` in a second `#[contractimpl]` block without `#[guarded]`,
  or one marked `#[unguarded]`, is not checked. Share `transfer` moves no assets and is not wrapped.
- **Accounts hidden in data.** Addresses inside a `Vec`, a struct or storage are not watched. Burning
  or minting their shares trips #905; moving shares between two of them does not.
- **Yield that arrives through a guarded function.** A call that brings assets in and mints no shares
  looks like a lost deposit and reverts with #902. Mark a harvest `#[unguarded]` and check its signer
  yourself.
- **Allowances.** The guard checks that value moves only with consent, not who may grant one. A function
  that approves a spender without the owner's signature passes, and the later redeem looks consented.
- **Other tokens** the vault holds, such as reward tokens, are not watched.
- **Vaults that hold assets elsewhere.** The totals are the vault's own token balance. A strategy vault
  has to build its own snapshots and call `evaluate`, which covers #901 and #902 only.
- **Changes between operations**, such as an issuer clawing back the vault's balance or expired
  storage.
- **Fee caps are per operation.** A fee function anyone can call repeatedly can take the cap each time.
- **A revert can be used against you.** In the rounding attack deposits keep failing until the price
  is workable again: a denial of service that the attacker pays for.
- At a high share price, `withdraw` can lose up to one share to rounding and trip #902 on a small
  amount.
- At most 8 distinct accounts per operation. Totals must stay below about `2^120`, or the call reverts.

**Cost**, from the testnet run: a deposit takes about 1.73 million CPU instructions instead of 1.22
million, and a redeem about 1.95 million instead of 1.39 million.

## How it compares

| | when it acts | what it is |
|---|---|---|
| [OpenZeppelin Stellar vault](https://docs.openzeppelin.com/stellar-contracts/tokens/vault/vault) | run time | The vault itself: virtual offset, safe rounding, checked entry points. Spec-Guard builds on it and covers the custom code around it. |
| [Certora Sunbeam](https://docs.certora.com/en/latest/docs/sunbeam/index.html) | before deployment | Formal verification of Wasm. Much stronger than a runtime check for the properties you specify and prove. It does not run in your contract. |
| Test-time invariant kits, such as [soroban-invariant-atlas](https://github.com/caliperforge/soroban-invariant-atlas) (now archived) | in tests | Property tests over call sequences. They find bugs on the paths they generate. |
| Spec-Guard | run time | Reverts the breaking call on chain, including a path no test generated. Costs instructions on every call and checks only the five rules above. |

Use it with tests and review, not instead of them.

## Testnet

| scenario | naive vault | guarded vault |
|---|---|---|
| unauthorized redeem | `CAMCZTUTEC5QLJE2GXWLXRKGMF7OZDMJRMBEWRUZK54J36ZMNIMK3ASP` | `CDNQHFOP5QNTY73BXHJUNDS5PCHUUDEB7QBE6L452JHQRGZHQXXDAIM2` |
| units bug | `CCA7JGGDCSM4JZAATUGZRG2J6WNUPVVDOQMF6AB32AVT63WCMZVLHI2E` | `CAZRUEZG2PNK36U5I37LE7A55NSQKEFCKZTRAOVTVFANMX7AIW5T3F22` |
| rounding | `CDCT5EDHN22WQ7W75AOFIAPPM3RMNRVHY77RIWUWGA53UJFUYQWS2JRM` | `CBCF3FRZETQKPTXMQ6DTZPOG6LAVLRW5ZLD5JSFZE4BXLODQ37Z7NEBT` |

Wasm: naive `671d43a370ad7494a62238f834684f68dd437c9998ce2b88c74c6bfe94b01277`, guarded
`5afc8e176a7f3548d70a9e0b8b2cf4c0fcd6fd5b089ced52627207761814b449`. Code and vaults are
[extended](https://stellar.expert/explorer/testnet/tx/dc459f01f294f52d5d658d773c343a4343774607505ee9650bd0b8ffd4118ae5)
to live until about 22 April 2027. If testnet is reset, `./demo.sh testnet` redeploys everything.

**The fixture vaults are deliberately vulnerable. Never put real funds in them.**

## Layout

```text
crates/spec-guard/          the library
crates/spec-guard-macros/   the #[guarded] attribute
fixtures/                   the buggy features, the naive vault, the guarded vault
scenarios/                  the attacks, the local demo and their tests
web/                        the testnet web page and the redeploy script
docs/testnet/               recorded testnet evidence
```

Built for [Stellar Hacks: Full Orbit](https://dorahacks.io/hackathon/stellar-hacks-full-orbit/detail)
(December 2026) on OpenZeppelin [stellar-contracts](https://github.com/OpenZeppelin/stellar-contracts)
0.8.0, with Claude Code.

## License

[MIT](LICENSE)
