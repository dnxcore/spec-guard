//! A small guarded vault with one correct and several broken functions, to show
//! every invariant both passing and firing inside a real contract call.

use soroban_sdk::{
    contract, contractimpl,
    testutils::Address as _,
    token::{self, StellarAssetClient, TokenClient},
    Address, Env, Error, MuxedAddress, String,
};
use stellar_tokens::{
    fungible::{
        total_supply::{FungibleTotalSupply, TotalSupply},
        FungibleToken,
    },
    vault::{FungibleVault, Vault},
};

use crate::{guarded, GuardError, Guarded, Policy, Rules};

const UNIT: i128 = 10_000_000;

/// 1 % loss per operation, and fee shares up to 0.5 % of the supply.
pub struct TestRules;

impl Rules for TestRules {
    const POLICY: Policy = Policy {
        max_loss_bps: 100,
        max_fee_share_bps: 50,
    };

    fn fee_recipient(e: &Env) -> Option<Address> {
        e.storage().instance().get(&"fee")
    }
}

#[contract]
pub struct TestVault;

#[contractimpl]
impl TestVault {
    pub fn __constructor(e: &Env, asset: Address, victim: Address) {
        Vault::set_asset(e, asset);
        Vault::set_decimals_offset(e, 3);
        e.storage().instance().set(&"victim", &victim);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for TestVault {
    type ContractType = Guarded<TestRules>;

    fn decimals(e: &Env) -> u32 {
        Vault::decimals(e)
    }
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for TestVault {}

#[contractimpl(contracttrait)]
impl FungibleVault for TestVault {}

#[guarded(TestRules)]
#[contractimpl]
impl TestVault {
    #[unguarded]
    pub fn set_fee_recipient(e: &Env, to: Address) {
        e.storage().instance().set(&"fee", &to);
    }

    /// BUG: passes `owner` as the operator, so no allowance is checked.
    #[signer(caller)]
    pub fn express_redeem(e: &Env, caller: Address, shares: i128, owner: Address) -> i128 {
        let assets = Vault::preview_redeem(e, shares);
        Vault::withdraw_internal(e, &caller, &owner, assets, shares, &owner);
        assets
    }

    /// BUG: pays twice what the shares are worth.
    #[signer(owner)]
    pub fn overpay(e: &Env, owner: Address, shares: i128) {
        let assets = Vault::preview_redeem(e, shares) * 2;
        Vault::withdraw_internal(e, &owner, &owner, assets, shares, &owner);
    }

    /// BUG: mints half the shares the assets are worth.
    #[signer(from)]
    pub fn underpay(e: &Env, from: Address, assets: i128) {
        let shares = Vault::preview_deposit(e, assets) / 2;
        Vault::deposit_internal(e, &from, assets, shares, &from, &from);
    }

    /// BUG: spends an allowance that `from` gave the vault, for whoever asks.
    pub fn zap_for(e: &Env, from: Address, to: Address, assets: i128) {
        let shares = Vault::preview_deposit(e, assets);
        let vault = e.current_contract_address();
        Vault::deposit_internal(e, &to, assets, shares, &from, &vault);
    }

    /// BUG: burns the shares of an account that is not an argument.
    #[signer(caller)]
    pub fn sweep(e: &Env, caller: Address, shares: i128) {
        let victim: Address = e.storage().instance().get(&"victim").unwrap();
        let assets = Vault::preview_redeem(e, shares);
        Vault::withdraw_internal(e, &caller, &victim, assets, shares, &victim);
    }

    /// Brings yield in and mints nothing, as a harvest does.
    #[signer(from)]
    pub fn add_yield(e: &Env, from: Address, assets: i128) {
        let vault = e.current_contract_address();
        token::Client::new(e, &Vault::query_asset(e)).transfer(&from, &vault, &assets);
    }

    /// Mints fee shares to the fee recipient in storage.
    pub fn collect_fee(e: &Env, shares: i128) {
        let to: Address = e.storage().instance().get(&"treasury").unwrap();
        TotalSupply::mint(e, &to, shares);
    }

    /// The mistake of authorizing a second time what `#[signer]` already did.
    #[signer(owner)]
    pub fn signs_twice(_e: &Env, owner: Address) {
        owner.require_auth();
    }

    #[unguarded]
    pub fn set_treasury(e: &Env, to: Address) {
        e.storage().instance().set(&"treasury", &to);
    }
}

struct World {
    env: Env,
    asset: Address,
    vault: Address,
    alice: Address,
    mallory: Address,
}

impl World {
    /// Alice and Mallory have deposited 100 each and hold 100 more.
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();
        let asset = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        let alice = Address::generate(&env);
        let mallory = Address::generate(&env);
        let vault = env.register(TestVault, (asset.clone(), alice.clone()));
        let world = World {
            env,
            asset,
            vault,
            alice,
            mallory,
        };
        for who in [&world.alice, &world.mallory] {
            StellarAssetClient::new(&world.env, &world.asset).mint(who, &(200 * UNIT));
            world.client().deposit(&(100 * UNIT), who, who, who);
        }
        world
    }

    fn client(&self) -> TestVaultClient<'_> {
        TestVaultClient::new(&self.env, &self.vault)
    }

    fn token(&self) -> TokenClient<'_> {
        TokenClient::new(&self.env, &self.asset)
    }

