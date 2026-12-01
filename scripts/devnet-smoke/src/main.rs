use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_instruction, system_program},
        AccountDeserialize, AnchorDeserialize, Discriminator, InstructionData, ToAccountMetas,
    },
    anchor_spl::{
        associated_token::{
            get_associated_token_address, get_associated_token_address_with_program_id,
            spl_associated_token_account::instruction::create_associated_token_account_idempotent,
        },
        token::spl_token,
        token_2022::spl_token_2022,
    },
    base64::{engine::general_purpose::STANDARD as BASE64, Engine},
    solana_commitment_config::CommitmentConfig,
    solana_keypair::{read_keypair_file, write_keypair_file, Keypair},
    solana_rpc_client::rpc_client::RpcClient,
    solana_rpc_client_api::response::RpcSimulateTransactionResult,
    solana_sdk_ids::{ed25519_program, sysvar},
    solana_signer::Signer,
    solana_transaction::Transaction,
    std::{fmt::Debug, sync::OnceLock, thread::sleep, time::Duration},
};

const PHL: u64 = 1_000_000_000;
const USDT: u64 = 1_000_000;
const PHL_DECIMALS: u8 = 9;
const USDT_DECIMALS: u8 = 6;
const DAY: i64 = 86_400;
const SALE_MIN_PRICE_E18: u128 = 1_000_000_000_000_000;
const SALE_PRICE_E18: u128 = 10_000_000_000_000_000;
const SALE_MAX_USDT_PER_TX: u64 = 10_000 * USDT;
const POOL_BUY_FEE_PIPS: u32 = 10_000;
const POOL_SELL_FLOOR_PIPS: u32 = 250_000;
const POOL_SELL_AT_CAP_PIPS: u32 = 350_000;
const POOL_MINIMUM_SELL: u64 = 1_000 * PHL;
const POOL_DAILY_CAP: u64 = 10_000 * PHL;
const POOL_CAP_DURATION: i64 = 30 * DAY;
const MEMBERSHIP_TRANSFER_LOCK: i64 = 30 * DAY;
const MEMBERSHIP_TIER: u8 = 1;
const MEMBERSHIP_TIER_PRICE: u64 = 200 * USDT;
const PRO_MONTHLY_PAYMENT: u64 = 10 * USDT;
const PRO_EXECUTIVE_SHARE: u64 = USDT;
const PRO_PERIOD: i64 = 30 * DAY;
const RADIO_EXECUTIVE_SHARE_BPS: u64 = 1_000;
const RADIO_STARTER_MONTHLY: u64 = 99_990_000;
const SUBSCRIBER_LAMPORTS: u64 = 50_000_000;
const SUBSCRIBER_USDT: u64 = MEMBERSHIP_TIER_PRICE + RADIO_STARTER_MONTHLY + 10 * USDT;

static RPC_URL: OnceLock<String> = OnceLock::new();

fn expect<T, E: Debug>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| {
        let detail = format!("{error:#?}").replace(RPC_URL.get().unwrap().as_str(), "<rpc>");
        panic!("{step} failed: {detail}")
    })
}

fn home_path(relative: &str) -> String {
    format!("{}/{relative}", std::env::var("HOME").unwrap())
}

struct Devnet {
    rpc: RpcClient,
    payer: Keypair,
    quote_signer: Keypair,
    kyc_signer: Keypair,
    phl_mint: Pubkey,
    usdt_mint: Pubkey,
    dev_usdt_secondary: Pubkey,
}

impl Devnet {
    fn connect() -> Self {
        let url = expect(std::fs::read_to_string(home_path(".config/solana/devnet-rpc.txt")), "read rpc url");
        RPC_URL.set(url.trim().to_string()).unwrap();
        let deployment: serde_json::Value = expect(
            serde_json::from_str(include_str!("../../../deployments/devnet.json")),
            "parse deployments/devnet.json",
        );
        let address = |key: &str| deployment[key].as_str().unwrap().parse::<Pubkey>().unwrap();
        Devnet {
            rpc: RpcClient::new_with_commitment(RPC_URL.get().unwrap().clone(), CommitmentConfig::confirmed()),
            payer: expect(read_keypair_file(home_path(".config/solana/id.json")), "read payer"),
            quote_signer: expect(read_keypair_file(home_path(".config/solana/phl-sale-quote-signer.json")), "read quote signer"),
            kyc_signer: expect(read_keypair_file(home_path(".config/solana/phl-membership-kyc-signer.json")), "read kyc signer"),
            phl_mint: address("phl_mint"),
            usdt_mint: address("usdt_mint"),
            dev_usdt_secondary: address("dev_usdt_secondary"),
        }
    }

    fn transaction(&self, instructions: &[Instruction], extra_signers: &[&Keypair]) -> Transaction {
        let blockhash = expect(self.rpc.get_latest_blockhash(), "blockhash");
        let mut signers = vec![&self.payer];
        signers.extend_from_slice(extra_signers);
        Transaction::new_signed_with_payer(instructions, Some(&self.payer.pubkey()), &signers, blockhash)
    }

    fn send(&self, step: &str, instructions: &[Instruction], extra_signers: &[&Keypair]) {
        let transaction = self.transaction(instructions, extra_signers);
        let signature = expect(self.rpc.send_and_confirm_transaction(&transaction), step);
        println!("{step}: {signature}");
    }

    fn simulate(&self, step: &str, instructions: &[Instruction], extra_signers: &[&Keypair]) -> RpcSimulateTransactionResult {
        expect(self.rpc.simulate_transaction(&self.transaction(instructions, extra_signers)), step).value
    }

    fn simulate_return<T: AnchorDeserialize>(&self, step: &str, instruction: Instruction) -> T {
        let simulation = self.simulate(step, &[instruction], &[]);
        let return_data = simulation.return_data.unwrap_or_else(|| panic!("{step}: no return data, logs {:#?}", simulation.logs));
        T::try_from_slice(&expect(BASE64.decode(return_data.data.0), step)).unwrap()
    }

    fn exists(&self, address: &Pubkey) -> bool {
        expect(self.rpc.get_account_with_commitment(address, CommitmentConfig::confirmed()), "get account").value.is_some()
    }

    fn account<T: AccountDeserialize>(&self, address: &Pubkey) -> T {
        T::try_deserialize(&mut expect(self.rpc.get_account_data(address), "get account data").as_slice()).unwrap()
    }

    fn balance(&self, token_account: &Pubkey) -> u64 {
        expect(self.rpc.get_token_account_balance(token_account), "token balance").amount.parse().unwrap()
    }

    fn chain_time(&self) -> i64 {
        let clock = expect(self.rpc.get_account_data(&sysvar::clock::ID), "clock");
        i64::from_le_bytes(clock[32..40].try_into().unwrap())
    }

    fn payer_ata(&self, mint: &Pubkey) -> Pubkey {
        get_associated_token_address(&self.payer.pubkey(), mint)
    }

