mod common;

use {
    anchor_lang::{prelude::Pubkey, solana_program::instruction::AccountMeta, InstructionData},
    common::*,
    phl_subscriptions::{
        accounts as ix_accounts, instruction as ix_data, uuid_hash, OfferType, Plan, ProConfig, ProConfigParams,
        ProPaymentToken, ProUser, PRO_CONFIG_SEED, PRO_DATE_OFFER_SEED, PRO_PROMO_CODE_SEED, PRO_PROMO_OFFER_SEED,
        PRO_PROMO_USAGE_SEED, PRO_TOKEN_SEED, PRO_USER_SEED, PRO_UUID_SEED, PRO_WALLET_SEED,
    },
    solana_keypair::Keypair,
    solana_signer::Signer,
};

const MONTHLY: u64 = 10_000_000;
const RECEIVER1_SHARE: u64 = 1_000_000;
const ANNUAL: u64 = 100_000_000;
const PERIOD: i64 = 30 * DAY;
const ANNUAL_PERIOD: i64 = 365 * DAY;

struct Pro {
    harness: Harness,
    usdt: Pubkey,
    phl: Pubkey,
    executive_usdt: Pubkey,
    development_usdt: Pubkey,
    executive_phl: Pubkey,
    development_phl: Pubkey,
}

struct Subscriber {
    keypair: Keypair,
    usdt_account: Pubkey,
    phl_account: Pubkey,
}

fn config() -> Pubkey {
    pda(&[PRO_CONFIG_SEED])
}

fn registry(mint: Pubkey) -> Pubkey {
    pda(&[PRO_TOKEN_SEED, mint.as_ref()])
}

fn user_pda(user_id: u64) -> Pubkey {
    pda(&[PRO_USER_SEED, &user_id.to_le_bytes()])
}

fn wallet_link(wallet: Pubkey) -> Pubkey {
    pda(&[PRO_WALLET_SEED, wallet.as_ref()])
}

fn date_offer(offer_id: u64) -> Pubkey {
    pda(&[PRO_DATE_OFFER_SEED, &offer_id.to_le_bytes()])
}

fn promo_offer(offer_id: u64) -> Pubkey {
    pda(&[PRO_PROMO_OFFER_SEED, &offer_id.to_le_bytes()])
}

impl Pro {
    fn setup() -> Self {
        let mut harness = Harness::new();
        let usdt = harness.create_mint(6);
        let phl = harness.create_mint(9);
        let admin = harness.admin.pubkey();
        let params = ProConfigParams {
            admin,
            keeper: harness.keeper.pubkey(),
            executive_wallet: harness.executive,
            development_wallet: harness.development,
            monthly_payment: MONTHLY,
            receiver1_share: RECEIVER1_SHARE,
            period: PERIOD,
            alt_token: phl,
        };
        let initialize = instruction(
            ix_data::ProInitialize { params },
            ix_accounts::ProInitialize {
                payer: harness.payer.pubkey(),
                config: config(),
                base_mint: usdt,
                base_payment_token: registry(usdt),
                system_program: system(),
            },
        );
        let add_phl = instruction(
            ix_data::ProAddPaymentToken { is_base: false },
            ix_accounts::ProAddPaymentToken {
                admin,
                config: config(),
                mint: phl,
                payment_token: registry(phl),
                system_program: system(),
            },
        );
        let annual = instruction(
            ix_data::ProSetAnnualPlan { annual_payment: ANNUAL, annual_period: ANNUAL_PERIOD },
            ix_accounts::ProAdmin { admin, config: config() },
        );
        let payer = harness.payer.insecure_clone();
        let admin_keypair = harness.admin.insecure_clone();
        harness.send(&[initialize, add_phl, annual], &[&payer, &admin_keypair]).unwrap();
        let executive_usdt = harness.create_token_account(usdt, harness.executive, 0);
        let development_usdt = harness.create_token_account(usdt, harness.development, 0);
        let executive_phl = harness.create_token_account(phl, harness.executive, 0);
        let development_phl = harness.create_token_account(phl, harness.development, 0);
        Self { harness, usdt, phl, executive_usdt, development_usdt, executive_phl, development_phl }
    }

