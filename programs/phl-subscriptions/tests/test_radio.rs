mod common;

use {
    anchor_lang::prelude::Pubkey,
    common::*,
    phl_subscriptions::{
        accounts as ix_accounts, instruction as ix_data, uuid_hash, Plan, RadioConfig, RadioInitParams, RadioUser,
        Tier, RADIO_CONFIG_SEED, RADIO_USER_SEED, RADIO_UUID_SEED,
    },
    solana_keypair::Keypair,
    solana_signer::Signer,
};

const STARTER_MONTHLY: u64 = 99_990_000;
const PRO_MONTHLY: u64 = 199_990_000;
const MONTHLY_PERIOD: i64 = 30 * DAY;

struct Radio {
    harness: Harness,
    usdt: Pubkey,
    executive_usdt: Pubkey,
    development_usdt: Pubkey,
}

fn config() -> Pubkey {
    pda(&[RADIO_CONFIG_SEED])
}

fn user_pda(user_id: u64) -> Pubkey {
    pda(&[RADIO_USER_SEED, &user_id.to_le_bytes()])
}

fn uuid_index(external_user_id: &str) -> Pubkey {
    pda(&[RADIO_UUID_SEED, &uuid_hash(external_user_id)])
}

impl Radio {
    fn setup() -> Self {
        let mut harness = Harness::new();
        let usdt = harness.create_mint(6);
        let initialize = instruction(
            ix_data::RadioInitialize {
                params: RadioInitParams {
                    owner: harness.admin.pubkey(),
                    keeper: harness.keeper.pubkey(),
                    executive_wallet: harness.executive,
                    development_wallet: harness.development,
                    executive_share_bps: 1_000,
                },
            },
            ix_accounts::RadioInitialize {
                payer: harness.payer.pubkey(),
                config: config(),
                payment_mint: usdt,
                system_program: system(),
            },
        );
        let payer = harness.payer.insecure_clone();
        harness.send(&[initialize], &[&payer]).unwrap();
        let executive_usdt = harness.create_token_account(usdt, harness.executive, 0);
        let development_usdt = harness.create_token_account(usdt, harness.development, 0);
        Self { harness, usdt, executive_usdt, development_usdt }
    }

    fn subscriber(&mut self, balance: u64) -> (Keypair, Pubkey) {
        let keypair = self.harness.new_user();
        let source = self.harness.create_token_account(self.usdt, keypair.pubkey(), balance);
        self.harness.approve(&keypair, source, u64::MAX);
        (keypair, source)
    }

    fn payment(&self, source: Pubkey) -> ix_accounts::PaymentAccounts {
        payment_accounts(self.usdt, source, self.executive_usdt, self.development_usdt)
    }

    fn subscribe(&mut self, wallet: &Keypair, source: Pubkey, external_user_id: &str, tier: u8, plan: u8) -> Result<u64, String> {
        let next_id = self.harness.fetch::<RadioConfig>(config()).user_count + 1;
        let subscribe = instruction(
            ix_data::RadioSubscribe {
                external_user_id_hash: uuid_hash(external_user_id),
                external_user_id: external_user_id.to_string(),
                tier,
                plan,
            },
            ix_accounts::RadioSubscribe {
                wallet: wallet.pubkey(),
                config: config(),
                payment: self.payment(source),
                uuid_index: uuid_index(external_user_id),
                user: user_pda(next_id),
                system_program: system(),
            },
        );
        self.harness.send(&[subscribe], &[wallet]).map(|_| next_id)
    }

    fn process_with(&mut self, authority: &Keypair, user_id: u64, payment: ix_accounts::PaymentAccounts) -> Result<(), String> {
        let process = instruction(
            ix_data::RadioProcessPayment {},
            ix_accounts::RadioProcessPayment {
                authority: authority.pubkey(),
                config: config(),
                user: user_pda(user_id),
                payment,
            },
        );
        self.harness.send(&[process], &[authority])
    }

    fn keeper(&mut self, user_id: u64, source: Pubkey) -> Result<(), String> {
        let keeper = self.harness.keeper.insecure_clone();
        let payment = self.payment(source);
        self.process_with(&keeper, user_id, payment)
    }