    fn transfer_tokens(&self, mint: &Pubkey, decimals: u8, destination: &Pubkey, amount: u64) -> Instruction {
        expect(
            spl_token::instruction::transfer_checked(
                &spl_token::ID,
                &self.payer_ata(mint),
                mint,
                destination,
                &self.payer.pubkey(),
                &[],
                amount,
                decimals,
            ),
            "transfer instruction",
        )
    }
}

fn instruction(program_id: Pubkey, data: impl InstructionData, accounts: impl ToAccountMetas) -> Instruction {
    Instruction::new_with_bytes(program_id, &data.data(), accounts.to_account_metas(None))
}

fn pda(seeds: &[&[u8]], program_id: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(seeds, program_id).0
}

fn airdrop_config() -> Pubkey {
    pda(&[phl_airdrop::CONFIG_SEED], &phl_airdrop::id())
}

fn sale_config() -> Pubkey {
    pda(&[phl_sale::CONFIG_SEED], &phl_sale::id())
}

struct PoolAddresses {
    pool: Pubkey,
    phl_vault: Pubkey,
    usdt_vault: Pubkey,
}

fn pool_addresses(devnet: &Devnet) -> PoolAddresses {
    let pool = pda(&[phl_pool::POOL_SEED, devnet.phl_mint.as_ref(), devnet.usdt_mint.as_ref()], &phl_pool::id());
    PoolAddresses {
        pool,
        phl_vault: pda(&[phl_pool::VAULT_SEED, pool.as_ref(), devnet.phl_mint.as_ref()], &phl_pool::id()),
        usdt_vault: pda(&[phl_pool::VAULT_SEED, pool.as_ref(), devnet.usdt_mint.as_ref()], &phl_pool::id()),
    }
}

fn membership_pda(seeds: &[&[u8]]) -> Pubkey {
    pda(seeds, &phl_membership::id())
}

fn membership_config() -> Pubkey {
    membership_pda(&[phl_membership::CONFIG_SEED])
}

fn subscriptions_pda(seeds: &[&[u8]]) -> Pubkey {
    pda(seeds, &phl_subscriptions::id())
}

fn subscriptions_delegate() -> Pubkey {
    subscriptions_pda(&[phl_subscriptions::DELEGATE_SEED])
}

fn pro_config() -> Pubkey {
    subscriptions_pda(&[phl_subscriptions::PRO_CONFIG_SEED])
}

fn pro_payment_token(mint: &Pubkey) -> Pubkey {
    subscriptions_pda(&[phl_subscriptions::PRO_TOKEN_SEED, mint.as_ref()])
}

fn radio_config() -> Pubkey {
    subscriptions_pda(&[phl_subscriptions::RADIO_CONFIG_SEED])
}

fn init_membership(devnet: &Devnet) {
    let owner = devnet.payer.pubkey();
    if devnet.exists(&membership_config()) {
        println!("phl_membership already initialized: {}", membership_config());
        return;
    }
    devnet.send(
        "phl_membership initialize + add USDT 1:1 + fee recipient",
        &[
            instruction(
                phl_membership::id(),
                phl_membership::instruction::Initialize {
                    treasury: owner,
                    kyc_signer: devnet.kyc_signer.pubkey(),
                    transfer_lock_duration: MEMBERSHIP_TRANSFER_LOCK,
                },
                phl_membership::accounts::Initialize { owner, config: membership_config(), system_program: system_program::ID },
            ),
            instruction(
                phl_membership::id(),
                phl_membership::instruction::AddPaymentToken { price_usd_e8: 0 },
                phl_membership::accounts::AddPaymentToken {
                    owner,
                    config: membership_config(),
                    payment_mint: devnet.usdt_mint,
                    payment_token: membership_pda(&[phl_membership::PAYMENT_TOKEN_SEED, devnet.usdt_mint.as_ref()]),
                    vault: get_associated_token_address(&membership_config(), &devnet.usdt_mint),
                    payment_token_program: spl_token::ID,
                    associated_token_program: anchor_spl::associated_token::ID,
                    system_program: system_program::ID,
                },
            ),
            instruction(
                phl_membership::id(),
                phl_membership::instruction::SetFeeRecipient { fee_recipient: owner },
                phl_membership::accounts::OwnerConfig { owner, config: membership_config() },
            ),
        ],
        &[],
    );
}

fn init_subscriptions(devnet: &Devnet) {
    let admin = devnet.payer.pubkey();
    if devnet.exists(&pro_config()) {
        println!("phl_subscriptions PRO already initialized: {}", pro_config());
    } else {
        devnet.send(
            "phl_subscriptions pro_initialize (USDT base) + PHL alt token",
            &[
                instruction(
                    phl_subscriptions::id(),
                    phl_subscriptions::instruction::ProInitialize {
                        params: phl_subscriptions::ProConfigParams {
                            admin,
                            keeper: admin,
                            executive_wallet: admin,
                            development_wallet: admin,
                            monthly_payment: PRO_MONTHLY_PAYMENT,
                            receiver1_share: PRO_EXECUTIVE_SHARE,
                            period: PRO_PERIOD,
                            alt_token: devnet.phl_mint,
                        },
                    },
                    phl_subscriptions::accounts::ProInitialize {
                        payer: admin,
                        config: pro_config(),
                        base_mint: devnet.usdt_mint,
                        base_payment_token: pro_payment_token(&devnet.usdt_mint),
                        system_program: system_program::ID,
                    },
                ),
                instruction(
                    phl_subscriptions::id(),
                    phl_subscriptions::instruction::ProAddPaymentToken { is_base: false },
                    phl_subscriptions::accounts::ProAddPaymentToken {
                        admin,
                        config: pro_config(),
                        mint: devnet.phl_mint,
                        payment_token: pro_payment_token(&devnet.phl_mint),
                        system_program: system_program::ID,
                    },
                ),
            ],
            &[],
        );
    }
    if devnet.exists(&radio_config()) {
        println!("phl_subscriptions Radio already initialized: {}", radio_config());
    } else {
        devnet.send(
            "phl_subscriptions radio_initialize (USDT)",
            &[instruction(
                phl_subscriptions::id(),
                phl_subscriptions::instruction::RadioInitialize {
                    params: phl_subscriptions::RadioInitParams {
                        owner: admin,
                        keeper: admin,
                        executive_wallet: admin,
                        development_wallet: admin,
                        executive_share_bps: RADIO_EXECUTIVE_SHARE_BPS,
                    },
                },
                phl_subscriptions::accounts::RadioInitialize {
                    payer: admin,
                    config: radio_config(),
                    payment_mint: devnet.usdt_mint,
                    system_program: system_program::ID,
                },
            )],
            &[],
        );
    }
    println!("membership config {}", membership_config());
    println!("pro config {} radio config {} delegate {}", pro_config(), radio_config(), subscriptions_delegate());
}

fn skipped_event<E: Discriminator + AnchorDeserialize>(simulation: &RpcSimulateTransactionResult) -> Option<E> {
    simulation.logs.iter().flatten().find_map(|line| {
        let bytes = BASE64.decode(line.strip_prefix("Program data: ")?).ok()?;
        let payload = bytes.strip_prefix(E::DISCRIMINATOR)?;
        E::try_from_slice(payload).ok()
    })
}

