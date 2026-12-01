use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, AnchorDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::token::spl_token,
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata},
        LiteSVM,
    },
    phl_pool::{pricing::quote_sell_fee_pips, InitializeParams, Pool, SwapQuote},
    solana_account::Account,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_program_option::COption,
    solana_program_pack::Pack,
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const PHL: u64 = 1_000_000_000;
const USDT: u64 = 1_000_000;
const PIPS: u128 = 1_000_000;
const START_TIMESTAMP: i64 = 1_767_225_600;
const DAY: i64 = 86_400;
const BUY_FEE_PIPS: u32 = 10_000;
const SELL_FLOOR_PIPS: u32 = 250_000;
const SELL_AT_CAP_PIPS: u32 = 350_000;
const MINIMUM_SELL: u64 = 1_000 * PHL;
const DAILY_CAP: u64 = 10_000 * PHL;
const POOL_PHL: u64 = 1_000_000 * PHL;
const POOL_USDT: u64 = 100_000 * USDT;

struct Env {
    svm: LiteSVM,
    owner: Keypair,
    phl_mint: Pubkey,
    usdt_mint: Pubkey,
    pool: Pubkey,
    phl_vault: Pubkey,
    usdt_vault: Pubkey,
    owner_phl: Pubkey,
    owner_usdt: Pubkey,
}

struct Trader {
    keypair: Keypair,
    phl: Pubkey,
    usdt: Pubkey,
}

fn set_time(svm: &mut LiteSVM, unix_timestamp: i64) {
    let mut clock = svm.get_sysvar::<Clock>();
    clock.unix_timestamp = unix_timestamp;
    svm.set_sysvar(&clock);
}

fn create_mint(svm: &mut LiteSVM, decimals: u8) -> Pubkey {
    let address = Pubkey::new_unique();
    let mut data = vec![0u8; spl_token::state::Mint::LEN];
    spl_token::state::Mint {
        mint_authority: COption::Some(Pubkey::new_unique()),
        supply: u64::MAX / 2,
        decimals,
        is_initialized: true,
        freeze_authority: COption::None,
    }
    .pack_into_slice(&mut data);
    let lamports = svm.minimum_balance_for_rent_exemption(data.len());
    svm.set_account(address, Account { lamports, data, owner: spl_token::ID, executable: false, rent_epoch: 0 })
        .unwrap();
    address
}

fn create_token_account(svm: &mut LiteSVM, mint: Pubkey, owner: Pubkey, amount: u64) -> Pubkey {
    let address = Pubkey::new_unique();
    let mut data = vec![0u8; spl_token::state::Account::LEN];
    spl_token::state::Account {
        mint,
        owner,
        amount,
        delegate: COption::None,
        state: spl_token::state::AccountState::Initialized,
        is_native: COption::None,
        delegated_amount: 0,
        close_authority: COption::None,
    }
    .pack_into_slice(&mut data);
    let lamports = svm.minimum_balance_for_rent_exemption(data.len());
    svm.set_account(address, Account { lamports, data, owner: spl_token::ID, executable: false, rent_epoch: 0 })
        .unwrap();
    address
}

fn balance(svm: &LiteSVM, token_account: Pubkey) -> u64 {
    spl_token::state::Account::unpack(&svm.get_account(&token_account).unwrap().data).unwrap().amount
}

fn transaction(svm: &mut LiteSVM, instruction: Instruction, signers: &[&Keypair]) -> VersionedTransaction {
    svm.expire_blockhash();
    let message = Message::new_with_blockhash(&[instruction], Some(&signers[0].pubkey()), &svm.latest_blockhash());
    VersionedTransaction::try_new(VersionedMessage::Legacy(message), signers).unwrap()
}

fn send(
    svm: &mut LiteSVM,
    instruction: Instruction,
    signers: &[&Keypair],
) -> Result<TransactionMetadata, FailedTransactionMetadata> {
    let tx = transaction(svm, instruction, signers);
    svm.send_transaction(tx)
}

