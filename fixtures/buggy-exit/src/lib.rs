//! # TEST FIXTURE: DELIBERATELY VULNERABLE. NEVER USE WITH REAL FUNDS.
//!
//! Two features an imaginary team added to an OpenZeppelin Stellar vault. The
//! naive and the guarded fixture vaults both call these exact functions. Each
//! vault authorizes the caller before calling them.
#![no_std]

use soroban_sdk::{Address, Env};
use stellar_tokens::vault::Vault;

/// Redeem at once, on behalf of `owner`, for a caller such as a router.
///
/// The bug: `owner` is passed as the operator, so the library spends no share
/// allowance, and nothing ties `operator` (the signer) to `owner`. Anyone can
/// redeem anyone's shares to any receiver.
///
/// It reproduces, on the Stellar vault, the mistake reported as H-01 "Missing
/// Authorization Check Allows Unauthorized Fund Withdrawal" in Code4rena's
/// SukukFi audit: `withdraw` and `redeem` took an `owner` and checked that
/// owner's allowance, never the caller's, so an owner who had approved the vault
/// could be drained. This version needs no earlier approval.
/// <https://code4rena.com/reports/2025-11-sukukfi#h-01-missing-authorization-check-allows-unauthorized-fund-withdrawal>
pub fn express_redeem(
    e: &Env,
    operator: &Address,
    shares: i128,
    receiver: &Address,
    owner: &Address,
) -> i128 {
    let assets = Vault::preview_redeem(e, shares);

    // BUG: the last argument must be `operator`, not `owner`.
    let _ = operator;
    Vault::withdraw_internal(e, receiver, owner, assets, shares, owner);
    assets
}

/// Leave the vault at once, forfeiting a 1 % penalty to the holders who stay.
///
/// The bug: `shares` is used as an amount of assets. With a decimals offset of
/// 0, one share is worth one asset unit until the vault earns or loses
/// anything, so a fresh-vault test passes. With an offset of 3, which follows
/// OpenZeppelin's advice against inflation attacks, one share is a thousandth
/// of an asset unit and this pays out about a thousand times too much.
pub fn emergency_exit(e: &Env, owner: &Address, shares: i128) -> i128 {
    let penalty = shares / 100;
    let assets = shares - penalty; // BUG: needs Vault::preview_redeem(e, shares)

    Vault::withdraw_internal(e, owner, owner, assets, shares, owner);
    assets
}