    fn subscriber(&mut self, usdt_balance: u64, phl_balance: u64) -> Subscriber {
        let keypair = self.harness.new_user();
        let usdt_account = self.harness.create_token_account(self.usdt, keypair.pubkey(), usdt_balance);
        let phl_account = self.harness.create_token_account(self.phl, keypair.pubkey(), phl_balance);
        self.harness.approve(&keypair, usdt_account, u64::MAX);
        self.harness.approve(&keypair, phl_account, u64::MAX);
        Subscriber { keypair, usdt_account, phl_account }
    }

    fn payment(&self, mint: Pubkey, source: Pubkey) -> ix_accounts::PaymentAccounts {
        if mint == self.usdt {
            payment_accounts(mint, source, self.executive_usdt, self.development_usdt)
        } else {
            payment_accounts(mint, source, self.executive_phl, self.development_phl)
        }
    }

    fn register(
        &mut self,
        subscriber: &Subscriber,
        external_user_id: &str,
        plan: u8,
        mint: Pubkey,
        offers: &[Pubkey],
    ) -> Result<u64, String> {
        let next_id = self.harness.fetch::<ProConfig>(config()).user_counter + 1;
        let wallet = subscriber.keypair.pubkey();
        let source = if mint == self.usdt { subscriber.usdt_account } else { subscriber.phl_account };
        let mut register = instruction(
            ix_data::ProRegister {
                external_user_id_hash: uuid_hash(external_user_id),
                external_user_id: external_user_id.to_string(),
                plan,
            },
            ix_accounts::ProRegister {
                wallet,
                config: config(),
                payment: self.payment(mint, source),
                payment_token: registry(mint),
                uuid_index: pda(&[PRO_UUID_SEED, &uuid_hash(external_user_id)]),
                user: user_pda(next_id),
                wallet_link: wallet_link(wallet),
                free_uuid: None,
                free_wallet: None,
                system_program: system(),
            },
        );
        register.accounts.extend(offers.iter().map(|offer| AccountMeta::new_readonly(*offer, false)));
        self.harness.send(&[register], &[&subscriber.keypair]).map(|_| next_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn process(
        &mut self,
        authority: &Keypair,
        user_id: u64,
        mint: Pubkey,
        source: Pubkey,
        volatile_token: Pubkey,
        per_user_amount: u64,
        promo: Option<Pubkey>,
    ) -> Result<(), String> {
        let owner = self.harness.token_account(source).owner;
        let process = instruction(
            ix_data::ProProcessPayment { volatile_token, per_user_amount },
            ix_accounts::ProProcessPayment {
                authority: authority.pubkey(),
                config: config(),
                payment: self.payment(mint, source),
                payment_token: registry(mint),
                wallet_link: wallet_link(owner),
                user: user_pda(user_id),
                date_offer: None,
                promo_offer: promo,
            },
        );
        self.harness.send(&[process], &[authority])
    }

    fn keeper_usdt(&mut self, user_id: u64, subscriber: &Subscriber) -> Result<(), String> {
        let keeper = self.harness.keeper.insecure_clone();
        self.process(&keeper, user_id, self.usdt, subscriber.usdt_account, Pubkey::default(), 0, None)
    }

    fn user_action(&mut self, subscriber: &Subscriber, data: impl anchor_lang::InstructionData) -> Result<(), String> {
        let wallet = subscriber.keypair.pubkey();
        let link = wallet_link(wallet);
        let user_id = self.harness.fetch::<phl_subscriptions::ProWalletLink>(link).user_id;
        let action = instruction(
            data,
            ix_accounts::ProUserAction { wallet, config: config(), wallet_link: link, user: user_pda(user_id) },
        );
        self.harness.send(&[action], &[&subscriber.keypair])
    }

    fn user(&self, user_id: u64) -> ProUser {
        self.harness.fetch::<ProUser>(user_pda(user_id))
    }
}

#[test]
fn pro_monthly_keeper_renewal_lapse_and_resume() {
    let mut pro = Pro::setup();
    let subscriber = pro.subscriber(100_000_000, 0);
    let user_id = pro.register(&subscriber, "uuid-monthly", 0, pro.usdt, &[]).unwrap();
    let user = pro.user(user_id);
    assert!(user.active);
    assert_eq!(user.paid_cycles, 0);
    assert_eq!(pro.harness.balance(subscriber.usdt_account), 100_000_000);

    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 0);

    let intruder = pro.harness.new_user();
    let result = pro.process(&intruder, user_id, pro.usdt, subscriber.usdt_account, Pubkey::default(), 0, None);
    expect_error(result, "Unauthorized");

    let pay_self = instruction(
        ix_data::ProPaySelf { per_user_amount: 0 },
        ix_accounts::ProCharge {
            wallet: subscriber.keypair.pubkey(),
            config: config(),
            wallet_link: wallet_link(subscriber.keypair.pubkey()),
            user: user_pda(user_id),
            payment: pro.payment(pro.usdt, subscriber.usdt_account),
            payment_token: registry(pro.usdt),
            date_offer: None,
            promo_offer: None,
        },
    );
    expect_error(pro.harness.send(&[pay_self.clone()], &[&subscriber.keypair]), "NotDue");

    pro.harness.warp(PERIOD);
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 1);
    assert_eq!(pro.user(user_id).last_payment_timestamp, pro.harness.now());
    assert_eq!(pro.harness.balance(pro.executive_usdt), 1_000_000);
    assert_eq!(pro.harness.balance(pro.development_usdt), 9_000_000);
    assert_eq!(pro.harness.balance(subscriber.usdt_account), 90_000_000);

