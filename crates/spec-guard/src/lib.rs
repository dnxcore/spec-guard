//! Runtime invariants for vaults built on the OpenZeppelin Stellar `Vault`.
//!
//! A guarded operation is measured before and after. If an invariant broke, the
//! call panics with a [`GuardError`] that names it, and Soroban rolls back every
//! transfer, mint and burn it made.
//!
//! The guard is on by default, in two places:
//!
//! 1. The vault's own entry points (`deposit`, `mint`, `withdraw`, `redeem`):
//!    set `type ContractType = Guarded;` instead of the library's `Vault` type.
//! 2. Your own functions: put [`macro@guarded`] on their `impl` block.
//!
//! ```ignore
//! #[contractimpl(contracttrait)]
//! impl FungibleToken for MyVault {
//!     type ContractType = spec_guard::Guarded;
//!     fn decimals(e: &Env) -> u32 { Vault::decimals(e) }
//! }
//!
//! #[contractimpl(contracttrait)]
//! impl FungibleVault for MyVault {}
//!
//! #[spec_guard::guarded]
//! #[contractimpl]
//! impl MyVault {
//!     #[signer(owner)]
//!     pub fn my_exit(e: &Env, owner: Address, shares: i128) -> i128 { .. }
//! }
//! ```
#![no_std]

use core::marker::PhantomData;

use soroban_sdk::{contracterror, panic_with_error, token, Address, Env, I256};
use stellar_tokens::{
    fungible::{
        total_supply::{total_supply, TotalSupplyOverrides},
        Base, ContractOverrides,
    },
    vault::{Vault, VaultOverrides},
};

pub use spec_guard_macros::guarded;

#[cfg(test)]
extern crate self as spec_guard;

#[cfg(test)]
mod test;
#[cfg(test)]
mod test_vault;

/// 100 % expressed in basis points.
pub const BPS: u32 = 10_000;

/// The invariant that an operation broke.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GuardError {
    /// A share is worth less after the operation than before it, so the
    /// holders who did not take part paid for it.
    SharePriceDecreased = 901,
    /// The caller got back less than the policy allows for what it gave up,
    /// measured at the share price before the operation.
    ExchangeLossTooHigh = 902,
    /// An account lost shares although it did not sign the call and no share
    /// allowance it had granted was spent.
    SharesTakenWithoutConsent = 903,
    /// An account lost the underlying asset although it did not sign the call
    /// and no asset allowance it had granted to the signer was spent.
    AssetsTakenWithoutConsent = 904,
    /// The share supply changed by more than the watched accounts gained and
    /// lost, so shares of some other account were minted or burned.
    UnaccountedShares = 905,
}

impl GuardError {
    /// Every error, in code order.
    pub const ALL: [GuardError; 5] = [
        GuardError::SharePriceDecreased,
        GuardError::ExchangeLossTooHigh,
        GuardError::SharesTakenWithoutConsent,
        GuardError::AssetsTakenWithoutConsent,
        GuardError::UnaccountedShares,
    ];
}

/// Limits chosen by the vault's developer.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Policy {
    /// The largest share of its value, in basis points, that a caller may lose
    /// in one operation to rounding and fees. Set it at or above the highest
    /// fee the vault charges on purpose. [`BPS`] switches this invariant off.
    pub max_loss_bps: u32,
    /// The most shares, in basis points of the supply, that one operation may
    /// mint to [`Rules::fee_recipient`] without that counting against the share
    /// price. `0` allows none.
    pub max_fee_share_bps: u32,
}

/// The configuration of a guarded vault.
pub trait Rules {
    /// The limits to enforce.
    const POLICY: Policy;

    /// The account that the vault mints fee shares to, if it does that.
    fn fee_recipient(_e: &Env) -> Option<Address> {
        None
    }
}

/// The default [`Rules`]: a caller may lose at most 1 %, and no fee shares.
pub struct Standard;

impl Rules for Standard {
    const POLICY: Policy = Policy {
        max_loss_bps: 100,
        max_fee_share_bps: 0,
    };
}

/// The OpenZeppelin vault contract type with every entry point that moves
/// assets guarded. Use it as `FungibleToken::ContractType` in place of
/// `Compose<(Vault, TotalSupply)>`.
pub struct Guarded<R = Standard>(PhantomData<R>);

