//! The three attacks: each succeeds against the naive vault and is rejected, by
//! name, by the guarded one. Every test runs twice: against the Rust contracts
//! and against the built wasm.

use scenarios::{emergency_exit_run, express_redeem_run, rounding_run, Code, Kind, UNIT, VICTIMS};
use spec_guard::GuardError;

fn an_unauthorized_redeem_drains_the_naive_vault(code: &Code) {
    let report = express_redeem_run(code, Kind::Naive, 3);

    assert_eq!(report.rejected, None);
    assert_eq!(report.attacker_got_back, 1_000 * UNIT);
    assert_eq!(report.alice_redeemable, 0);
    assert_eq!(report.vault_after, 1_000 * UNIT);
}

fn the_guard_rejects_the_unauthorized_redeem(code: &Code) {
    let report = express_redeem_run(code, Kind::Guarded, 3);

    assert_eq!(report.rejected, Some(GuardError::SharesTakenWithoutConsent));
    assert_eq!(report.attacker_got_back, 0);
    assert_eq!(report.alice_redeemable, report.alice_deposited);
    assert_eq!(report.vault_after, report.vault_before);
}

fn the_exit_bug_drains_the_naive_vault(code: &Code) {
    let report = emergency_exit_run(code, Kind::Naive, 3);

    assert_eq!(report.rejected, None);
    assert_eq!(report.vault_before, 2_002 * UNIT);
    assert_eq!(report.attacker_got_back, 1_980 * UNIT);
    assert_eq!(report.vault_after, 22 * UNIT);
    assert!(report.honest_redeemable < 23 * UNIT);
}

fn the_guard_rejects_the_same_exit_and_nothing_moves(code: &Code) {
    let report = emergency_exit_run(code, Kind::Guarded, 3);

    assert_eq!(report.rejected, Some(GuardError::SharePriceDecreased));
    assert_eq!(report.vault_after, report.vault_before);
    assert_eq!(report.attacker_got_back, 0);
    assert_eq!(report.honest_redeemable, report.honest_deposited);
}

fn the_exit_bug_is_invisible_in_a_fresh_vault_at_offset_zero(code: &Code) {
    for kind in [Kind::Naive, Kind::Guarded] {
        let report = emergency_exit_run(code, kind, 0);

        assert_eq!(report.rejected, None, "{kind:?}");
        // 2 paid in, 1.98 back: exactly the intended 1 % penalty.
        assert_eq!(report.attacker_got_back, 198 * UNIT / 100, "{kind:?}");
    }
}

fn rounding_at_offset_zero_pays_the_attacker(code: &Code) {
    let report = rounding_run(code, Kind::Naive);

    assert_eq!(report.rejected, None);
    assert!(report.attacker_got_back > report.attacker_paid_in + 100 * UNIT);
    // Each depositor is down more than a third.
    assert!(report.victim_position < report.victim_pays * 2 / 3);
}

fn the_guard_rejects_the_lossy_deposits(code: &Code) {
    let report = rounding_run(code, Kind::Guarded);

    assert_eq!(report.rejected, Some(GuardError::ExchangeLossTooHigh));
    assert_eq!(report.deposits_rejected, VICTIMS);
    assert_eq!(report.victim_position, report.victim_pays);
    assert!(report.attacker_got_back < report.attacker_paid_in);
}

macro_rules! native_and_wasm {
    ($($case:ident),* $(,)?) => {
        mod native {
            $(#[test] fn $case() { super::$case(&super::Code::Native) })*
        }
        mod wasm {
            $(#[test] fn $case() { super::$case(&super::Code::built()) })*
        }
    };
}

native_and_wasm!(
    an_unauthorized_redeem_drains_the_naive_vault,
    the_guard_rejects_the_unauthorized_redeem,
    the_exit_bug_drains_the_naive_vault,
    the_guard_rejects_the_same_exit_and_nothing_moves,
    the_exit_bug_is_invisible_in_a_fresh_vault_at_offset_zero,
    rounding_at_offset_zero_pays_the_attacker,
    the_guard_rejects_the_lossy_deposits,
);