    pro.harness.warp(PERIOD);
    pro.harness.approve(&subscriber.keypair, subscriber.usdt_account, MONTHLY - 1);
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 1);

    pro.harness.approve(&subscriber.keypair, subscriber.usdt_account, u64::MAX);
    pro.harness.set_token_balance(subscriber.usdt_account, MONTHLY - 1);
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 1);

    pro.harness.set_token_balance(subscriber.usdt_account, 90_000_000);
    pro.harness.send(&[pay_self], &[&subscriber.keypair]).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 2);

    pro.user_action(&subscriber, ix_data::ProCancel {}).unwrap();
    expect_error(pro.user_action(&subscriber, ix_data::ProCancel {}), "AlreadyInactive");
    pro.harness.warp(PERIOD);
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 2);

    pro.user_action(&subscriber, ix_data::ProResume {}).unwrap();
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 3);
    assert_eq!(pro.harness.balance(subscriber.usdt_account), 70_000_000);
}

#[test]
fn pro_annual_register_applies_date_offer_and_bonus_month() {
    let mut pro = Pro::setup();
    let start = pro.harness.now() - 1;
    let admin = pro.harness.admin.insecure_clone();
    let create_offer = instruction(
        ix_data::ProCreateDateOffer {
            start_timestamp: start,
            end_timestamp: start + DAY,
            discount_percent: 50,
            discounted_payments: 1,
            description: "launch".to_string(),
        },
        ix_accounts::ProCreateDateOffer {
            admin: admin.pubkey(),
            config: config(),
            offer: date_offer(1),
            system_program: system(),
        },
    );
    pro.harness.send(&[create_offer], &[&admin]).unwrap();

    let subscriber = pro.subscriber(200_000_000, 0);
    let registered_at = pro.harness.now();
    let user_id = pro.register(&subscriber, "uuid-annual", 1, pro.usdt, &[date_offer(1)]).unwrap();
    let user = pro.user(user_id);
    assert_eq!(user.plan, Plan::Annual);
    assert_eq!(user.paid_cycles, 1);
    assert_eq!(user.offer_type, OfferType::None);
    assert_eq!(user.last_payment_timestamp, registered_at + PERIOD);
    assert_eq!(pro.harness.balance(subscriber.usdt_account), 150_000_000);
    assert_eq!(pro.harness.balance(pro.executive_usdt), 5_000_000);
    assert_eq!(pro.harness.balance(pro.development_usdt), 45_000_000);

    pro.harness.warp(PERIOD + ANNUAL_PERIOD - 1);
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 1);
    pro.harness.warp(1);
    pro.keeper_usdt(user_id, &subscriber).unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 2);
    assert_eq!(pro.harness.balance(subscriber.usdt_account), 50_000_000);

    let broke = pro.subscriber(ANNUAL - 1, 0);
    let result = pro.register(&broke, "uuid-broke", 1, pro.usdt, &[]);
    expect_error(result.map(|_| ()), "insufficient funds");
}

