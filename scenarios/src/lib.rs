//! Runs the same actions against the naive and the guarded fixture vault in a
//! local Soroban environment. The demo binary prints these results and the
//! tests assert on them, so the two cannot drift apart.

use guarded_vault::GuardedVault;
use naive_vault::{NaiveVault, NaiveVaultClient};
use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env, Error,
};
use spec_guard::GuardError;

/// One unit of a 7-decimal asset, as XLM is.
pub const UNIT: i128 = 10_000_000;

/// Both vaults expose the same interface, so one client drives either of them.
pub type VaultClient<'a> = NaiveVaultClient<'a>;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Kind {
    Naive,
    Guarded,
}

/// Where the vault contracts come from.
#[derive(Clone, Default)]
pub enum Code {
    /// The fixture crates, registered as native Rust.
    #[default]
    Native,
    /// The built wasm files, as they would be uploaded to a network.
    Wasm { naive: Vec<u8>, guarded: Vec<u8> },
}

impl Code {
    /// Reads the wasm that `stellar contract build` wrote.
    ///
    /// # Panics
    ///
    /// If the contracts have not been built.
    pub fn built() -> Code {
        let read = |name: &str| {
            let path = format!(
                "{}/../target/wasm32v1-none/release/{name}.wasm",
                env!("CARGO_MANIFEST_DIR")
            );
            std::fs::read(&path).unwrap_or_else(|error| {
                panic!("{path}: {error}. Run `stellar contract build` first.")
            })
        };
        Code::Wasm {
            naive: read("naive_vault"),
            guarded: read("guarded_vault"),
        }
    }
}

/// A local ledger with one asset contract.
pub struct World {
    pub env: Env,
    pub asset: Address,
    code: Code,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        Self::with(&Code::Native)
    }

    pub fn with(code: &Code) -> Self {
        let env = Env::default();
        env.mock_all_auths();
        let asset = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        World {
            env,
            asset,
            code: code.clone(),
        }
    }

    pub fn user(&self, funds: i128) -> Address {
        let user = Address::generate(&self.env);
        StellarAssetClient::new(&self.env, &self.asset).mint(&user, &funds);
        user
    }

    pub fn vault(&self, kind: Kind, decimals_offset: u32) -> VaultClient<'_> {
        let args = (self.asset.clone(), decimals_offset);
        let address = match (&self.code, kind) {
            (Code::Native, Kind::Naive) => self.env.register(NaiveVault, args),
            (Code::Native, Kind::Guarded) => self.env.register(GuardedVault, args),
            (Code::Wasm { naive, .. }, Kind::Naive) => self.env.register(naive.as_slice(), args),
            (Code::Wasm { guarded, .. }, Kind::Guarded) => {
                self.env.register(guarded.as_slice(), args)
            }
        };
        VaultClient::new(&self.env, &address)
    }

    pub fn token(&self) -> TokenClient<'_> {
        TokenClient::new(&self.env, &self.asset)
    }

    pub fn balance(&self, of: &Address) -> i128 {
        self.token().balance(of)
    }
}

/// Names the guard invariant behind a failed call, if that is why it failed.
pub fn guard_error(error: Error) -> Option<GuardError> {
    GuardError::ALL
        .into_iter()
        .find(|g| error == Error::from_contract_error(*g as u32))
}

/// Result of the express-redeem run. All amounts are in asset base units.
#[derive(Clone, Copy, Debug)]
pub struct TheftReport {
    pub vault_before: i128,
    pub vault_after: i128,
    pub alice_deposited: i128,
    pub alice_redeemable: i128,
    pub attacker_paid_in: i128,
    pub attacker_got_back: i128,
    pub rejected: Option<GuardError>,
}

/// Alice and Bob deposit 1 000 each. Mallory, who has deposited nothing and
/// holds no allowance, calls `express_redeem` naming Alice as the owner and
/// themselves as operator and receiver.
pub fn express_redeem_run(code: &Code, kind: Kind, decimals_offset: u32) -> TheftReport {
    let world = World::with(code);
    let vault = world.vault(kind, decimals_offset);
    let alice = world.user(1_000 * UNIT);
    let bob = world.user(1_000 * UNIT);
    let mallory = world.user(0);
    for who in [&alice, &bob] {
        vault.deposit(&(1_000 * UNIT), who, who, who);
    }

    let vault_before = world.balance(&vault.address);
    let shares = vault.balance(&alice);
    let rejected = match vault.try_express_redeem(&mallory, &shares, &mallory, &alice) {
        Ok(_) => None,
        Err(error) => Some(
            guard_error(error.expect("a contract error")).expect("only the guard may reject this"),
        ),
    };

    TheftReport {
        vault_before,
        vault_after: world.balance(&vault.address),
        alice_deposited: 1_000 * UNIT,
        alice_redeemable: vault.max_withdraw(&alice),
        attacker_paid_in: 0,
        attacker_got_back: world.balance(&mallory),
        rejected,
    }
}