fn smoke_membership(devnet: &Devnet, subscriber: &Keypair) {
    let buyer = subscriber.pubkey();
    let config: phl_membership::Config = devnet.account(&membership_config());
    let id_bytes = config.next_membership_id.to_le_bytes();
    let certificate_mint = membership_pda(&[phl_membership::CERTIFICATE_MINT_SEED, &id_bytes]);
    let buyer_certificate = get_associated_token_address_with_program_id(&buyer, &certificate_mint, &spl_token_2022::ID);
    let buyer_usdt = get_associated_token_address(&buyer, &devnet.usdt_mint);
    let treasury_usdt = devnet.payer_ata(&devnet.usdt_mint);
    let expires_at = devnet.chain_time() + 600;
    let message = phl_membership::kyc::kyc_message(&buyer, expires_at);
    let treasury_before = devnet.balance(&treasury_usdt);
    let buyer_before = devnet.balance(&buyer_usdt);

    devnet.send(
        &format!("membership purchase_membership_with_kyc #{} tier {MEMBERSHIP_TIER}", config.next_membership_id),
        &[
            ed25519_instruction(&devnet.kyc_signer, &message),
            instruction(
                phl_membership::id(),
                phl_membership::instruction::PurchaseMembershipWithKyc {
                    tier: MEMBERSHIP_TIER,
                    max_payment: MEMBERSHIP_TIER_PRICE,
                    referrer: None,
                    kyc_expires_at: Some(expires_at),
                },
                phl_membership::accounts::PurchaseMembershipWithKyc {
                    buyer,
                    config: membership_config(),
                    member: membership_pda(&[phl_membership::MEMBER_SEED, buyer.as_ref()]),
                    membership: membership_pda(&[phl_membership::MEMBERSHIP_SEED, &id_bytes]),
                    payment_token: membership_pda(&[phl_membership::PAYMENT_TOKEN_SEED, devnet.usdt_mint.as_ref()]),
                    payment_mint: devnet.usdt_mint,
                    buyer_payment_token: buyer_usdt,
                    payouts: phl_membership::accounts::PayoutAccounts {
                        treasury_token: treasury_usdt,
                        referrer_l1_token: None,
                        referrer_l2_token: None,
                        fee_token: None,
                    },
                    referral: phl_membership::accounts::ReferralAccounts {
                        referrer_l1_member: None,
                        referrer_l1_membership: None,
                        referrer_l2_member: None,
                        referrer_l2_membership: None,
                    },
                    certificate_mint,
                    certificate: membership_pda(&[phl_membership::CERTIFICATE_SEED, &id_bytes]),
                    buyer_certificate_token: buyer_certificate,
                    instructions_sysvar: sysvar::instructions::ID,
                    payment_token_program: spl_token::ID,
                    certificate_token_program: spl_token_2022::ID,
                    associated_token_program: anchor_spl::associated_token::ID,
                    system_program: system_program::ID,
                },
            ),
        ],
        &[subscriber],
    );
    assert_eq!(devnet.balance(&buyer_certificate), 1);
    assert_eq!(devnet.balance(&treasury_usdt), treasury_before + MEMBERSHIP_TIER_PRICE);
    assert_eq!(devnet.balance(&buyer_usdt), buyer_before - MEMBERSHIP_TIER_PRICE);
    println!("  certificate mint {certificate_mint}: buyer holds 1, treasury +{MEMBERSHIP_TIER_PRICE} USDT base units");

    let recipient = Keypair::new().pubkey();
    let recipient_certificate = get_associated_token_address_with_program_id(&recipient, &certificate_mint, &spl_token_2022::ID);
    let direct_transfer = devnet.simulate(
        "membership direct certificate transfer",
        &[
            create_associated_token_account_idempotent(&devnet.payer.pubkey(), &recipient, &certificate_mint, &spl_token_2022::ID),
            expect(
                spl_token_2022::instruction::transfer_checked(
                    &spl_token_2022::ID,
                    &buyer_certificate,
                    &certificate_mint,
                    &recipient_certificate,
                    &buyer,
                    &[],
                    1,
                    0,
                ),
                "certificate transfer instruction",
            ),
        ],
        &[subscriber],
    );
    let rejection = direct_transfer.logs.iter().flatten().find(|line| line.contains("Transfer is disabled for this mint"));
    assert!(direct_transfer.err.is_some() && rejection.is_some(), "direct transfer was not rejected: {:#?}", direct_transfer.logs);
    println!("  direct transfer_checked rejected in simulation: {:?} / {}", direct_transfer.err.unwrap(), rejection.unwrap());
}

fn subscription_payment(devnet: &Devnet, source: Pubkey) -> phl_subscriptions::accounts::PaymentAccounts {
    phl_subscriptions::accounts::PaymentAccounts {
        mint: devnet.usdt_mint,
        source,
        executive_destination: devnet.payer_ata(&devnet.usdt_mint),
        development_destination: devnet.dev_usdt_secondary,
        delegate: subscriptions_delegate(),
        token_program: spl_token::ID,
    }
}

fn smoke_pro(devnet: &Devnet, subscriber: &Keypair) {
    let wallet = subscriber.pubkey();
    let source = get_associated_token_address(&wallet, &devnet.usdt_mint);
    let config: phl_subscriptions::ProConfig = devnet.account(&pro_config());
    let user_id = config.user_counter + 1;
    let user = subscriptions_pda(&[phl_subscriptions::PRO_USER_SEED, &user_id.to_le_bytes()]);
    let wallet_link = subscriptions_pda(&[phl_subscriptions::PRO_WALLET_SEED, wallet.as_ref()]);
    let external_user_id = format!("devnet-smoke-pro-{wallet}");
    let external_user_id_hash = phl_subscriptions::uuid_hash(&external_user_id);
    let source_before = devnet.balance(&source);
    let allowance = PRO_MONTHLY_PAYMENT + RADIO_STARTER_MONTHLY;

    devnet.send(
        &format!("pro approve delegate {allowance} + pro_register monthly user #{user_id}"),
        &[
            expect(
                spl_token::instruction::approve(&spl_token::ID, &source, &subscriptions_delegate(), &wallet, &[], allowance),
                "approve instruction",
            ),
            instruction(
                phl_subscriptions::id(),
                phl_subscriptions::instruction::ProRegister { external_user_id_hash, external_user_id, plan: 0 },
                phl_subscriptions::accounts::ProRegister {
                    wallet,
                    config: pro_config(),
                    payment: subscription_payment(devnet, source),
                    payment_token: pro_payment_token(&devnet.usdt_mint),
                    uuid_index: subscriptions_pda(&[phl_subscriptions::PRO_UUID_SEED, &external_user_id_hash]),
                    user,
                    wallet_link,
                    free_uuid: None,
                    free_wallet: None,
                    system_program: system_program::ID,
                },
            ),
        ],
        &[subscriber],
    );
    let registered: phl_subscriptions::ProUser = devnet.account(&user);
    assert!(registered.active);
    assert_eq!(registered.paid_cycles, 0);
    assert_eq!(devnet.balance(&source), source_before);
    println!("  registered active, paid_cycles 0, no charge at monthly register");

    let process = instruction(
        phl_subscriptions::id(),
        phl_subscriptions::instruction::ProProcessPayment { volatile_token: Pubkey::default(), per_user_amount: 0 },
        phl_subscriptions::accounts::ProProcessPayment {
            authority: devnet.payer.pubkey(),
            config: pro_config(),
            payment: subscription_payment(devnet, source),
            payment_token: pro_payment_token(&devnet.usdt_mint),
            wallet_link,
            user,
            date_offer: None,
            promo_offer: None,
        },
    );
    let skipped: phl_subscriptions::events::ProPaymentSkipped =
        skipped_event(&devnet.simulate("pro_process_payment simulation", &[process.clone()], &[]))
            .expect("pro_process_payment did not emit ProPaymentSkipped");
    assert_eq!(skipped.reason, phl_subscriptions::SkipReason::NotDue as u8);
    devnet.send("pro keeper pro_process_payment (not due)", &[process], &[]);
    let after: phl_subscriptions::ProUser = devnet.account(&user);
    assert_eq!(after.paid_cycles, 0);
    assert_eq!(devnet.balance(&source), source_before);
    println!("  ProPaymentSkipped reason NotDue, paid_cycles 0, balance unchanged");
}