impl<R> ContractOverrides for Guarded<R> {
    fn decimals(e: &Env) -> u32 {
        Vault::decimals(e)
    }
}

impl<R> TotalSupplyOverrides for Guarded<R> {}

impl<R: Rules> VaultOverrides for Guarded<R> {
    fn deposit(e: &Env, assets: i128, receiver: Address, from: Address, operator: Address) -> i128 {
        let accounts = [receiver.clone(), from.clone(), operator.clone()];
        checked::<R, _>(e, Some(&operator), &accounts, || {
            Vault::deposit(e, assets, receiver, from, operator.clone())
        })
    }

    fn mint(e: &Env, shares: i128, receiver: Address, from: Address, operator: Address) -> i128 {
        let accounts = [receiver.clone(), from.clone(), operator.clone()];
        checked::<R, _>(e, Some(&operator), &accounts, || {
            Vault::mint(e, shares, receiver, from, operator.clone())
        })
    }

    fn withdraw(
        e: &Env,
        assets: i128,
        receiver: Address,
        owner: Address,
        operator: Address,
    ) -> i128 {
        let accounts = [receiver.clone(), owner.clone(), operator.clone()];
        checked::<R, _>(e, Some(&operator), &accounts, || {
            Vault::withdraw(e, assets, receiver, owner, operator.clone())
        })
    }

    fn redeem(e: &Env, shares: i128, receiver: Address, owner: Address, operator: Address) -> i128 {
        let accounts = [receiver.clone(), owner.clone(), operator.clone()];
        checked::<R, _>(e, Some(&operator), &accounts, || {
            Vault::redeem(e, shares, receiver, owner, operator.clone())
        })
    }
}

/// The vault totals that the vault-wide invariants compare.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// Underlying assets the vault holds.
    pub total_assets: i128,
    /// Vault shares in circulation.
    pub total_supply: i128,
    /// `10^decimals_offset`, the virtual shares the OpenZeppelin math adds.
    pub virtual_shares: i128,
}

impl Snapshot {
    /// Reads the totals of the vault that is currently executing.
    pub fn take(e: &Env) -> Self {
        Snapshot {
            total_assets: Vault::total_assets(e),
            total_supply: total_supply(e),
            virtual_shares: 10_i128.pow(Vault::get_decimals_offset(e)),
        }
    }
}

/// What the per-account invariants compare for one account.
struct Holding {
    account: Address,
    shares: i128,
    assets: i128,
    /// Shares the signer may still spend on this account's behalf.
    share_allowance: i128,
    /// Underlying assets the signer may still pull from this account.
    asset_allowance: i128,
}

impl Holding {
    fn take(e: &Env, asset: &token::Client, account: &Address, signer: Option<&Address>) -> Self {
        // The signer consents to its own losses, so its allowances are not read.
        let other_signer = signer.filter(|signer| *signer != account);
        Holding {
            account: account.clone(),
            shares: Base::balance(e, account),
            // An account without a trustline cannot hold the asset: count zero.
            assets: asset
                .try_balance(account)
                .ok()
                .and_then(Result::ok)
                .unwrap_or(0),
            share_allowance: other_signer.map_or(0, |s| Base::allowance(e, account, s)),
            asset_allowance: other_signer.map_or(0, |s| {
                asset
                    .try_allowance(account, s)
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or(0)
            }),
        }
    }
}

/// The most accounts one operation can have watched, fee recipient included.
pub const MAX_ACCOUNTS: usize = 8;