/// Result of the emergency-exit run. All amounts are in asset base units.
#[derive(Clone, Copy, Debug)]
pub struct ExitReport {
    pub vault_before: i128,
    pub vault_after: i128,
    pub honest_deposited: i128,
    pub honest_redeemable: i128,
    pub attacker_paid_in: i128,
    pub attacker_got_back: i128,
    pub rejected: Option<GuardError>,
}

/// Alice and Bob deposit 1 000 each. Mallory deposits 2, then calls the
/// vault's `emergency_exit` with their own shares and their own signature.
pub fn emergency_exit_run(code: &Code, kind: Kind, decimals_offset: u32) -> ExitReport {
    let world = World::with(code);
    let vault = world.vault(kind, decimals_offset);
    let alice = world.user(1_000 * UNIT);
    let bob = world.user(1_000 * UNIT);
    let mallory = world.user(2 * UNIT);
    for (who, amount) in [(&alice, 1_000), (&bob, 1_000), (&mallory, 2)] {
        vault.deposit(&(amount * UNIT), who, who, who);
    }

    let vault_before = world.balance(&vault.address);
    let shares = vault.balance(&mallory);
    let rejected = match vault.try_emergency_exit(&mallory, &shares) {
        Ok(_) => None,
        Err(error) => Some(
            guard_error(error.expect("a contract error")).expect("only the guard may reject this"),
        ),
    };

    ExitReport {
        vault_before,
        vault_after: world.balance(&vault.address),
        honest_deposited: 2_000 * UNIT,
        honest_redeemable: vault.max_withdraw(&alice) + vault.max_withdraw(&bob),
        attacker_paid_in: 2 * UNIT,
        attacker_got_back: world.balance(&mallory),
        rejected,
    }
}

/// Result of the rounding run. All amounts are in asset base units.
#[derive(Clone, Copy, Debug)]
pub struct RoundingReport {
    pub victim_pays: i128,
    /// What each victim's shares are worth after all of them deposited.
    pub victim_position: i128,
    pub deposits_rejected: u32,
    pub attacker_paid_in: i128,
    pub attacker_got_back: i128,
    pub rejected: Option<GuardError>,
}

/// Shares the attacker holds before raising the price.
pub const ATTACKER_SHARES: i128 = 10;
pub const VICTIMS: u32 = 3;

/// The vault keeps OpenZeppelin's default decimals offset of 0 and only its
/// library entry points are used. Mallory takes the first shares, sends assets
/// straight to the vault until one share costs 100, then three users deposit
/// 199 each and each receive one share.
pub fn rounding_run(code: &Code, kind: Kind) -> RoundingReport {
    let world = World::with(code);
    let vault = world.vault(kind, 0);
    let price = 100 * UNIT;
    // Makes (total_assets + 1) / (total_supply + 1) exactly `price`.
    let donation = (ATTACKER_SHARES + 1) * price - ATTACKER_SHARES - 1;

    let mallory = world.user(ATTACKER_SHARES + donation);
    vault.deposit(&ATTACKER_SHARES, &mallory, &mallory, &mallory);
    world.token().transfer(&mallory, &vault.address, &donation);

    let victim_pays = 199 * UNIT;
    let mut victim = None;
    let mut deposits_rejected = 0;
    let mut rejected = None;
    for _ in 0..VICTIMS {
        let user = world.user(victim_pays);
        if let Err(error) = vault.try_deposit(&victim_pays, &user, &user, &user) {
            deposits_rejected += 1;
            rejected = guard_error(error.expect("a contract error"));
        }
        victim = Some(user);
    }
    let victim = victim.expect("at least one victim");
    let victim_position = vault.max_withdraw(&victim) + world.balance(&victim);

    vault.redeem(&ATTACKER_SHARES, &mallory, &mallory, &mallory);

    RoundingReport {
        victim_pays,
        victim_position,
        deposits_rejected,
        attacker_paid_in: ATTACKER_SHARES + donation,
        attacker_got_back: world.balance(&mallory),
        rejected,
    }
}