    fn user_charge(&mut self, wallet: &Keypair, user_id: u64, source: Pubkey, data: impl anchor_lang::InstructionData) -> Result<(), String> {
        let charge = instruction(
            data,
            ix_accounts::RadioUserCharge {
                wallet: wallet.pubkey(),
                config: config(),
                user: user_pda(user_id),
                payment: self.payment(source),
            },
        );
        self.harness.send(&[charge], &[wallet])
    }

    fn owner(&mut self, data: impl anchor_lang::InstructionData) -> Result<(), String> {
        let admin = self.harness.admin.insecure_clone();
        let action = instruction(data, ix_accounts::RadioOwner { owner: admin.pubkey(), config: config() });
        self.harness.send(&[action], &[&admin])
    }

    fn user(&self, user_id: u64) -> RadioUser {
        self.harness.fetch::<RadioUser>(user_pda(user_id))
    }
}

#[test]
fn radio_subscribe_charges_and_keeper_renews() {
    let mut radio = Radio::setup();
    let (wallet, source) = radio.subscriber(1_000_000_000);
    let user_id = radio.subscribe(&wallet, source, "radio-uuid", 0, 0).unwrap();
    let user = radio.user(user_id);
    assert_eq!(user.paid_cycles, 1);
    assert_eq!(user.tier, Tier::Starter);
    assert_eq!(radio.harness.balance(radio.executive_usdt), 9_999_000);
    assert_eq!(radio.harness.balance(radio.development_usdt), 89_991_000);
    expect_error(radio.subscribe(&wallet, source, "radio-uuid", 0, 0).map(|_| ()), "AlreadyRegistered");
    expect_error(radio.subscribe(&wallet, source, "radio-bad-tier", 2, 0).map(|_| ()), "InvalidTier");
    let mismatched = instruction(
        ix_data::RadioSubscribe {
            external_user_id_hash: uuid_hash("radio-other"),
            external_user_id: "radio-mismatch".to_string(),
            tier: 0,
            plan: 0,
        },
        ix_accounts::RadioSubscribe {
            wallet: wallet.pubkey(),
            config: config(),
            payment: radio.payment(source),
            uuid_index: uuid_index("radio-other"),
            user: user_pda(2),
            system_program: system(),
        },
    );
    expect_error(radio.harness.send(&[mismatched], &[&wallet]), "ExternalUserIdHashMismatch");

    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 1);
    expect_error(radio.user_charge(&wallet, user_id, source, ix_data::RadioPaySelf {}), "NotDue");

    let intruder = radio.harness.new_user();
    let payment = radio.payment(source);
    expect_error(radio.process_with(&intruder, user_id, payment), "NotKeeper");

    radio.harness.warp(MONTHLY_PERIOD);
    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 2);
    assert_eq!(radio.harness.balance(source), 1_000_000_000 - 2 * STARTER_MONTHLY);

    radio.harness.warp(MONTHLY_PERIOD);
    radio.user_charge(&wallet, user_id, source, ix_data::RadioPaySelf {}).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 3);
}

#[test]
fn radio_keeper_skips_and_rejections() {
    let mut radio = Radio::setup();
    let (wallet, source) = radio.subscriber(1_000_000_000);
    let user_id = radio.subscribe(&wallet, source, "radio-skips", 0, 0).unwrap();
    radio.harness.warp(MONTHLY_PERIOD);

    radio.harness.approve(&wallet, source, STARTER_MONTHLY - 1);
    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 1);

    radio.harness.approve(&wallet, source, u64::MAX);
    radio.harness.set_token_balance(source, STARTER_MONTHLY - 1);
    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 1);
    radio.harness.set_token_balance(source, 1_000_000_000);

    let other_mint = radio.harness.create_mint(6);
    let other_source = radio.harness.create_token_account(other_mint, wallet.pubkey(), 1_000_000_000);
    let other_executive = radio.harness.create_token_account(other_mint, radio.harness.executive, 0);
    let other_development = radio.harness.create_token_account(other_mint, radio.harness.development, 0);
    let keeper = radio.harness.keeper.insecure_clone();
    let wrong_payment = payment_accounts(other_mint, other_source, other_executive, other_development);
    expect_error(radio.process_with(&keeper, user_id, wrong_payment), "WrongPaymentToken");

    let stranger_source = radio.harness.create_token_account(radio.usdt, Pubkey::new_unique(), 1_000_000_000);
    expect_error(radio.keeper(user_id, stranger_source), "InvalidWallet");

    radio.owner(ix_data::RadioPause {}).unwrap();
    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 1);
    let (late_wallet, late_source) = radio.subscriber(1_000_000_000);
    expect_error(radio.subscribe(&late_wallet, late_source, "radio-late", 0, 0).map(|_| ()), "Paused");

    radio.owner(ix_data::RadioUnpause {}).unwrap();
    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 2);

    let cancel = instruction(
        ix_data::RadioCancel {},
        ix_accounts::RadioUserAction { wallet: wallet.pubkey(), config: config(), user: user_pda(user_id) },
    );
    radio.harness.send(&[cancel], &[&wallet]).unwrap();
    radio.harness.warp(MONTHLY_PERIOD);
    radio.keeper(user_id, source).unwrap();
    assert_eq!(radio.user(user_id).paid_cycles, 2);
}

