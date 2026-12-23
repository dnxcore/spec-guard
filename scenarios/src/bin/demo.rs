//! `cargo run -p scenarios`: the naive and the guarded vault side by side.

use scenarios::{emergency_exit_run, express_redeem_run, rounding_run, Code, Kind, UNIT, VICTIMS};
use spec_guard::GuardError;

fn units(amount: i128) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let amount = amount.abs();
    format!(
        "{sign}{}.{:02}",
        amount / UNIT,
        amount % UNIT / (UNIT / 100)
    )
}

fn verdict(rejected: Option<GuardError>) -> String {
    match rejected {
        Some(broken) => format!("REVERTED {broken:?} (#{})", broken as u32),
        None => "succeeded".into(),
    }
}

fn header(title: &str, detail: &str) {
    println!("{title}\n   {detail}\n");
    println!("  {:<34}{:>14}{:>16}", "", "naive vault", "guarded vault");
}

fn row(label: &str, naive: i128, guarded: i128) {
    println!("  {label:<34}{:>14}{:>16}", units(naive), units(guarded));
}

fn verdicts(naive: Option<GuardError>, guarded: Option<GuardError>) {
    println!("\n  naive:   {}", verdict(naive));
    println!("  guarded: {}\n", verdict(guarded));
}

fn main() {
    println!("Spec-Guard: local Soroban environment, test fixtures only\n");
    let code = Code::Native;

    header(
        "1. A withdraw path that never checks the caller (Code4rena SukukFi H-01)",
        "Alice and Bob deposit 1000 each. Mallory calls express_redeem with Alice's shares.",
    );
    let (n, g) = (
        express_redeem_run(&code, Kind::Naive, 3),
        express_redeem_run(&code, Kind::Guarded, 3),
    );
    row("assets in vault before", n.vault_before, g.vault_before);
    row("assets in vault after", n.vault_after, g.vault_after);
    row(
        "Alice can still withdraw",
        n.alice_redeemable,
        g.alice_redeemable,
    );
    row(
        "Mallory holds in the wallet",
        n.attacker_got_back,
        g.attacker_got_back,
    );
    verdicts(n.rejected, g.rejected);

    header(
        "2. A custom exit with a units bug (decimals offset 3)",
        "Alice and Bob deposit 1000 each, Mallory deposits 2 and calls emergency_exit.",
    );
    let (n, g) = (
        emergency_exit_run(&code, Kind::Naive, 3),
        emergency_exit_run(&code, Kind::Guarded, 3),
    );
    row("assets in vault before", n.vault_before, g.vault_before);
    row("assets in vault after", n.vault_after, g.vault_after);
    row(
        "Alice + Bob can still withdraw",
        n.honest_redeemable,
        g.honest_redeemable,
    );
    row("Mallory paid in", n.attacker_paid_in, g.attacker_paid_in);
    row(
        "Mallory holds in the wallet",
        n.attacker_got_back,
        g.attacker_got_back,
    );
    verdicts(n.rejected, g.rejected);

    header(
        "3. The library vault alone, at its default decimals offset of 0",
        "Mallory raises the share price to 100, then 3 users deposit 199 each.",
    );
    let (n, g) = (
        rounding_run(&code, Kind::Naive),
        rounding_run(&code, Kind::Guarded),
    );
    row("each depositor pays", n.victim_pays, g.victim_pays);
    row(
        "depositor's position afterwards",
        n.victim_position,
        g.victim_position,
    );
    row("Mallory paid in", n.attacker_paid_in, g.attacker_paid_in);
    row(
        "Mallory gets back",
        n.attacker_got_back,
        g.attacker_got_back,
    );
    println!(
        "\n  naive:   all {VICTIMS} deposits {}",
        verdict(n.rejected)
    );
    println!(
        "  guarded: {} of {VICTIMS} deposits {}",
        g.deposits_rejected,
        verdict(g.rejected)
    );
}