fn smoke_radio(devnet: &Devnet, subscriber: &Keypair) {
    let wallet = subscriber.pubkey();
    let source = get_associated_token_address(&wallet, &devnet.usdt_mint);
    let executive = devnet.payer_ata(&devnet.usdt_mint);
    let config: phl_subscriptions::RadioConfig = devnet.account(&radio_config());
    let user_id = config.user_count + 1;
    let user = subscriptions_pda(&[phl_subscriptions::RADIO_USER_SEED, &user_id.to_le_bytes()]);
    let external_user_id = format!("devnet-smoke-radio-{wallet}");
    let external_user_id_hash = phl_subscriptions::uuid_hash(&external_user_id);
    let executive_cut = RADIO_STARTER_MONTHLY * RADIO_EXECUTIVE_SHARE_BPS / 10_000;
    let balances = || (devnet.balance(&source), devnet.balance(&executive), devnet.balance(&devnet.dev_usdt_secondary));
    let (source_before, executive_before, development_before) = balances();

    devnet.send(
        &format!("radio_subscribe starter monthly user #{user_id}"),
        &[instruction(
            phl_subscriptions::id(),
            phl_subscriptions::instruction::RadioSubscribe { external_user_id_hash, external_user_id, tier: 0, plan: 0 },
            phl_subscriptions::accounts::RadioSubscribe {
                wallet,
                config: radio_config(),
                payment: subscription_payment(devnet, source),
                uuid_index: subscriptions_pda(&[phl_subscriptions::RADIO_UUID_SEED, &external_user_id_hash]),
                user,
                system_program: system_program::ID,
            },
        )],
        &[subscriber],
    );
    let charged = (
        source_before - RADIO_STARTER_MONTHLY,
        executive_before + executive_cut,
        development_before + RADIO_STARTER_MONTHLY - executive_cut,
    );
    assert_eq!(balances(), charged);
    let subscribed: phl_subscriptions::RadioUser = devnet.account(&user);
    assert_eq!(subscribed.paid_cycles, 1);
    println!("  first charge {RADIO_STARTER_MONTHLY}: executive +{executive_cut}, development +{}", RADIO_STARTER_MONTHLY - executive_cut);

    let process = instruction(
        phl_subscriptions::id(),
        phl_subscriptions::instruction::RadioProcessPayment {},
        phl_subscriptions::accounts::RadioProcessPayment {
            authority: devnet.payer.pubkey(),
            config: radio_config(),
            user,
            payment: subscription_payment(devnet, source),
        },
    );
    let skipped: phl_subscriptions::events::RadioPaymentSkipped =
        skipped_event(&devnet.simulate("radio_process_payment simulation", &[process.clone()], &[]))
            .expect("radio_process_payment did not emit RadioPaymentSkipped");
    assert_eq!(skipped.reason, phl_subscriptions::SkipReason::NotDue as u8);
    devnet.send("radio keeper radio_process_payment (not due)", &[process], &[]);
    let after: phl_subscriptions::RadioUser = devnet.account(&user);
    assert_eq!(after.paid_cycles, 1);
    assert_eq!(balances(), charged);
    println!("  RadioPaymentSkipped reason NotDue, paid_cycles 1, balances unchanged");
}

fn smoke_membership_and_subscriptions(devnet: &Devnet) {
    let payer = devnet.payer.pubkey();
    let subscriber = Keypair::new();
    let subscriber_usdt = get_associated_token_address(&subscriber.pubkey(), &devnet.usdt_mint);
    devnet.send(
        &format!("fund subscriber {} with SOL + {SUBSCRIBER_USDT} USDT base units", subscriber.pubkey()),
        &[
            system_instruction::transfer(&payer, &subscriber.pubkey(), SUBSCRIBER_LAMPORTS),
            create_associated_token_account_idempotent(&payer, &subscriber.pubkey(), &devnet.usdt_mint, &spl_token::ID),
            devnet.transfer_tokens(&devnet.usdt_mint, USDT_DECIMALS, &subscriber_usdt, SUBSCRIBER_USDT),
        ],
        &[],
    );
    smoke_membership(devnet, &subscriber);
    smoke_pro(devnet, &subscriber);
    smoke_radio(devnet, &subscriber);
    let leftover = expect(devnet.rpc.get_balance(&subscriber.pubkey()), "subscriber balance");
    devnet.send(
        &format!("return {leftover} lamports from subscriber"),
        &[system_instruction::transfer(&subscriber.pubkey(), &payer, leftover)],
        &[&subscriber],
    );
}