fn assert_fails_with(result: Result<TransactionMetadata, FailedTransactionMetadata>, error_name: &str) {
    let failure = result.expect_err("transaction should fail");
    assert!(
        failure.meta.logs.iter().any(|line| line.contains(error_name)),
        "expected {error_name}, logs: {:#?}",
        failure.meta.logs
    );
}

fn pool_instruction(data: impl InstructionData, accounts: impl ToAccountMetas) -> Instruction {
    Instruction::new_with_bytes(phl_pool::id(), &data.data(), accounts.to_account_metas(None))
}

fn setup() -> Env {
    let mut svm = LiteSVM::new();
    svm.add_program(phl_pool::id(), include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/phl_pool.so")))
        .unwrap();
    set_time(&mut svm, START_TIMESTAMP);
    let owner = Keypair::new();
    svm.airdrop(&owner.pubkey(), 10_000_000_000).unwrap();
    let phl_mint = create_mint(&mut svm, 9);
    let usdt_mint = create_mint(&mut svm, 6);
    let pool = Pubkey::find_program_address(&[phl_pool::POOL_SEED, phl_mint.as_ref(), usdt_mint.as_ref()], &phl_pool::id()).0;
    let phl_vault = Pubkey::find_program_address(&[phl_pool::VAULT_SEED, pool.as_ref(), phl_mint.as_ref()], &phl_pool::id()).0;
    let usdt_vault = Pubkey::find_program_address(&[phl_pool::VAULT_SEED, pool.as_ref(), usdt_mint.as_ref()], &phl_pool::id()).0;
    let owner_phl = create_token_account(&mut svm, phl_mint, owner.pubkey(), POOL_PHL);
    let owner_usdt = create_token_account(&mut svm, usdt_mint, owner.pubkey(), POOL_USDT);

    let initialize = pool_instruction(
        phl_pool::instruction::Initialize {
            params: InitializeParams {
                initial_owner: owner.pubkey(),
                minimum_phl_per_sell: MINIMUM_SELL,
                daily_cap_phl: DAILY_CAP,
                cap_duration: 30 * DAY,
                buy_fee_pips: BUY_FEE_PIPS,
                sell_fee_floor_pips: SELL_FLOOR_PIPS,
                sell_fee_at_cap_pips: SELL_AT_CAP_PIPS,
            },
        },
        phl_pool::accounts::Initialize {
            payer: owner.pubkey(),
            phl_mint,
            usdt_mint,
            pool,
            phl_vault,
            usdt_vault,
            token_program: spl_token::ID,
            system_program: system_program::ID,
        },
    );
    send(&mut svm, initialize, &[&owner]).unwrap();

    let mut env = Env { svm, owner, phl_mint, usdt_mint, pool, phl_vault, usdt_vault, owner_phl, owner_usdt };
    let add = env.liquidity_instruction(true, &env.owner.pubkey(), POOL_PHL, POOL_USDT);
    let owner = env.owner.insecure_clone();
    send(&mut env.svm, add, &[&owner]).unwrap();
    env
}

impl Env {
    fn liquidity_instruction(&self, add: bool, signer: &Pubkey, phl_amount: u64, usdt_amount: u64) -> Instruction {
        let accounts = phl_pool::accounts::OwnerLiquidity {
            pool: self.pool,
            owner: *signer,
            phl_mint: self.phl_mint,
            usdt_mint: self.usdt_mint,
            phl_vault: self.phl_vault,
            usdt_vault: self.usdt_vault,
            owner_phl: self.owner_phl,
            owner_usdt: self.owner_usdt,
            token_program: spl_token::ID,
        };
        if add {
            pool_instruction(phl_pool::instruction::AddLiquidity { phl_amount, usdt_amount }, accounts)
        } else {
            pool_instruction(phl_pool::instruction::RemoveLiquidity { phl_amount, usdt_amount }, accounts)
        }
    }

    fn new_trader(&mut self, phl_amount: u64, usdt_amount: u64) -> Trader {
        let keypair = Keypair::new();
        self.svm.airdrop(&keypair.pubkey(), 1_000_000_000).unwrap();
        let phl = create_token_account(&mut self.svm, self.phl_mint, keypair.pubkey(), phl_amount);
        let usdt = create_token_account(&mut self.svm, self.usdt_mint, keypair.pubkey(), usdt_amount);
        Trader { keypair, phl, usdt }
    }

    fn swap_accounts(&self, trader: &Trader) -> phl_pool::accounts::Swap {
        phl_pool::accounts::Swap {
            pool: self.pool,
            trader: trader.keypair.pubkey(),
            phl_mint: self.phl_mint,
            usdt_mint: self.usdt_mint,
            phl_vault: self.phl_vault,
            usdt_vault: self.usdt_vault,
            trader_phl: trader.phl,
            trader_usdt: trader.usdt,
            token_program: spl_token::ID,
        }
    }

    fn sell_record(&self, trader: &Trader) -> Pubkey {
        Pubkey::find_program_address(
            &[phl_pool::SELL_RECORD_SEED, self.pool.as_ref(), trader.keypair.pubkey().as_ref()],
            &phl_pool::id(),
        )
        .0
    }

    fn buy(&mut self, trader: &Trader, usdt_amount: u64, min_phl_out: u64) -> Result<TransactionMetadata, FailedTransactionMetadata> {
        let instruction = pool_instruction(phl_pool::instruction::Buy { usdt_amount, min_phl_out }, self.swap_accounts(trader));
        send(&mut self.svm, instruction, &[&trader.keypair])
    }

    fn sell(&mut self, trader: &Trader, phl_amount: u64, min_usdt_out: u64) -> Result<TransactionMetadata, FailedTransactionMetadata> {
        let instruction = pool_instruction(
            phl_pool::instruction::Sell { phl_amount, min_usdt_out },
            phl_pool::accounts::Sell {
                swap: self.swap_accounts(trader),
                sell_record: self.sell_record(trader),
                system_program: system_program::ID,
            },
        );
        send(&mut self.svm, instruction, &[&trader.keypair])
    }

    fn quote_sell(&mut self, payer: &Keypair, phl_amount: u64, already_sold: u64) -> SwapQuote {
        let instruction = pool_instruction(
            phl_pool::instruction::QuoteSell { phl_amount, already_sold },
            phl_pool::accounts::Quote { pool: self.pool, phl_vault: self.phl_vault, usdt_vault: self.usdt_vault },
        );
        let tx = transaction(&mut self.svm, instruction, &[payer]);
        let simulation = self.svm.simulate_transaction(tx).unwrap();
        SwapQuote::try_from_slice(&simulation.meta.return_data.data).unwrap()
    }

    fn owner_call(&mut self, signer: &Keypair, data: impl InstructionData) -> Result<TransactionMetadata, FailedTransactionMetadata> {
        let instruction = pool_instruction(data, phl_pool::accounts::OwnerOnly { pool: self.pool, owner: signer.pubkey() });
        send(&mut self.svm, instruction, &[signer])
    }

    fn pool_state(&self) -> Pool {
        Pool::try_deserialize(&mut self.svm.get_account(&self.pool).unwrap().data.as_slice()).unwrap()
    }

    fn reserves(&self) -> (u64, u64) {
        (balance(&self.svm, self.phl_vault), balance(&self.svm, self.usdt_vault))
    }
}

fn expected_out(amount_in: u64, fee_pips: u32, reserve_in: u64, reserve_out: u64) -> u64 {
    let amount_in_less_fee = u128::from(amount_in) * (PIPS - u128::from(fee_pips)) / PIPS;
    (u128::from(reserve_out) * amount_in_less_fee / (u128::from(reserve_in) + amount_in_less_fee)) as u64
}

fn curve_pool(cap: u64) -> Pool {
    Pool {
        owner: Pubkey::default(),
        pending_owner: Pubkey::default(),
        phl_mint: Pubkey::default(),
        usdt_mint: Pubkey::default(),
        minimum_phl_per_sell: MINIMUM_SELL,
        daily_cap_phl: cap,
        cap_expires_at: 0,
        buy_fee_pips: BUY_FEE_PIPS,
        sell_fee_floor_pips: SELL_FLOOR_PIPS,
        sell_fee_at_cap_pips: SELL_AT_CAP_PIPS,
        bump: 0,
    }
}

#[test]
fn fee_curve_matches_solidity_formula() {
    let pool = curve_pool(DAILY_CAP);
    assert_eq!(quote_sell_fee_pips(&pool, 0, 1_000 * PHL).unwrap(), 260_000);
    assert_eq!(quote_sell_fee_pips(&pool, 1_000 * PHL, 4_000 * PHL).unwrap(), 310_000);
    assert_eq!(quote_sell_fee_pips(&pool, 0, 5_000 * PHL).unwrap(), 300_000);
    assert_eq!(quote_sell_fee_pips(&pool, 0, DAILY_CAP).unwrap(), 350_000);
    assert_eq!(quote_sell_fee_pips(&pool, 0, 2 * DAILY_CAP).unwrap(), 400_000);
    assert_eq!(quote_sell_fee_pips(&pool, 0, 3 * PHL).unwrap(), 250_030);
    let largest = curve_pool(phl_pool::MAX_DAILY_CAP);
    assert_eq!(quote_sell_fee_pips(&largest, 0, phl_pool::MAX_DAILY_CAP).unwrap(), 350_000);
}

#[test]
fn liquidity_buy_and_sized_sells() {
    let mut env = setup();
    assert_eq!(env.reserves(), (POOL_PHL, POOL_USDT));

    let trader = env.new_trader(50_000 * PHL, 10_000 * USDT);
    let (phl_reserve, usdt_reserve) = env.reserves();
    let phl_out = expected_out(1_000 * USDT, BUY_FEE_PIPS, usdt_reserve, phl_reserve);
    env.buy(&trader, 1_000 * USDT, phl_out).unwrap();
    assert_eq!(balance(&env.svm, trader.phl), 50_000 * PHL + phl_out);
    assert_eq!(balance(&env.svm, trader.usdt), 9_000 * USDT);

    for (already_sold, phl_amount, fee_pips) in [(0, 1_000 * PHL, 260_000), (1_000 * PHL, 4_000 * PHL, 310_000)] {
        let quote = env.quote_sell(&trader.keypair, phl_amount, already_sold);
        assert_eq!(quote.fee_pips, fee_pips);
        let (phl_reserve, usdt_reserve) = env.reserves();
        let usdt_out = expected_out(phl_amount, fee_pips, phl_reserve, usdt_reserve);
        assert_eq!(quote.amount_out, usdt_out);
        let usdt_before = balance(&env.svm, trader.usdt);
        env.sell(&trader, phl_amount, usdt_out).unwrap();
        assert_eq!(balance(&env.svm, trader.usdt) - usdt_before, usdt_out);
        assert_eq!(env.reserves(), (phl_reserve + phl_amount, usdt_reserve - usdt_out));
    }

    let record = phl_pool::SellRecord::try_deserialize(&mut env.svm.get_account(&env.sell_record(&trader)).unwrap().data.as_slice()).unwrap();
    assert_eq!(record.sold, 5_000 * PHL);
    assert_eq!(record.day, START_TIMESTAMP / DAY);

    let owner = env.owner.insecure_clone();
    let (phl_reserve, usdt_reserve) = env.reserves();
    let remove = env.liquidity_instruction(false, &owner.pubkey(), phl_reserve, usdt_reserve);
    send(&mut env.svm, remove, &[&owner]).unwrap();
    assert_eq!(env.reserves(), (0, 0));
}

#[test]
fn sell_below_minimum_is_rejected() {
    let mut env = setup();
    let trader = env.new_trader(50_000 * PHL, 0);
    assert_fails_with(env.sell(&trader, MINIMUM_SELL - 1, 0), "SellBelowMinimum");
    assert_fails_with(env.sell(&trader, 0, 0), "ZeroAmount");
    env.sell(&trader, MINIMUM_SELL, 0).unwrap();
}

#[test]
fn daily_cap_blocks_then_resets_next_utc_day() {
    let mut env = setup();
    let trader = env.new_trader(50_000 * PHL, 0);
    env.sell(&trader, 6_000 * PHL, 0).unwrap();
    assert_fails_with(env.sell(&trader, 5_000 * PHL, 0), "SellAboveDailyCap");
    env.sell(&trader, 4_000 * PHL, 0).unwrap();
    assert_fails_with(env.sell(&trader, MINIMUM_SELL, 0), "SellAboveDailyCap");

    let other_trader = env.new_trader(50_000 * PHL, 0);
    env.sell(&other_trader, 5_000 * PHL, 0).unwrap();

    set_time(&mut env.svm, (START_TIMESTAMP / DAY + 1) * DAY - 1);
    assert_fails_with(env.sell(&trader, MINIMUM_SELL, 0), "SellAboveDailyCap");

    set_time(&mut env.svm, (START_TIMESTAMP / DAY + 1) * DAY);
    let (phl_reserve, usdt_reserve) = env.reserves();
    let usdt_out = expected_out(5_000 * PHL, 300_000, phl_reserve, usdt_reserve);
    let usdt_before = balance(&env.svm, trader.usdt);
    env.sell(&trader, 5_000 * PHL, usdt_out).unwrap();
    assert_eq!(balance(&env.svm, trader.usdt) - usdt_before, usdt_out);
}

#[test]
fn expired_cap_allows_sell_above_cap_at_ceiling_fee() {
    let mut env = setup();
    let owner = env.owner.insecure_clone();
    env.owner_call(&owner, phl_pool::instruction::SetCapExpiry { new_expiry: START_TIMESTAMP }).unwrap();
    assert!(!env.pool_state().cap_active(START_TIMESTAMP));
    let trader = env.new_trader(50_000 * PHL, 0);
    let (phl_reserve, usdt_reserve) = env.reserves();
    let usdt_out = expected_out(2 * DAILY_CAP, 400_000, phl_reserve, usdt_reserve);
    env.sell(&trader, 2 * DAILY_CAP, usdt_out).unwrap();
    assert_eq!(balance(&env.svm, trader.usdt), usdt_out);
}

#[test]
fn slippage_guard_rejects_short_output() {
    let mut env = setup();
    let trader = env.new_trader(50_000 * PHL, 10_000 * USDT);
    let (phl_reserve, usdt_reserve) = env.reserves();
    let phl_out = expected_out(100 * USDT, BUY_FEE_PIPS, usdt_reserve, phl_reserve);
    assert_fails_with(env.buy(&trader, 100 * USDT, phl_out + 1), "SlippageExceeded");
    let usdt_out = expected_out(MINIMUM_SELL, 260_000, phl_reserve, usdt_reserve);
    assert_fails_with(env.sell(&trader, MINIMUM_SELL, usdt_out + 1), "SlippageExceeded");
    assert_eq!(env.reserves(), (phl_reserve, usdt_reserve));
}

#[test]
fn owner_setters_and_two_step_ownership() {
    let mut env = setup();
    let owner = env.owner.insecure_clone();
    let intruder = Keypair::new();
    env.svm.airdrop(&intruder.pubkey(), 1_000_000_000).unwrap();

    let set_curve = phl_pool::instruction::SetFeeCurve { buy_pips: 5_000, sell_floor_pips: 100_000, sell_at_cap_pips: 200_000 };
    assert_fails_with(env.owner_call(&intruder, phl_pool::instruction::SetFeeCurve { ..set_curve }), "Unauthorized");
    assert_fails_with(env.owner_call(&intruder, phl_pool::instruction::SetLimits { minimum_phl_per_sell: 1, daily_cap_phl: 2 }), "Unauthorized");
    assert_fails_with(env.owner_call(&intruder, phl_pool::instruction::SetCapExpiry { new_expiry: 0 }), "Unauthorized");
    assert_fails_with(env.owner_call(&intruder, phl_pool::instruction::TransferOwnership { new_owner: intruder.pubkey() }), "Unauthorized");
    let steal = env.liquidity_instruction(false, &intruder.pubkey(), 1, 1);
    assert!(send(&mut env.svm, steal, &[&intruder]).is_err());

    assert_fails_with(
        env.owner_call(&owner, phl_pool::instruction::SetFeeCurve { buy_pips: 0, sell_floor_pips: 300_000, sell_at_cap_pips: 200_000 }),
        "FeeCurveOutOfRange",
    );
    assert_fails_with(
        env.owner_call(&owner, phl_pool::instruction::SetFeeCurve { buy_pips: 0, sell_floor_pips: 0, sell_at_cap_pips: 500_001 }),
        "FeeCurveOutOfRange",
    );
    assert_fails_with(
        env.owner_call(&owner, phl_pool::instruction::SetFeeCurve { buy_pips: 1_000_001, sell_floor_pips: 0, sell_at_cap_pips: 0 }),
        "FeeCurveOutOfRange",
    );
    assert_fails_with(env.owner_call(&owner, phl_pool::instruction::SetLimits { minimum_phl_per_sell: 0, daily_cap_phl: 0 }), "DailyCapOutOfRange");
    assert_fails_with(env.owner_call(&owner, phl_pool::instruction::SetLimits { minimum_phl_per_sell: 3, daily_cap_phl: 2 }), "DailyCapOutOfRange");
    assert_fails_with(
        env.owner_call(&owner, phl_pool::instruction::SetLimits { minimum_phl_per_sell: 0, daily_cap_phl: phl_pool::MAX_DAILY_CAP + 1 }),
        "DailyCapOutOfRange",
    );

    env.owner_call(&owner, set_curve).unwrap();
    env.owner_call(&owner, phl_pool::instruction::SetLimits { minimum_phl_per_sell: PHL, daily_cap_phl: 100 * PHL }).unwrap();
    env.owner_call(&owner, phl_pool::instruction::SetCapExpiry { new_expiry: 42 }).unwrap();
    let state = env.pool_state();
    assert_eq!((state.buy_fee_pips, state.sell_fee_floor_pips, state.sell_fee_at_cap_pips), (5_000, 100_000, 200_000));
    assert_eq!((state.minimum_phl_per_sell, state.daily_cap_phl, state.cap_expires_at), (PHL, 100 * PHL, 42));

    let successor = Keypair::new();
    env.svm.airdrop(&successor.pubkey(), 1_000_000_000).unwrap();
    env.owner_call(&owner, phl_pool::instruction::TransferOwnership { new_owner: successor.pubkey() }).unwrap();
    let accept_by = |signer: &Keypair| {
        pool_instruction(
            phl_pool::instruction::AcceptOwnership {},
            phl_pool::accounts::AcceptOwnership { pool: env.pool, pending_owner: signer.pubkey() },
        )
    };
    let wrong_accept = accept_by(&intruder);
    let right_accept = accept_by(&successor);
    assert_fails_with(send(&mut env.svm, wrong_accept, &[&intruder]), "NotPendingOwner");
    send(&mut env.svm, right_accept, &[&successor]).unwrap();
    assert_eq!(env.pool_state().owner, successor.pubkey());
    assert_fails_with(env.owner_call(&owner, phl_pool::instruction::SetCapExpiry { new_expiry: 0 }), "Unauthorized");
    env.owner_call(&successor, phl_pool::instruction::SetCapExpiry { new_expiry: 7 }).unwrap();
}
