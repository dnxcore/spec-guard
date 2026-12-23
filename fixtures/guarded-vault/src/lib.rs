//! # TEST FIXTURE: CONTAINS DELIBERATE BUGS. NEVER USE WITH REAL FUNDS.
//!
//! The naive fixture vault with Spec-Guard on. The buggy features are the same
//! functions, left unfixed: the point is that the guard stops them.
//!
//! This file is also the integration example. Compare it with the naive vault:
//! the contract type is `Guarded`, the custom functions sit under `#[guarded]`,
//! and `#[signer]` replaces the hand-written `require_auth`.
#![no_std]

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use spec_guard::{guarded, Guarded};
use stellar_tokens::{
    fungible::{total_supply::FungibleTotalSupply, Base, FungibleToken},
    vault::{FungibleVault, Vault},
};

#[contract]
pub struct GuardedVault;

#[contractimpl]
impl GuardedVault {
    pub fn __constructor(e: &Env, asset: Address, decimals_offset: u32) {
        Vault::set_asset(e, asset);
        Vault::set_decimals_offset(e, decimals_offset);
        Base::set_metadata(
            e,
            Self::decimals(e),
            String::from_str(e, "Guarded Vault Share (test fixture)"),
            String::from_str(e, "GUARDED"),
        );
    }
}

/// Every public function in this block is guarded. The library's default rules
/// apply: a caller may lose at most 1 %, which the exit penalty fits exactly.
#[guarded]
#[contractimpl]
impl GuardedVault {
    #[signer(operator)]
    pub fn express_redeem(
        e: &Env,
        operator: Address,
        shares: i128,
        receiver: Address,
        owner: Address,
    ) -> i128 {
        buggy_exit::express_redeem(e, &operator, shares, &receiver, &owner)
    }

    #[signer(owner)]
    pub fn emergency_exit(e: &Env, owner: Address, shares: i128) -> i128 {
        buggy_exit::emergency_exit(e, &owner, shares)
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for GuardedVault {
    // One line guards `deposit`, `mint`, `withdraw` and `redeem`.
    type ContractType = Guarded;

    fn decimals(e: &Env) -> u32 {
        Vault::decimals(e)
    }
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for GuardedVault {}

#[contractimpl(contracttrait)]
impl FungibleVault for GuardedVault {}