#[test]
fn pro_promo_code_on_volatile_token_and_wrong_token() {
    let mut pro = Pro::setup();
    let admin = pro.harness.admin.insecure_clone();
    let code = "PHIL20";
    let create_promo = instruction(
        ix_data::ProCreatePromoOffer {
            promo_code_hash: uuid_hash(code),
            discount_percent: 20,
            discounted_payments: 2,
            max_uses: 1,
            description: "promo".to_string(),
        },
        ix_accounts::ProCreatePromoOffer {
            admin: admin.pubkey(),
            config: config(),
            code_index: pda(&[PRO_PROMO_CODE_SEED, &uuid_hash(code)]),
            offer: promo_offer(1),
            system_program: system(),
        },
    );
    pro.harness.send(&[create_promo], &[&admin]).unwrap();

    let subscriber = pro.subscriber(50_000_000, 10_000_000_000);
    let user_id = pro.register(&subscriber, "uuid-phl", 0, pro.phl, &[]).unwrap();
    let use_promo = |pro: &mut Pro, subscriber: &Subscriber, user_id: u64| {
        let wallet = subscriber.keypair.pubkey();
        let promo = instruction(
            ix_data::ProUsePromoCode { promo_code_hash: uuid_hash(code) },
            ix_accounts::ProUsePromoCode {
                wallet,
                wallet_link: wallet_link(wallet),
                user: user_pda(user_id),
                code_index: pda(&[PRO_PROMO_CODE_SEED, &uuid_hash(code)]),
                offer: promo_offer(1),
                usage: pda(&[PRO_PROMO_USAGE_SEED, &user_id.to_le_bytes(), &uuid_hash(code)]),
                system_program: system(),
            },
        );
        pro.harness.send(&[promo], &[&subscriber.keypair])
    };
    use_promo(&mut pro, &subscriber, user_id).unwrap();
    assert_eq!(pro.user(user_id).offer_type, OfferType::Promo);

    let second = pro.subscriber(0, 0);
    let second_id = pro.register(&second, "uuid-second", 0, pro.usdt, &[]).unwrap();
    expect_error(use_promo(&mut pro, &second, second_id), "InvalidOrExpiredPromoCode");

    pro.harness.warp(PERIOD);
    let keeper = pro.harness.keeper.insecure_clone();
    let result = pro.process(&keeper, user_id, pro.usdt, subscriber.usdt_account, Pubkey::default(), 0, None);
    expect_error(result, "WrongPaymentToken");

    let result = pro.process(&keeper, user_id, pro.phl, subscriber.phl_account, pro.phl, 1_000_000_000, None);
    expect_error(result, "ActiveOfferAccountMissing");

    pro.process(&keeper, user_id, pro.phl, subscriber.phl_account, pro.phl, 1_000_000_000, Some(promo_offer(1)))
        .unwrap();
    let user = pro.user(user_id);
    assert_eq!(user.paid_cycles, 1);
    assert_eq!(user.remaining_discounted_payments, 1);
    assert_eq!(pro.harness.balance(pro.executive_phl), 80_000_000);
    assert_eq!(pro.harness.balance(pro.development_phl), 720_000_000);
    assert_eq!(pro.harness.fetch::<ProPaymentToken>(registry(pro.phl)).last_alt_amount, 1_000_000_000);

    pro.harness.warp(PERIOD);
    pro.process(&keeper, user_id, pro.phl, subscriber.phl_account, Pubkey::default(), 0, Some(promo_offer(1)))
        .unwrap();
    assert_eq!(pro.user(user_id).paid_cycles, 1);
    assert_eq!(pro.user(user_id).remaining_discounted_payments, 1);
}