/// Runs `operation` and reverts the whole call if it broke an invariant.
///
/// `signer` is the address that has authorized this call: the guard trusts that
/// `require_auth` was, or will be, called for it. `accounts` are the addresses
/// the operation may move value of; more than [`MAX_ACCOUNTS`] different ones
/// panics. [`macro@guarded`] and [`Guarded`] fill both in, so most contracts
/// never call this.
pub fn checked<R: Rules, T>(
    e: &Env,
    signer: Option<&Address>,
    accounts: &[Address],
    operation: impl FnOnce() -> T,
) -> T {
    let vault = e.current_contract_address();
    let asset = token::Client::new(e, &Vault::query_asset(e));
    let fee_recipient = R::fee_recipient(e);

    let before = Snapshot::take(e);
    let mut holdings: [Option<Holding>; MAX_ACCOUNTS] = [const { None }; MAX_ACCOUNTS];
    let mut watched = 0;
    for account in accounts.iter().chain(fee_recipient.iter()) {
        if holdings.iter().flatten().any(|h| h.account == *account) {
            continue;
        }
        holdings[watched] = Some(Holding::take(e, &asset, account, signer));
        watched += 1;
    }

    let result = operation();

    let mut after = Snapshot::take(e);
    let mut accounted = 0_i128;
    let mut fee_shares = 0_i128;
    for then in holdings.iter().flatten() {
        let now = Holding::take(e, &asset, &then.account, signer);
        accounted += now.shares - then.shares;
        if signer == Some(&then.account) {
            continue;
        }

        let shares_lost = then.shares - now.shares;
        if shares_lost > 0 && then.share_allowance - now.share_allowance < shares_lost {
            panic_with_error!(e, GuardError::SharesTakenWithoutConsent);
        }
        // The vault pays out of its own balance on every exit; the vault-wide
        // invariants are what protect that.
        let assets_lost = then.assets - now.assets;
        if then.account != vault
            && assets_lost > 0
            && then.asset_allowance - now.asset_allowance < assets_lost
        {
            panic_with_error!(e, GuardError::AssetsTakenWithoutConsent);
        }
        if fee_recipient.as_ref() == Some(&then.account) {
            fee_shares = now.shares - then.shares;
        }
    }

    if after.total_supply - before.total_supply != accounted {
        panic_with_error!(e, GuardError::UnaccountedShares);
    }
    if fee_shares > 0 {
        let cap = fraction(before.total_supply, R::POLICY.max_fee_share_bps);
        after.total_supply -= fee_shares.min(cap);
    }
    if let Err(broken) = evaluate(e, &before, &after, &R::POLICY) {
        panic_with_error!(e, broken);
    }
    result
}

/// `value * bps / BPS`, rounded down, without overflowing on large values.
fn fraction(value: i128, bps: u32) -> i128 {
    let (whole, bps) = (i128::from(BPS), i128::from(bps.min(BPS)));
    value / whole * bps + value % whole * bps / whole
}

/// Compares two snapshots and names the first vault-wide invariant that does not
/// hold. Vaults that keep assets elsewhere can build the snapshots themselves.
///
/// Both invariants price shares the way the OpenZeppelin vault does:
/// `(total_assets + 1) / (total_supply + virtual_shares)`. They are
/// cross-multiplied in 256 bits, so there is no division and no rounding.
/// That is exact while totals stay below about `2^120`. Past it the
/// multiplication panics and the operation reverts, so the guard fails closed.
pub fn evaluate(
    e: &Env,
    before: &Snapshot,
    after: &Snapshot,
    policy: &Policy,
) -> Result<(), GuardError> {
    let int = |value: i128| I256::from_i128(e, value);
    let priced_assets = |s: &Snapshot| int(s.total_assets).add(&int(1));
    let priced_shares = |s: &Snapshot| int(s.total_supply).add(&int(s.virtual_shares));

    // assets_after / shares_after >= assets_before / shares_before
    if priced_assets(after).mul(&priced_shares(before))
        < priced_assets(before).mul(&priced_shares(after))
    {
        return Err(GuardError::SharePriceDecreased);
    }

    let assets_moved = int(after.total_assets).sub(&int(before.total_assets));
    let shares_moved = int(after.total_supply).sub(&int(before.total_supply));
    let kept = int(i128::from(BPS.saturating_sub(policy.max_loss_bps)));
    let whole = int(i128::from(BPS));
    let zero = int(0);

    let fair = if assets_moved > zero || shares_moved > zero {
        // Entry: the shares received, at the old price, against the assets paid.
        shares_moved.mul(&priced_assets(before)).mul(&whole)
            >= assets_moved.mul(&priced_shares(before)).mul(&kept)
    } else {
        // Exit: the assets received against the shares given up.
        zero.sub(&assets_moved)
            .mul(&priced_shares(before))
            .mul(&whole)
            >= zero
                .sub(&shares_moved)
                .mul(&priced_assets(before))
                .mul(&kept)
    };

    if fair {
        Ok(())
    } else {
        Err(GuardError::ExchangeLossTooHigh)
    }
}