    fn expiry(&self) -> u32 {
        self.env.ledger().sequence() + 100
    }
}

fn expect<T: core::fmt::Debug, E: core::fmt::Debug>(
    result: Result<T, Result<Error, E>>,
    broken: GuardError,
) {
    let error = result.expect_err("the guard should reject").expect("error");
    assert_eq!(error, Error::from_contract_error(broken as u32));
}

#[test]
fn every_library_entry_point_passes_normal_use() {
    let w = World::new();
    let (vault, alice) = (w.client(), &w.alice);
    let shares = vault.mint(&(10_000 * UNIT), alice, alice, alice);
    assert!(shares > 0);
    vault.withdraw(&(10 * UNIT), alice, alice, alice);
    vault.redeem(&(10_000 * UNIT), alice, alice, alice);
}

#[test]
fn an_operator_with_allowances_passes() {
    let w = World::new();
    let (vault, alice, bot) = (w.client(), &w.alice, Address::generate(&w.env));
    w.token().approve(alice, &bot, &(10 * UNIT), &w.expiry());
    vault.deposit(&(10 * UNIT), alice, alice, &bot);
    vault.approve(alice, &bot, &(5_000 * UNIT), &w.expiry());
    vault.redeem(&(5_000 * UNIT), &bot, alice, &bot);
}

#[test]
fn express_redeem_passes_for_the_owner_and_fires_for_anyone_else() {
    let w = World::new();
    let vault = w.client();
    let shares = vault.balance(&w.alice) / 2;
    vault.express_redeem(&w.alice, &shares, &w.alice);

    expect(
        vault.try_express_redeem(&w.mallory, &shares, &w.alice),
        GuardError::SharesTakenWithoutConsent,
    );
    assert_eq!(vault.balance(&w.alice), shares);
}

#[test]
fn paying_too_much_fires_share_price_decreased() {
    let w = World::new();
    let vault = w.client();
    let shares = vault.balance(&w.mallory) / 2;
    expect(
        vault.try_overpay(&w.mallory, &shares),
        GuardError::SharePriceDecreased,
    );
}

#[test]
fn minting_too_little_fires_exchange_loss_too_high() {
    let w = World::new();
    expect(
        w.client().try_underpay(&w.mallory, &(10 * UNIT)),
        GuardError::ExchangeLossTooHigh,
    );
}

/// A known limit: to the guard, yield that mints nothing is a lost deposit.
#[test]
fn yield_through_a_guarded_function_fires_exchange_loss_too_high() {
    let w = World::new();
    expect(
        w.client().try_add_yield(&w.mallory, &(10 * UNIT)),
        GuardError::ExchangeLossTooHigh,
    );
}

#[test]
fn pulling_from_someone_elses_allowance_fires_assets_taken() {
    let w = World::new();
    w.token()
        .approve(&w.alice, &w.vault, &(50 * UNIT), &w.expiry());
    // Shares for Alice's own assets would even be fair; the problem is that nobody asked.
    expect(
        w.client().try_zap_for(&w.alice, &w.alice, &(50 * UNIT)),
        GuardError::AssetsTakenWithoutConsent,
    );
    expect(
        w.client().try_zap_for(&w.alice, &w.mallory, &(50 * UNIT)),
        GuardError::AssetsTakenWithoutConsent,
    );
    assert_eq!(w.token().balance(&w.alice), 100 * UNIT);
}

#[test]
fn moving_shares_of_an_unlisted_account_fires_unaccounted_shares() {
    let w = World::new();
    let shares = w.client().balance(&w.alice);
    expect(
        w.client().try_sweep(&w.mallory, &shares),
        GuardError::UnaccountedShares,
    );
}

#[test]
fn fee_shares_pass_up_to_the_cap_and_fire_beyond_it() {
    let w = World::new();
    let treasury = Address::generate(&w.env);
    let vault = w.client();
    vault.set_treasury(&treasury);
    let supply = vault.total_supply();

    // No fee recipient declared: the guard does not know the treasury.
    expect(
        vault.try_collect_fee(&(supply / 1_000)),
        GuardError::UnaccountedShares,
    );

    vault.set_fee_recipient(&treasury);
    vault.collect_fee(&(supply / 1_000));
    assert_eq!(vault.balance(&treasury), supply / 1_000);
    expect(
        vault.try_collect_fee(&(supply / 100)),
        GuardError::SharePriceDecreased,
    );
}

#[test]
fn a_guarded_function_must_not_authorize_its_signer_again() {
    let w = World::new();
    assert!(w.client().try_signs_twice(&w.alice).is_err());
}

#[test]
#[should_panic(expected = "Unauthorized")]
fn the_guard_itself_requires_the_signer() {
    let w = World::new();
    w.env.set_auths(&[]);
    w.client().express_redeem(&w.alice, &UNIT, &w.alice);
}
