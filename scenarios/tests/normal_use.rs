//! The guard must stay out of the way of correct operations.

use proptest::prelude::*;
use scenarios::{guard_error, Code, Kind, World, UNIT};
use spec_guard::GuardError;

#[test]
fn every_library_operation_returns_the_same_result_with_and_without_the_guard() {
    same_results(&Code::Native);
}

#[test]
fn the_built_wasm_returns_the_same_results_too() {
    same_results(&Code::built());
}

fn same_results(code: &Code) {
    for decimals_offset in [0, 3, 10] {
        let mut results = Vec::new();
        for kind in [Kind::Naive, Kind::Guarded] {
            let world = World::with(code);
            let vault = world.vault(kind, decimals_offset);
            let alice = world.user(10_000 * UNIT);
            let bob = world.user(10_000 * UNIT);

            let shares = vault.deposit(&(500 * UNIT), &alice, &alice, &alice);
            // Yield arrives, so the share price is no longer one.
            world
                .token()
                .transfer(&bob, &vault.address, &(37 * UNIT + 1));
            let paid = vault.mint(&(shares / 3), &bob, &bob, &bob);
            let burned = vault.withdraw(&(123 * UNIT), &alice, &alice, &alice);
            let returned = vault.redeem(&vault.balance(&bob), &bob, &bob, &bob);

            results.push((
                shares,
                paid,
                burned,
                returned,
                world.balance(&vault.address),
            ));
        }
        assert_eq!(results[0], results[1], "offset {decimals_offset}");
    }
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Deposit(i128),
    Mint(i128),
    Withdraw(i128),
    Redeem(i128),
    Yield(i128),
}

fn step() -> impl Strategy<Value = Step> {
    let amount = 1..=1_000 * UNIT;
    prop_oneof![
        amount.clone().prop_map(Step::Deposit),
        amount.clone().prop_map(Step::Mint),
        amount.clone().prop_map(Step::Withdraw),
        amount.clone().prop_map(Step::Redeem),
        amount.prop_map(Step::Yield),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// The library rounds in the vault's favour, so no sequence of its own
    /// operations may ever trip `SharePriceDecreased`.
    #[test]
    fn library_operations_never_lower_the_share_price(
        decimals_offset in 0_u32..=6,
        steps in prop::collection::vec(step(), 1..12),
    ) {
        let world = World::new();
        let vault = world.vault(Kind::Guarded, decimals_offset);
        let user = world.user(100_000 * UNIT);
        let donor = world.user(100_000 * UNIT);

        for step in steps {
            // Asset amounts are turned into share amounts where needed.
            let outcome = match step {
                Step::Deposit(a) => vault.try_deposit(&a, &user, &user, &user).err(),
                Step::Mint(a) => {
                    let shares = vault.convert_to_shares(&a);
                    vault.try_mint(&shares, &user, &user, &user).err()
                }
                Step::Withdraw(a) => {
                    let assets = a.min(vault.max_withdraw(&user));
                    vault.try_withdraw(&assets, &user, &user, &user).err()
                }
                Step::Redeem(a) => {
                    let shares = vault.convert_to_shares(&a).min(vault.max_redeem(&user));
                    vault.try_redeem(&shares, &user, &user, &user).err()
                }
                Step::Yield(a) => {
                    world.token().transfer(&donor, &vault.address, &a);
                    None
                }
            };
            if let Some(Ok(error)) = outcome {
                prop_assert_ne!(guard_error(error), Some(GuardError::SharePriceDecreased));
            }
        }
    }

    /// Redeeming never gets stuck: it loses less than one base unit to
    /// rounding, so any position worth 100 units or more gets out.
    #[test]
    fn the_guard_never_blocks_a_redeem_of_a_non_dust_position(
        decimals_offset in 0_u32..=6,
        deposit in UNIT..=1_000 * UNIT,
        earned in 0..=1_000 * UNIT,
    ) {
        let world = World::new();
        let vault = world.vault(Kind::Guarded, decimals_offset);
        let user = world.user(deposit);
        let donor = world.user(earned);
        let shares = vault.deposit(&deposit, &user, &user, &user);
        world.token().transfer(&donor, &vault.address, &earned);

        prop_assert!(vault.try_redeem(&shares, &user, &user, &user).is_ok());
    }
}