#[test]
fn pro_multi_wallet_link_primary_and_unlink() {
    let mut pro = Pro::setup();
    let owner = pro.subscriber(0, 0);
    let user_id = pro.register(&owner, "uuid-multi", 0, pro.usdt, &[]).unwrap();
    let second = pro.subscriber(0, 0);
    let second_wallet = second.keypair.pubkey();
    let owner_wallet = owner.keypair.pubkey();
    let pending = pda(&[
        phl_subscriptions::PRO_PENDING_LINK_SEED,
        &user_id.to_le_bytes(),
        second_wallet.as_ref(),
    ]);
    let link = instruction(
        ix_data::ProLinkWallet { external_user_id_hash: uuid_hash("uuid-multi") },
        ix_accounts::ProLinkWallet {
            wallet: second_wallet,
            wallet_link: wallet_link(second_wallet),
            uuid_index: pda(&[PRO_UUID_SEED, &uuid_hash("uuid-multi")]),
            user: user_pda(user_id),
            pending_link: pending,
            system_program: system(),
        },
    );
    assert!(pro.harness.send(&[link.clone()], &[&second.keypair]).is_err());

    let approve = instruction(
        ix_data::ProApproveWalletLink { new_wallet: second_wallet },
        ix_accounts::ProApproveWalletLink {
            wallet: owner_wallet,
            wallet_link: wallet_link(owner_wallet),
            new_wallet_link: wallet_link(second_wallet),
            pending_link: pending,
            system_program: system(),
        },
    );
    pro.harness.send(&[approve], &[&owner.keypair]).unwrap();
    pro.harness.send(&[link.clone()], &[&second.keypair]).unwrap();
    assert_eq!(pro.user(user_id).wallet_count, 2);
    expect_error(pro.harness.send(&[link], &[&second.keypair]), "WalletAlreadyLinked");

    let manage = |data: Vec<u8>, signer: Pubkey, target: Pubkey| {
        anchor_lang::solana_program::instruction::Instruction::new_with_bytes(
            phl_subscriptions::id(),
            &data,
            anchor_lang::ToAccountMetas::to_account_metas(
                &ix_accounts::ProManageWallet {
                    wallet: signer,
                    wallet_link: wallet_link(signer),
                    user: user_pda(user_id),
                    target_link: wallet_link(target),
                },
                None,
            ),
        )
    };
    let set_primary = manage(ix_data::ProSetPrimaryWallet { target_wallet: second_wallet }.data(), owner_wallet, second_wallet);
    pro.harness.send(&[set_primary], &[&owner.keypair]).unwrap();
    assert_eq!(pro.user(user_id).primary_wallet, second_wallet);

    let unlink_primary = manage(ix_data::ProUnlinkWallet { target_wallet: second_wallet }.data(), owner_wallet, second_wallet);
    expect_error(pro.harness.send(&[unlink_primary], &[&owner.keypair]), "CannotRemovePrimary");

    let unlink_owner = manage(ix_data::ProUnlinkWallet { target_wallet: owner_wallet }.data(), second_wallet, owner_wallet);
    pro.harness.send(&[unlink_owner], &[&second.keypair]).unwrap();
    assert_eq!(pro.user(user_id).wallet_count, 1);
    assert_eq!(pro.harness.fetch::<phl_subscriptions::ProWalletLink>(wallet_link(owner_wallet)).user_id, 0);
}
