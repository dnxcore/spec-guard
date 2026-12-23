//! # TEST FIXTURE: DELIBERATELY VULNERABLE. NEVER USE WITH REAL FUNDS.
//!
//! The OpenZeppelin Stellar vault, unchanged, plus two custom entry points with
//! bugs (see `buggy-exit`). `deposit`, `mint`, `withdraw` and `redeem` are the
//! library defaults.
#![no_std]

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use stellar_tokens::{
    fungible::{
        total_supply::{FungibleTotalSupply, TotalSupply},
        Base, Compose, FungibleToken,
    },
    vault::{FungibleVault, Vault},
};

#[contract]
pub struct NaiveVault;

#[contractimpl]
impl NaiveVault {
    pub fn __constructor(e: &Env, asset: Address, decimals_offset: u32) {
        Vault::set_asset(e, asset);
        Vault::set_decimals_offset(e, decimals_offset);
        Base::set_metadata(
            e,
            Self::decimals(e),
            String::from_str(e, "Naive Vault Share (test fixture)"),
            String::from_str(e, "NAIVE"),
        );
    }

    /// Added by the team. Vulnerable on purpose.
    pub fn express_redeem(
        e: &Env,
        operator: Address,
        shares: i128,
        receiver: Address,
        owner: Address,
    ) -> i128 {
        operator.require_auth();
        buggy_exit::express_redeem(e, &operator, shares, &receiver, &owner)
    }

    /// Added by the team. Vulnerable on purpose.
    pub fn emergency_exit(e: &Env, owner: Address, shares: i128) -> i128 {
        owner.require_auth();
        buggy_exit::emergency_exit(e, &owner, shares)
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for NaiveVault {
    type ContractType = Compose<(Vault, TotalSupply)>;

    fn decimals(e: &Env) -> u32 {
        Vault::decimals(e)
    }
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for NaiveVault {}

#[contractimpl(contracttrait)]
impl FungibleVault for NaiveVault {}