fn init(devnet: &Devnet) {
    init_membership(devnet);
    init_subscriptions(devnet);
    let admin = devnet.payer.pubkey();

    if devnet.exists(&airdrop_config()) {
        println!("phl_airdrop already initialized: {}", airdrop_config());
    } else {
        devnet.send(
            "phl_airdrop initialize",
            &[instruction(
                phl_airdrop::id(),
                phl_airdrop::instruction::Initialize { admin },
                phl_airdrop::accounts::Initialize {
                    payer: admin,
                    config: airdrop_config(),
                    mint: devnet.phl_mint,
                    system_program: system_program::ID,
                },
            )],
            &[],
        );
    }

    if devnet.exists(&sale_config()) {
        println!("phl_sale already initialized: {}", sale_config());
    } else {
        devnet.send(
            "phl_sale initialize",
            &[instruction(
                phl_sale::id(),
                phl_sale::instruction::Initialize {
                    params: phl_sale::InitializeParams {
                        owner: admin,
                        quote_signer: devnet.quote_signer.pubkey(),
                        treasury: admin,
                        min_price_e18: SALE_MIN_PRICE_E18,
                        max_usdt_per_tx: SALE_MAX_USDT_PER_TX,
                    },
                },
                phl_sale::accounts::Initialize {
                    payer: admin,
                    config: sale_config(),
                    usdt_mint: devnet.usdt_mint,
                    phl_mint: devnet.phl_mint,
                    phl_vault: get_associated_token_address(&sale_config(), &devnet.phl_mint),
                    token_program: spl_token::ID,
                    associated_token_program: anchor_spl::associated_token::ID,
                    system_program: system_program::ID,
                },
            )],
            &[],
        );
    }

    let pool = pool_addresses(devnet);
    if devnet.exists(&pool.pool) {
        println!("phl_pool already initialized: {}", pool.pool);
    } else {
        devnet.send(
            "phl_pool initialize",
            &[instruction(
                phl_pool::id(),
                phl_pool::instruction::Initialize {
                    params: phl_pool::InitializeParams {
                        initial_owner: admin,
                        minimum_phl_per_sell: POOL_MINIMUM_SELL,
                        daily_cap_phl: POOL_DAILY_CAP,
                        cap_duration: POOL_CAP_DURATION,
                        buy_fee_pips: POOL_BUY_FEE_PIPS,
                        sell_fee_floor_pips: POOL_SELL_FLOOR_PIPS,
                        sell_fee_at_cap_pips: POOL_SELL_AT_CAP_PIPS,
                    },
                },
                phl_pool::accounts::Initialize {
                    payer: admin,
                    phl_mint: devnet.phl_mint,
                    usdt_mint: devnet.usdt_mint,
                    pool: pool.pool,
                    phl_vault: pool.phl_vault,
                    usdt_vault: pool.usdt_vault,
                    token_program: spl_token::ID,
                    system_program: system_program::ID,
                },
            )],
            &[],
        );
    }

    println!("airdrop config {}", airdrop_config());
    println!("sale config {} vault {}", sale_config(), get_associated_token_address(&sale_config(), &devnet.phl_mint));
    println!("pool {} phl_vault {} usdt_vault {}", pool.pool, pool.phl_vault, pool.usdt_vault);
}

fn smoke_airdrop(devnet: &Devnet) {
    let payer = devnet.payer.pubkey();
    let payer_phl = devnet.payer_ata(&devnet.phl_mint);
    let config: phl_airdrop::Config = devnet.account(&airdrop_config());
    let campaign_id = config.campaign_count + 1;
    let campaign = pda(&[phl_airdrop::CAMPAIGN_SEED, &campaign_id.to_le_bytes()], &phl_airdrop::id());
    let vault = pda(&[phl_airdrop::VAULT_SEED, campaign.as_ref()], &phl_airdrop::id());
    let whitelist_entry = pda(&[phl_airdrop::WHITELIST_SEED, campaign.as_ref(), payer.as_ref()], &phl_airdrop::id());
    let amount = 100 * PHL;
    let start_time = devnet.chain_time() + 20;
    let phl_before = devnet.balance(&payer_phl);

    devnet.send(
        &format!("airdrop propose_campaign #{campaign_id}"),
        &[instruction(
            phl_airdrop::id(),
            phl_airdrop::instruction::ProposeCampaign {
                campaign_id,
                start_time,
                end_time: start_time + 3_600,
                total_allocation: amount,
                per_wallet_amount: amount,
                user_id: 1,
            },
            phl_airdrop::accounts::ProposeCampaign {
                proposer: payer,
                config: airdrop_config(),
                mint: devnet.phl_mint,
                campaign,
                vault,
                proposer_token_account: payer_phl,
                token_program: spl_token::ID,
                system_program: system_program::ID,
            },
        )],
        &[],
    );
    assert_eq!(devnet.balance(&vault), amount);
    assert_eq!(devnet.balance(&payer_phl), phl_before - amount);
    println!("  vault {} holds {amount}", vault);

    devnet.send(
        "airdrop approve_campaign",
        &[instruction(
            phl_airdrop::id(),
            phl_airdrop::instruction::ApproveCampaign {},
            phl_airdrop::accounts::ApproveCampaign { config: airdrop_config(), admin: payer, campaign },
        )],
        &[],
    );

    while devnet.chain_time() < start_time {
        sleep(Duration::from_secs(3));
    }

    devnet.send(
        "airdrop add_to_whitelist",
        &[instruction(
            phl_airdrop::id(),
            phl_airdrop::instruction::AddToWhitelist { user: payer, user_id: 1 },
            phl_airdrop::accounts::AddToWhitelist { payer, campaign, whitelist_entry, system_program: system_program::ID },
        )],
        &[],
    );

    devnet.send(
        "airdrop claim",
        &[instruction(
            phl_airdrop::id(),
            phl_airdrop::instruction::Claim {},
            phl_airdrop::accounts::Claim {
                claimant: payer,
                config: airdrop_config(),
                campaign,
                whitelist_entry,
                mint: devnet.phl_mint,
                vault,
                claimant_token_account: payer_phl,
                token_program: spl_token::ID,
            },
        )],
        &[],
    );
    assert_eq!(devnet.balance(&vault), 0);
    assert_eq!(devnet.balance(&payer_phl), phl_before);
    println!("  claimed {amount}, wallet PHL back to {phl_before}");
}

fn ed25519_instruction(signer: &Keypair, message: &[u8]) -> Instruction {
    let public_key_offset: u16 = 16;
    let signature_offset = public_key_offset + 32;
    let message_offset = signature_offset + 64;
    let mut data = vec![1u8, 0];
    for field in [signature_offset, u16::MAX, public_key_offset, u16::MAX, message_offset, message.len() as u16, u16::MAX] {
        data.extend_from_slice(&field.to_le_bytes());
    }
    data.extend_from_slice(signer.pubkey().as_ref());
    data.extend_from_slice(signer.sign_message(message).as_ref());
    data.extend_from_slice(message);
    Instruction::new_with_bytes(ed25519_program::ID, &data, vec![])
}