#[test]
fn radio_upgrade_charges_now_and_downgrade_waits_for_renewal() {
    let mut radio = Radio::setup();
    let (wallet, source) = radio.subscriber(1_000_000_000);
    let user_id = radio.subscribe(&wallet, source, "radio-change", 0, 0).unwrap();

    radio.user_charge(&wallet, user_id, source, ix_data::RadioChangeSubscription { tier: 1, plan: 0 }).unwrap();
    let user = radio.user(user_id);
    assert_eq!(user.tier, Tier::Pro);
    assert_eq!(user.paid_cycles, 2);
    assert_eq!(radio.harness.balance(source), 1_000_000_000 - STARTER_MONTHLY - PRO_MONTHLY);

    radio.user_charge(&wallet, user_id, source, ix_data::RadioChangeSubscription { tier: 0, plan: 0 }).unwrap();
    let user = radio.user(user_id);
    assert_eq!(user.tier, Tier::Pro);
    assert!(user.has_pending_change);
    assert_eq!(user.pending_tier, Tier::Starter);
    assert_eq!(user.pending_plan, Plan::Monthly);

    radio.harness.warp(MONTHLY_PERIOD);
    radio.keeper(user_id, source).unwrap();
    let user = radio.user(user_id);
    assert_eq!(user.tier, Tier::Starter);
    assert!(!user.has_pending_change);
    assert_eq!(user.paid_cycles, 3);
    assert_eq!(radio.harness.balance(source), 1_000_000_000 - 2 * STARTER_MONTHLY - PRO_MONTHLY);

    expect_error(
        radio.user_charge(&wallet, user_id, source, ix_data::RadioChangeSubscription { tier: 0, plan: 0 }),
        "NoChange",
    );
    let (other_wallet, other_source) = radio.subscriber(0);
    expect_error(
        radio.user_charge(&other_wallet, user_id, other_source, ix_data::RadioChangeSubscription { tier: 1, plan: 1 }),
        "NotPrimaryWallet",
    );
}

#[test]
fn radio_free_subscription_is_never_charged() {
    let mut radio = Radio::setup();
    let wallet = radio.harness.new_user();
    let source = radio.harness.create_token_account(radio.usdt, wallet.pubkey(), 1_000_000_000);
    radio.harness.approve(&wallet, source, u64::MAX);
    let admin = radio.harness.admin.insecure_clone();
    let free_for = instruction(
        ix_data::RadioSubscribeFreeFor {
            external_user_id_hash: uuid_hash("radio-free"),
            external_user_id: "radio-free".to_string(),
            wallet: wallet.pubkey(),
            tier: 1,
            plan: 1,
        },
        ix_accounts::RadioSubscribeFreeFor {
            owner: admin.pubkey(),
            config: config(),
            uuid_index: uuid_index("radio-free"),
            user: user_pda(1),
            system_program: system(),
        },
    );
    radio.harness.send(&[free_for], &[&admin]).unwrap();
    assert!(radio.user(1).is_free);

    radio.harness.warp(400 * DAY);
    radio.keeper(1, source).unwrap();
    assert_eq!(radio.user(1).paid_cycles, 0);
    assert_eq!(radio.harness.balance(source), 1_000_000_000);
}
