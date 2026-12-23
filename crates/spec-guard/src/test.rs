use soroban_sdk::Env;

use crate::{evaluate, GuardError, Policy, Snapshot, BPS};

const ONE_PERCENT: Policy = Policy {
    max_loss_bps: 100,
    max_fee_share_bps: 0,
};

fn totals(total_assets: i128, total_supply: i128) -> Snapshot {
    Snapshot {
        total_assets,
        total_supply,
        virtual_shares: 1,
    }
}

fn run(before: Snapshot, after: Snapshot, policy: Policy) -> Result<(), GuardError> {
    evaluate(&Env::default(), &before, &after, &policy)
}

#[test]
fn an_unchanged_vault_passes() {
    assert_eq!(run(totals(500, 500), totals(500, 500), ONE_PERCENT), Ok(()));
}

#[test]
fn a_fair_entry_and_a_fair_exit_pass() {
    assert_eq!(
        run(totals(999, 999), totals(1_999, 1_999), ONE_PERCENT),
        Ok(())
    );
    assert_eq!(run(totals(999, 999), totals(499, 499), ONE_PERCENT), Ok(()));
}

#[test]
fn paying_out_one_unit_too_many_breaks_the_share_price() {
    assert_eq!(
        run(totals(999, 999), totals(498, 499), ONE_PERCENT),
        Err(GuardError::SharePriceDecreased)
    );
}

#[test]
fn minting_one_share_too_many_breaks_the_share_price() {
    assert_eq!(
        run(totals(999, 999), totals(1_999, 2_000), ONE_PERCENT),
        Err(GuardError::SharePriceDecreased)
    );
}

#[test]
fn a_loss_of_exactly_the_limit_passes_and_one_unit_more_does_not() {
    // At a price of one, exiting 1_000 shares for 990 assets loses exactly 1 %.
    assert_eq!(
        run(totals(9_999, 9_999), totals(9_009, 8_999), ONE_PERCENT),
        Ok(())
    );
    assert_eq!(
        run(totals(9_999, 9_999), totals(9_010, 8_999), ONE_PERCENT),
        Err(GuardError::ExchangeLossTooHigh)
    );
}

#[test]
fn assets_taken_for_no_shares_break_the_exchange() {
    assert_eq!(
        run(totals(999, 999), totals(1_099, 999), ONE_PERCENT),
        Err(GuardError::ExchangeLossTooHigh)
    );
}

#[test]
fn shares_burned_for_no_assets_break_the_exchange() {
    assert_eq!(
        run(totals(999, 999), totals(999, 899), ONE_PERCENT),
        Err(GuardError::ExchangeLossTooHigh)
    );
}

#[test]
fn a_limit_of_one_hundred_percent_switches_the_exchange_check_off() {
    let off = Policy {
        max_loss_bps: BPS,
        ..ONE_PERCENT
    };
    assert_eq!(run(totals(999, 999), totals(1_099, 999), off), Ok(()));
    assert_eq!(run(totals(999, 999), totals(999, 899), off), Ok(()));
}

#[test]
fn totals_far_beyond_any_real_vault_do_not_overflow() {
    let huge = 1_i128 << 100;
    let before = totals(huge, huge);
    let after = totals(huge * 2, huge * 2);
    assert_eq!(
        run(
            before,
            after,
            Policy {
                max_loss_bps: 0,
                ..ONE_PERCENT
            }
        ),
        Ok(())
    );
}

/// Past the documented range the arithmetic panics, so the operation reverts.
#[test]
#[should_panic(expected = "ArithDomain")]
fn totals_outside_the_range_fail_closed() {
    let huge = i128::MAX / 4;
    let _ = run(totals(huge, huge), totals(huge * 2, huge * 2), ONE_PERCENT);
}