fn smoke_sale(devnet: &Devnet) {
    let payer = devnet.payer.pubkey();
    let phl_vault = get_associated_token_address(&sale_config(), &devnet.phl_mint);
    let treasury_usdt = devnet.payer_ata(&devnet.usdt_mint);
    let stock = 100_000 * PHL;

    let vault_before = devnet.balance(&phl_vault);
    devnet.send(
        "sale stock vault 100,000 PHL",
        &[devnet.transfer_tokens(&devnet.phl_mint, PHL_DECIMALS, &phl_vault, stock)],
        &[],
    );
    assert_eq!(devnet.balance(&phl_vault), vault_before + stock);

    let buyer = Keypair::new();
    let buyer_usdt = get_associated_token_address(&buyer.pubkey(), &devnet.usdt_mint);
    let buyer_phl = get_associated_token_address(&buyer.pubkey(), &devnet.phl_mint);
    let usdt_amount = 5 * USDT;
    devnet.send(
        &format!("sale fund buyer {}", buyer.pubkey()),
        &[
            system_instruction::transfer(&payer, &buyer.pubkey(), 3_000_000),
            create_associated_token_account_idempotent(&payer, &buyer.pubkey(), &devnet.usdt_mint, &spl_token::ID),
            create_associated_token_account_idempotent(&payer, &buyer.pubkey(), &devnet.phl_mint, &spl_token::ID),
            devnet.transfer_tokens(&devnet.usdt_mint, USDT_DECIMALS, &buyer_usdt, usdt_amount),
        ],
        &[],
    );

    let deadline = devnet.chain_time() + 120;
    let nonce = Keypair::new().pubkey().to_bytes();
    let message = phl_sale::quote::quote_message(&buyer.pubkey(), usdt_amount, SALE_PRICE_E18, deadline, &nonce);
    let treasury_before = devnet.balance(&treasury_usdt);
    let vault_before = devnet.balance(&phl_vault);
    devnet.send(
        "sale buy 5 USDT @ 0.01",
        &[
            ed25519_instruction(&devnet.quote_signer, &message),
            instruction(
                phl_sale::id(),
                phl_sale::instruction::Buy { usdt_amount, price_e18: SALE_PRICE_E18, deadline, nonce },
                phl_sale::accounts::Buy {
                    buyer: buyer.pubkey(),
                    config: sale_config(),
                    used_quote: pda(&[phl_sale::USED_QUOTE_SEED, &nonce], &phl_sale::id()),
                    usdt_mint: devnet.usdt_mint,
                    phl_mint: devnet.phl_mint,
                    buyer_usdt,
                    treasury_usdt,
                    phl_vault,
                    buyer_phl,
                    instructions_sysvar: sysvar::instructions::ID,
                    token_program: spl_token::ID,
                    system_program: system_program::ID,
                },
            ),
        ],
        &[&buyer],
    );
    let phl_out = 500 * PHL;
    assert_eq!(devnet.balance(&buyer_phl), phl_out);
    assert_eq!(devnet.balance(&buyer_usdt), 0);
    assert_eq!(devnet.balance(&treasury_usdt), treasury_before + usdt_amount);
    assert_eq!(devnet.balance(&phl_vault), vault_before - phl_out);
    println!("  buyer got {phl_out} PHL base units, treasury +{usdt_amount} USDT base units");
}

fn smoke_pool(devnet: &Devnet) {
    let payer = devnet.payer.pubkey();
    let pool = pool_addresses(devnet);
    let payer_phl = devnet.payer_ata(&devnet.phl_mint);
    let payer_usdt = devnet.payer_ata(&devnet.usdt_mint);
    let reserves = || (devnet.balance(&pool.phl_vault), devnet.balance(&pool.usdt_vault));
    let swap_accounts = phl_pool::accounts::Swap {
        pool: pool.pool,
        trader: payer,
        phl_mint: devnet.phl_mint,
        usdt_mint: devnet.usdt_mint,
        phl_vault: pool.phl_vault,
        usdt_vault: pool.usdt_vault,
        trader_phl: payer_phl,
        trader_usdt: payer_usdt,
        token_program: spl_token::ID,
    };
    let quote_accounts = || phl_pool::accounts::Quote { pool: pool.pool, phl_vault: pool.phl_vault, usdt_vault: pool.usdt_vault };

    let (phl_reserve, usdt_reserve) = reserves();
    let (liquidity_phl, liquidity_usdt) = (1_000_000 * PHL, 10_000 * USDT);
    devnet.send(
        "pool add_liquidity 1,000,000 PHL + 10,000 USDT",
        &[instruction(
            phl_pool::id(),
            phl_pool::instruction::AddLiquidity { phl_amount: liquidity_phl, usdt_amount: liquidity_usdt },
            phl_pool::accounts::OwnerLiquidity {
                pool: pool.pool,
                owner: payer,
                phl_mint: devnet.phl_mint,
                usdt_mint: devnet.usdt_mint,
                phl_vault: pool.phl_vault,
                usdt_vault: pool.usdt_vault,
                owner_phl: payer_phl,
                owner_usdt: payer_usdt,
                token_program: spl_token::ID,
            },
        )],
        &[],
    );
    assert_eq!(reserves(), (phl_reserve + liquidity_phl, usdt_reserve + liquidity_usdt));

    let buy_usdt = 10 * USDT;
    let buy_quote: phl_pool::SwapQuote = devnet.simulate_return(
        "pool quote_buy",
        instruction(phl_pool::id(), phl_pool::instruction::QuoteBuy { usdt_amount: buy_usdt }, quote_accounts()),
    );
    println!("  quote_buy 10 USDT -> {} PHL base units, fee {} pips", buy_quote.amount_out, buy_quote.fee_pips);
    let phl_before = devnet.balance(&payer_phl);
    devnet.send(
        "pool buy 10 USDT",
        &[instruction(
            phl_pool::id(),
            phl_pool::instruction::Buy { usdt_amount: buy_usdt, min_phl_out: buy_quote.amount_out },
            swap_accounts.clone(),
        )],
        &[],
    );
    assert_eq!(devnet.balance(&payer_phl), phl_before + buy_quote.amount_out);

    let sell_record = pda(&[phl_pool::SELL_RECORD_SEED, pool.pool.as_ref(), payer.as_ref()], &phl_pool::id());
    let today = devnet.chain_time() / DAY;
    let already_sold = if devnet.exists(&sell_record) {
        let record: phl_pool::SellRecord = devnet.account(&sell_record);
        if record.day == today { record.sold } else { 0 }
    } else {
        0
    };
    let sell_phl = POOL_MINIMUM_SELL;
    let sell_quote: phl_pool::SwapQuote = devnet.simulate_return(
        "pool quote_sell",
        instruction(phl_pool::id(), phl_pool::instruction::QuoteSell { phl_amount: sell_phl, already_sold }, quote_accounts()),
    );
    println!(
        "  quote_sell 1,000 PHL (already sold {already_sold}) -> {} USDT base units, fee {} pips",
        sell_quote.amount_out, sell_quote.fee_pips
    );
    let usdt_before = devnet.balance(&payer_usdt);
    devnet.send(
        "pool sell 1,000 PHL",
        &[instruction(
            phl_pool::id(),
            phl_pool::instruction::Sell { phl_amount: sell_phl, min_usdt_out: sell_quote.amount_out },
            phl_pool::accounts::Sell { swap: swap_accounts, sell_record, system_program: system_program::ID },
        )],
        &[],
    );
    assert_eq!(devnet.balance(&payer_usdt), usdt_before + sell_quote.amount_out);
    let record: phl_pool::SellRecord = devnet.account(&sell_record);
    println!("  sell record day {} sold {}, reserves {:?}", record.day, record.sold, reserves());
}

