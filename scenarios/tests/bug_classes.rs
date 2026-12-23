//! Other mistakes a team can make with the library's low-level helpers. Each
//! one goes through when unguarded, and the guard names what broke.

use scenarios::{guard_error, UNIT};
use soroban_sdk::{
    contract, contractimpl,
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};
use spec_guard::{checked, GuardError, Standard};
use stellar_tokens::vault::Vault;

#[derive(Copy, Clone)]
#[soroban_sdk::contracttype]
pub enum Mistake {
    /// A promotion that mints 10 % extra shares nobody paid for.
    DepositBonus,
    /// `withdraw` priced with `convert_to_shares`, which rounds down.
    RoundingDown,
    /// Pays assets out and forgets to burn the shares.
    ForgottenBurn,
    /// A 5 % fee where the policy allows 1 %.
    OverchargedExit,
    /// Takes the assets and mints nothing.
    LostDeposit,
}

#[contract]
struct MistakeVault;

#[contractimpl]
impl MistakeVault {
    pub fn __constructor(e: &Env, asset: Address) {
        Vault::set_asset(e, asset);
        Vault::set_decimals_offset(e, 0);
    }

    pub fn deposit(e: &Env, user: Address, assets: i128) {
        user.require_auth();
        let shares = Vault::preview_deposit(e, assets);
        Vault::deposit_internal(e, &user, assets, shares, &user, &user);
    }

    pub fn run(e: &Env, mistake: Mistake, user: Address, amount: i128, guarded: bool) {
        user.require_auth();
        let act = || act(e, mistake, &user, amount);
        if guarded {
            checked::<Standard, _>(e, Some(&user), core::slice::from_ref(&user), act)
        } else {
            act()
        }
    }
}

fn act(e: &Env, mistake: Mistake, user: &Address, amount: i128) {
    match mistake {
        Mistake::DepositBonus => {
            let shares = Vault::preview_deposit(e, amount);
            Vault::deposit_internal(e, user, amount, shares + shares / 10, user, user);
        }
        Mistake::RoundingDown => {
            let shares = Vault::convert_to_shares(e, amount);
            Vault::withdraw_internal(e, user, user, amount, shares, user);
        }
        Mistake::ForgottenBurn => {
            Vault::withdraw_internal(e, user, user, amount, 0, user);
        }
        Mistake::OverchargedExit => {
            let assets = Vault::preview_redeem(e, amount) * 95 / 100;
            Vault::withdraw_internal(e, user, user, assets, amount, user);
        }
        Mistake::LostDeposit => {
            Vault::deposit_internal(e, user, amount, 0, user, user);
        }
    }
}

fn assert_caught(mistake: Mistake, amount: i128, expected: GuardError) {
    for guarded in [false, true] {
        let e = Env::default();
        e.mock_all_auths_allowing_non_root_auth();
        let asset = e
            .register_stellar_asset_contract_v2(Address::generate(&e))
            .address();
        let vault = MistakeVaultClient::new(&e, &e.register(MistakeVault, (asset.clone(),)));
        let user = Address::generate(&e);
        StellarAssetClient::new(&e, &asset).mint(&user, &(1_000 * UNIT));
        vault.deposit(&user, &(500 * UNIT));
        // Yield, so that one share is worth 1.5 units and rounding matters.
        let donor = Address::generate(&e);
        StellarAssetClient::new(&e, &asset).mint(&donor, &(250 * UNIT));
        TokenClient::new(&e, &asset).transfer(&donor, &vault.address, &(250 * UNIT));

        let result = vault.try_run(&mistake, &user, &amount, &guarded);
        if guarded {
            let error = result
                .expect_err("the guard rejects")
                .expect("a contract error");
            assert_eq!(guard_error(error), Some(expected));
        } else {
            assert!(result.is_ok(), "the mistake must be live without the guard");
        }
    }
}

#[test]
fn unpaid_bonus_shares_break_the_share_price() {
    assert_caught(
        Mistake::DepositBonus,
        100 * UNIT,
        GuardError::SharePriceDecreased,
    );
}

#[test]
fn rounding_a_withdrawal_down_breaks_the_share_price() {
    assert_caught(
        Mistake::RoundingDown,
        100 * UNIT,
        GuardError::SharePriceDecreased,
    );
}

#[test]
fn a_forgotten_burn_breaks_the_share_price() {
    assert_caught(
        Mistake::ForgottenBurn,
        100 * UNIT,
        GuardError::SharePriceDecreased,
    );
}

#[test]
fn an_overcharged_exit_breaks_the_exchange() {
    assert_caught(
        Mistake::OverchargedExit,
        100 * UNIT,
        GuardError::ExchangeLossTooHigh,
    );
}

#[test]
fn a_deposit_that_mints_nothing_breaks_the_exchange() {
    assert_caught(
        Mistake::LostDeposit,
        100 * UNIT,
        GuardError::ExchangeLossTooHigh,
    );
}