const REWARDS_USER_BPS: u16 = 5_000;
const REWARDS_CHARITY_BPS: u16 = 4_000;
const REWARDS_DEVELOPMENT_BPS: u16 = 1_000;
const REWARDS_CLAIM_DELAY: i64 = 60;
const REWARDS_CHARITY_SPLIT_BPS: [u16; 2] = [2_500, 1_500];
const REWARDS_VAULT_FUNDING: u64 = 100_000 * PHL;
const REWARDS_CLAIM_AMOUNT: u64 = 1_000 * PHL;

fn load_or_create_keypair(name: &str) -> Keypair {
    let path = home_path(&format!(".config/solana/{name}.json"));
    if std::path::Path::new(&path).exists() {
        return expect(read_keypair_file(&path), "read keypair");
    }
    let keypair = Keypair::new();
    expect(write_keypair_file(&keypair, &path), "write keypair");
    keypair
}

struct Rewards {
    config: Pubkey,
    vault: Pubkey,
    fee_receiver: Keypair,
    user: Keypair,
    charities: Vec<Keypair>,
}

impl Rewards {
    fn load() -> Self {
        Rewards {
            config: pda(&[phl_rewards::CONFIG_SEED], &phl_rewards::id()),
            vault: pda(&[phl_rewards::VAULT_SEED], &phl_rewards::id()),
            fee_receiver: load_or_create_keypair("phl-rewards-fee-receiver"),
            user: load_or_create_keypair("phl-rewards-user"),
            charities: vec![load_or_create_keypair("phl-rewards-charity-1"), load_or_create_keypair("phl-rewards-charity-2")],
        }
    }

    fn token_account(&self, devnet: &Devnet, owner: &Keypair) -> Pubkey {
        get_associated_token_address(&owner.pubkey(), &devnet.phl_mint)
    }

    fn charity_shares(&self) -> Vec<phl_rewards::CharityShare> {
        self.charities
            .iter()
            .zip(REWARDS_CHARITY_SPLIT_BPS)
            .map(|(charity, share_bps)| phl_rewards::CharityShare { receiver: charity.pubkey(), share_bps })
            .collect()
    }

    fn watched_accounts(&self, devnet: &Devnet) -> Vec<Pubkey> {
        let mut accounts = vec![self.vault, self.token_account(devnet, &self.user), self.token_account(devnet, &self.fee_receiver)];
        accounts.extend(self.charities.iter().map(|charity| self.token_account(devnet, charity)));
        accounts
    }

    fn balances(&self, devnet: &Devnet) -> Vec<u64> {
        self.watched_accounts(devnet).iter().map(|account| devnet.balance(account)).collect()
    }

    fn with_charity_accounts(&self, devnet: &Devnet, mut instruction: Instruction) -> Instruction {
        instruction.accounts.extend(
            self.charities
                .iter()
                .map(|charity| anchor_lang::solana_program::instruction::AccountMeta::new(self.token_account(devnet, charity), false)),
        );
        instruction
    }

    fn claim_request(&self, claim_id: u64) -> Pubkey {
        pda(&[phl_rewards::CLAIM_SEED, &claim_id.to_le_bytes()], &phl_rewards::id())
    }

    fn next_claim_id(&self, devnet: &Devnet) -> u64 {
        devnet.account::<phl_rewards::Config>(&self.config).claim_count + 1
    }

    fn execute_claim_accounts(&self, devnet: &Devnet, caller: Pubkey, claim_id: u64) -> phl_rewards::accounts::ExecuteClaim {
        phl_rewards::accounts::ExecuteClaim {
            caller,
            config: self.config,
            claim_request: self.claim_request(claim_id),
            mint: devnet.phl_mint,
            vault: self.vault,
            user_token_account: self.token_account(devnet, &self.user),
            fee_receiver_token_account: self.token_account(devnet, &self.fee_receiver),
            token_program: spl_token::ID,
        }
    }

    fn request_claim(&self, devnet: &Devnet, step: &str, custom_delay: Option<i64>) -> u64 {
        let claim_id = self.next_claim_id(devnet);
        let manager = devnet.payer.pubkey();
        let accounts = phl_rewards::accounts::RequestClaim {
            manager,
            config: self.config,
            claim_request: self.claim_request(claim_id),
            system_program: system_program::ID,
        };
        let user = self.user.pubkey();
        let charities = self.charity_shares();
        let request = match custom_delay {
            Some(delay) => instruction(
                phl_rewards::id(),
                phl_rewards::instruction::RequestCustomClaim { claim_id, user, amount: REWARDS_CLAIM_AMOUNT, charities, delay },
                accounts,
            ),
            None => instruction(
                phl_rewards::id(),
                phl_rewards::instruction::RequestClaim { claim_id, user, amount: REWARDS_CLAIM_AMOUNT, charities },
                accounts,
            ),
        };
        devnet.send(&format!("{step} #{claim_id}"), &[request], &[]);
        let claim: phl_rewards::ClaimRequest = devnet.account(&self.claim_request(claim_id));
        assert_eq!(claim.status, phl_rewards::ClaimStatus::Pending);
        assert_eq!(claim.amount, REWARDS_CLAIM_AMOUNT);
        println!("  claim #{claim_id} pending, claim_time {}", claim.claim_time);
        claim_id
    }

    fn claim_status(&self, devnet: &Devnet, claim_id: u64) -> phl_rewards::ClaimStatus {
        devnet.account::<phl_rewards::ClaimRequest>(&self.claim_request(claim_id)).status
    }
}

fn rewards_expected_deltas() -> Vec<u64> {
    let charity_budget = REWARDS_CLAIM_AMOUNT * u64::from(REWARDS_CHARITY_BPS) / 10_000;
    let mut deltas = vec![
        REWARDS_CLAIM_AMOUNT * u64::from(REWARDS_USER_BPS) / 10_000,
        REWARDS_CLAIM_AMOUNT * u64::from(REWARDS_DEVELOPMENT_BPS) / 10_000,
    ];
    deltas.extend(REWARDS_CHARITY_SPLIT_BPS.iter().map(|share| charity_budget * u64::from(*share) / u64::from(REWARDS_CHARITY_BPS)));
    deltas
}

fn assert_rewards_payout(rewards: &Rewards, devnet: &Devnet, before: &[u64]) {
    let after = rewards.balances(devnet);
    let deltas = rewards_expected_deltas();
    let paid_out: u64 = deltas.iter().sum();
    assert_eq!(after[0], before[0] - paid_out, "vault");
    for (index, delta) in deltas.iter().enumerate() {
        assert_eq!(after[index + 1], before[index + 1] + delta, "recipient {index}");
    }
    println!("  balances vault/user/fee/charity1/charity2: {after:?}");
}

fn init_rewards(devnet: &Devnet) {
    let rewards = Rewards::load();
    let payer = devnet.payer.pubkey();
    if devnet.exists(&rewards.config) {
        println!("phl_rewards already initialized: {}", rewards.config);
    } else {
        let mut owners = vec![&rewards.user, &rewards.fee_receiver];
        owners.extend(rewards.charities.iter());
        devnet.send(
            "phl_rewards PHL token accounts (user, fee receiver, 2 charities)",
            &owners
                .iter()
                .map(|owner| create_associated_token_account_idempotent(&payer, &owner.pubkey(), &devnet.phl_mint, &spl_token::ID))
                .collect::<Vec<_>>(),
            &[],
        );
        devnet.send(
            "phl_rewards initialize + mint 100,000 PHL to vault",
            &[
                instruction(
                    phl_rewards::id(),
                    phl_rewards::instruction::Initialize {
                        params: phl_rewards::InitializeParams {
                            manager: payer,
                            fee_receiver: rewards.fee_receiver.pubkey(),
                            user_share_bps: REWARDS_USER_BPS,
                            charity_share_bps: REWARDS_CHARITY_BPS,
                            development_share_bps: REWARDS_DEVELOPMENT_BPS,
                            claim_delay: REWARDS_CLAIM_DELAY,
                        },
                    },
                    phl_rewards::accounts::Initialize {
                        payer,
                        config: rewards.config,
                        mint: devnet.phl_mint,
                        vault: rewards.vault,
                        token_program: spl_token::ID,
                        system_program: system_program::ID,
                    },
                ),
                expect(
                    spl_token::instruction::mint_to(&spl_token::ID, &devnet.phl_mint, &rewards.vault, &payer, &[], REWARDS_VAULT_FUNDING),
                    "mint_to instruction",
                ),
            ],
            &[],
        );
    }
    let config: phl_rewards::Config = devnet.account(&rewards.config);
    assert_eq!(config.manager, payer);
    assert_eq!(config.claim_delay, REWARDS_CLAIM_DELAY);
    println!(
        "rewards config {} vault {} ({} PHL units) fee_receiver {} user {} charities {:?}",
        rewards.config,
        rewards.vault,
        devnet.balance(&rewards.vault),
        rewards.fee_receiver.pubkey(),
        rewards.user.pubkey(),
        rewards.charities.iter().map(|charity| charity.pubkey()).collect::<Vec<_>>(),
    );
}

fn smoke_rewards(devnet: &Devnet) {
    let rewards = Rewards::load();
    let manager = devnet.payer.pubkey();

    let before = rewards.balances(devnet);
    let ticket_id = rewards.next_claim_id(devnet);
    devnet.send(
        &format!("rewards create_ticket_and_claim #{ticket_id} (1,000 PHL)"),
        &[rewards.with_charity_accounts(
            devnet,
            instruction(
                phl_rewards::id(),
                phl_rewards::instruction::CreateTicketAndClaim {
                    user: rewards.user.pubkey(),
                    amount: REWARDS_CLAIM_AMOUNT,
                    charities: rewards.charity_shares(),
                },
                phl_rewards::accounts::CreateTicketAndClaim {
                    manager,
                    config: rewards.config,
                    mint: devnet.phl_mint,
                    vault: rewards.vault,
                    user_token_account: rewards.token_account(devnet, &rewards.user),
                    fee_receiver_token_account: rewards.token_account(devnet, &rewards.fee_receiver),
                    token_program: spl_token::ID,
                },
            ),
        )],
        &[],
    );
    assert_rewards_payout(&rewards, devnet, &before);

    let instant_id = rewards.request_claim(devnet, "rewards request_claim", None);
    let before = rewards.balances(devnet);
    devnet.send(
        &format!("rewards claim_single_instant #{instant_id} (manager)"),
        &[rewards.with_charity_accounts(
            devnet,
            instruction(
                phl_rewards::id(),
                phl_rewards::instruction::ClaimSingleInstant {},
                rewards.execute_claim_accounts(devnet, manager, instant_id),
            ),
        )],
        &[],
    );
    assert_eq!(rewards.claim_status(devnet, instant_id), phl_rewards::ClaimStatus::Claimed);
    assert_rewards_payout(&rewards, devnet, &before);

    let canceled_id = rewards.request_claim(devnet, "rewards request_custom_claim (delay 3600 s)", Some(3_600));
    let before = rewards.balances(devnet);
    devnet.send(
        &format!("rewards cancel_claim #{canceled_id}"),
        &[instruction(
            phl_rewards::id(),
            phl_rewards::instruction::CancelClaim {},
            phl_rewards::accounts::CancelClaim { manager, config: rewards.config, claim_request: rewards.claim_request(canceled_id) },
        )],
        &[],
    );
    assert_eq!(rewards.claim_status(devnet, canceled_id), phl_rewards::ClaimStatus::Rejected);
    assert_eq!(rewards.balances(devnet), before);
    println!("  claim #{canceled_id} rejected, balances unchanged");

    let delayed_id = rewards.request_claim(devnet, "rewards request_claim (delay 60 s)", None);
    let user = rewards.user.pubkey();
    let delayed_claim = || {
        rewards.with_charity_accounts(
            devnet,
            instruction(phl_rewards::id(), phl_rewards::instruction::Claim {}, rewards.execute_claim_accounts(devnet, user, delayed_id)),
        )
    };
    let early = devnet.simulate("rewards early claim simulation", &[delayed_claim()], &[&rewards.user]);
    let early_logs = early.logs.unwrap_or_default().join("\n");
    assert!(early.err.is_some() && early_logs.contains("RequestIsNotClaimableYet"), "early claim should fail: {early_logs}");
    println!("  early claim by user simulated: RequestIsNotClaimableYet");

    let claim_time = devnet.account::<phl_rewards::ClaimRequest>(&rewards.claim_request(delayed_id)).claim_time;
    while devnet.chain_time() < claim_time {
        sleep(Duration::from_secs(5));
    }
    let before = rewards.balances(devnet);
    devnet.send(&format!("rewards claim #{delayed_id} by user (non-manager)"), &[delayed_claim()], &[&rewards.user]);
    assert_eq!(rewards.claim_status(devnet, delayed_id), phl_rewards::ClaimStatus::Claimed);
    assert_rewards_payout(&rewards, devnet, &before);
}

fn main() {
    let devnet = Devnet::connect();
    let lamports_before = expect(devnet.rpc.get_balance(&devnet.payer.pubkey()), "sol balance");
    let only_rewards = std::env::args().nth(2).as_deref() == Some("rewards");
    match std::env::args().nth(1).as_deref() {
        Some("init") if only_rewards => init_rewards(&devnet),
        Some("init") => {
            init(&devnet);
            init_rewards(&devnet);
        }
        Some("smoke") if only_rewards => smoke_rewards(&devnet),
        Some("smoke") => {
            smoke_airdrop(&devnet);
            smoke_sale(&devnet);
            smoke_pool(&devnet);
            smoke_membership_and_subscriptions(&devnet);
            smoke_rewards(&devnet);
        }
        _ => panic!("usage: devnet-smoke init|smoke [rewards]"),
    }
    let lamports_after = expect(devnet.rpc.get_balance(&devnet.payer.pubkey()), "sol balance");
    println!("SOL spent: {:.6}", (lamports_before - lamports_after) as f64 / 1e9);
}
