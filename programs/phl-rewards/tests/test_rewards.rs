use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{
            instruction::{AccountMeta, Instruction},
            system_program,
        },
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::token::spl_token::state::{Account as TokenAccountState, AccountState, Mint as MintState},
    litesvm::LiteSVM,
    phl_rewards::{
        constants::{CLAIM_SEED, CONFIG_SEED, VAULT_SEED},
        error::RewardsError,
        state::{CharityShare, ClaimRequest, ClaimStatus, Config, InitializeParams, UpdateConfigParams},
    },
    solana_account::Account,
    solana_clock::Clock,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_program_pack::Pack,
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const DECIMALS: u8 = 9;
const ONE_TOKEN: u64 = 1_000_000_000;
const NOW: i64 = 1_700_000_000;
const CLAIM_DELAY: i64 = 86_400;
const VAULT_FUNDING: u64 = 1_000_000 * ONE_TOKEN;

fn config_pda() -> Pubkey {
    Pubkey::find_program_address(&[CONFIG_SEED], &phl_rewards::id()).0
}

fn vault_pda() -> Pubkey {
    Pubkey::find_program_address(&[VAULT_SEED], &phl_rewards::id()).0
}

fn claim_pda(id: u64) -> Pubkey {
    Pubkey::find_program_address(&[CLAIM_SEED, &id.to_le_bytes()], &phl_rewards::id()).0
}

fn custom_error(error: RewardsError) -> String {
    format!("Custom({})", u32::from(error))
}

struct Charity {
    wallet: Pubkey,
    token_account: Pubkey,
}

struct Env {
    svm: LiteSVM,
    manager: Keypair,
    user: Keypair,
    user_token_account: Pubkey,
    fee_receiver_token_account: Pubkey,
    charities: Vec<Charity>,
    mint: Pubkey,
    token_program: Pubkey,
}

impl Env {
    fn new(token_program: Pubkey) -> Self {
        let mut svm = LiteSVM::new();
        let bytes = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/phl_rewards.so"));
        svm.add_program(phl_rewards::id(), bytes).unwrap();
        let mut clock: Clock = svm.get_sysvar();
        clock.unix_timestamp = NOW;
        svm.set_sysvar(&clock);

        let manager = Keypair::new();
        let user = Keypair::new();
        svm.airdrop(&manager.pubkey(), 10_000_000_000).unwrap();
        svm.airdrop(&user.pubkey(), 10_000_000_000).unwrap();

        let mint = Pubkey::new_unique();
        let mut mint_data = vec![0u8; MintState::LEN];
        MintState {
            mint_authority: None.into(),
            supply: u64::MAX,
            decimals: DECIMALS,
            is_initialized: true,
            freeze_authority: None.into(),
        }
        .pack_into_slice(&mut mint_data);
        svm.set_account(
            mint,
            Account { lamports: 1_000_000_000, data: mint_data, owner: token_program, executable: false, rent_epoch: 0 },
        )
        .unwrap();

        let mut env = Env {
            svm,
            manager,
            user_token_account: Pubkey::default(),
            user,
            fee_receiver_token_account: Pubkey::default(),
            charities: Vec::new(),
            mint,
            token_program,
        };
        env.user_token_account = env.put_token_account(env.user.pubkey(), 0);
        env.fee_receiver_token_account = env.put_token_account(fee_receiver(), 0);
        for _ in 0..2 {
            let wallet = Pubkey::new_unique();
            let token_account = env.put_token_account(wallet, 0);
            env.charities.push(Charity { wallet, token_account });
        }
        env
    }

    fn put_token_account(&mut self, owner: Pubkey, amount: u64) -> Pubkey {
        let address = Pubkey::new_unique();
        self.write_token_account(address, owner, amount);
        address
    }

    fn write_token_account(&mut self, address: Pubkey, owner: Pubkey, amount: u64) {
        let mut data = vec![0u8; TokenAccountState::LEN];
        TokenAccountState {
            mint: self.mint,
            owner,
            amount,
            delegate: None.into(),
            state: AccountState::Initialized,
            is_native: None.into(),
            delegated_amount: 0,
            close_authority: None.into(),
        }
        .pack_into_slice(&mut data);
        self.svm
            .set_account(
                address,
                Account { lamports: 1_000_000_000, data, owner: self.token_program, executable: false, rent_epoch: 0 },
            )
            .unwrap();
    }

    fn set_time(&mut self, unix_timestamp: i64) {
        let mut clock: Clock = self.svm.get_sysvar();
        clock.unix_timestamp = unix_timestamp;
        self.svm.set_sysvar(&clock);
    }

    fn send(&mut self, instruction: Instruction, signer: &Keypair) -> Result<(), String> {
        self.svm.expire_blockhash();
        let blockhash = self.svm.latest_blockhash();
        let message = Message::new_with_blockhash(&[instruction], Some(&signer.pubkey()), &blockhash);
        let transaction = VersionedTransaction::try_new(VersionedMessage::Legacy(message), &[signer]).unwrap();
        self.svm.send_transaction(transaction).map(|_| ()).map_err(|failure| format!("{:?}", failure.err))
    }

    fn expect_error(&mut self, instruction: Instruction, signer: &Keypair, error: RewardsError) {
        let failure = self.send(instruction, signer).expect_err("transaction should fail");
        assert!(failure.contains(&custom_error(error)), "expected {}, got {}", custom_error(error), failure);
    }

    fn balance(&self, token_account: &Pubkey) -> u64 {
        TokenAccountState::unpack(&self.svm.get_account(token_account).unwrap().data).unwrap().amount
    }

    fn config(&self) -> Config {
        Config::try_deserialize(&mut self.svm.get_account(&config_pda()).unwrap().data.as_slice()).unwrap()
    }

    fn claim_request(&self, id: u64) -> ClaimRequest {
        ClaimRequest::try_deserialize(&mut self.svm.get_account(&claim_pda(id)).unwrap().data.as_slice()).unwrap()
    }

    fn charity_shares(&self, share_bps: [u16; 2]) -> Vec<CharityShare> {
        self.charities
            .iter()
            .zip(share_bps)
            .map(|(charity, share_bps)| CharityShare { receiver: charity.wallet, share_bps })
            .collect()
    }

    fn charity_metas(&self) -> Vec<AccountMeta> {
        self.charities.iter().map(|charity| AccountMeta::new(charity.token_account, false)).collect()
    }

    fn initialize_ix(&self, user_share_bps: u16, charity_share_bps: u16, development_share_bps: u16) -> Instruction {
        Instruction::new_with_bytes(
            phl_rewards::id(),
            &phl_rewards::instruction::Initialize {
                params: InitializeParams {
                    manager: self.manager.pubkey(),
                    fee_receiver: fee_receiver(),
                    user_share_bps,
                    charity_share_bps,
                    development_share_bps,
                    claim_delay: CLAIM_DELAY,
                },
            }
            .data(),
            phl_rewards::accounts::Initialize {
                payer: self.manager.pubkey(),
                config: config_pda(),
                mint: self.mint,
                vault: vault_pda(),
                token_program: self.token_program,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn initialize(&mut self) {
        let manager = self.manager.insecure_clone();
        self.send(self.initialize_ix(5_000, 4_000, 1_000), &manager).unwrap();
        let vault = vault_pda();
        self.write_token_account(vault, config_pda(), VAULT_FUNDING);
    }

    fn create_ticket_and_claim_ix(&self, signer: &Pubkey, amount: u64, charities: Vec<CharityShare>) -> Instruction {
        let mut metas = phl_rewards::accounts::CreateTicketAndClaim {
            manager: *signer,
            config: config_pda(),
            mint: self.mint,
            vault: vault_pda(),
            user_token_account: self.user_token_account,
            fee_receiver_token_account: self.fee_receiver_token_account,
            token_program: self.token_program,
        }
        .to_account_metas(None);
        metas.extend(self.charity_metas());
        Instruction::new_with_bytes(
            phl_rewards::id(),
            &phl_rewards::instruction::CreateTicketAndClaim { user: self.user.pubkey(), amount, charities }.data(),
            metas,
        )
    }

    fn request_ix(&self, claim_id: u64, amount: u64, custom_delay: Option<i64>) -> Instruction {
        let accounts = phl_rewards::accounts::RequestClaim {
            manager: self.manager.pubkey(),
            config: config_pda(),
            claim_request: claim_pda(claim_id),
            system_program: system_program::ID,
        }
        .to_account_metas(None);
        let user = self.user.pubkey();
        let charities = self.charity_shares([2_500, 1_500]);
        let data = match custom_delay {
            Some(delay) => {
                phl_rewards::instruction::RequestCustomClaim { claim_id, user, amount, charities, delay }.data()
            }
            None => phl_rewards::instruction::RequestClaim { claim_id, user, amount, charities }.data(),
        };
        Instruction::new_with_bytes(phl_rewards::id(), &data, accounts)
    }

    fn request(&mut self, claim_id: u64, amount: u64, custom_delay: Option<i64>) {
        let manager = self.manager.insecure_clone();
        self.send(self.request_ix(claim_id, amount, custom_delay), &manager).unwrap();
    }

    fn execute_claim_ix(&self, caller: &Pubkey, claim_id: u64, instant: bool) -> Instruction {
        let mut metas = phl_rewards::accounts::ExecuteClaim {
            caller: *caller,
            config: config_pda(),
            claim_request: claim_pda(claim_id),
            mint: self.mint,
            vault: vault_pda(),
            user_token_account: self.user_token_account,
            fee_receiver_token_account: self.fee_receiver_token_account,
            token_program: self.token_program,
        }
        .to_account_metas(None);
        metas.extend(self.charity_metas());
        let data = if instant {
            phl_rewards::instruction::ClaimSingleInstant {}.data()
        } else {
            phl_rewards::instruction::Claim {}.data()
        };
        Instruction::new_with_bytes(phl_rewards::id(), &data, metas)
    }

    fn cancel_ix(&self, signer: &Pubkey, claim_id: u64) -> Instruction {
        Instruction::new_with_bytes(
            phl_rewards::id(),
            &phl_rewards::instruction::CancelClaim {}.data(),
            phl_rewards::accounts::CancelClaim { manager: *signer, config: config_pda(), claim_request: claim_pda(claim_id) }
                .to_account_metas(None),
        )
    }

    fn update_config_ix(&self, signer: &Pubkey, params: UpdateConfigParams) -> Instruction {
        Instruction::new_with_bytes(
            phl_rewards::id(),
            &phl_rewards::instruction::UpdateConfig { params }.data(),
            phl_rewards::accounts::ManagerOnly { config: config_pda(), manager: *signer }.to_account_metas(None),
        )
    }

    fn assert_split_paid(&self, amount: u64) {
        assert_eq!(self.balance(&self.user_token_account), amount / 2);
        assert_eq!(self.balance(&self.fee_receiver_token_account), amount / 10);
        assert_eq!(self.balance(&self.charities[0].token_account), amount / 4);
        assert_eq!(self.balance(&self.charities[1].token_account), amount * 15 / 100);
        assert_eq!(self.balance(&vault_pda()), VAULT_FUNDING - amount);
    }
}

fn fee_receiver() -> Pubkey {
    Pubkey::new_from_array([9u8; 32])
}

fn run_create_ticket_and_claim(token_program: Pubkey) {
    let mut env = Env::new(token_program);
    env.initialize();
    let config = env.config();
    assert_eq!(config.manager, env.manager.pubkey());
    assert_eq!(config.max_claim_amount, 5_000 * ONE_TOKEN);
    assert_eq!(config.claim_count, 0);

    let amount = 1_000 * ONE_TOKEN;
    let manager = env.manager.insecure_clone();
    let instruction = env.create_ticket_and_claim_ix(&manager.pubkey(), amount, env.charity_shares([2_500, 1_500]));
    env.send(instruction, &manager).unwrap();

    env.assert_split_paid(amount);
    assert_eq!(env.config().claim_count, 1);
}

#[test]
fn create_ticket_and_claim_splits_spl_token() {
    run_create_ticket_and_claim(anchor_spl::token::ID);
}

#[test]
fn create_ticket_and_claim_splits_token_2022() {
    run_create_ticket_and_claim(anchor_spl::token_2022::ID);
}

#[test]
fn initialize_rejects_shares_above_total() {
    let mut env = Env::new(anchor_spl::token::ID);
    let manager = env.manager.insecure_clone();
    let instruction = env.initialize_ix(6_000, 4_000, 1_000);
    env.expect_error(instruction, &manager, RewardsError::SharesExceedTotal);
    let instruction = env.initialize_ix(0, 4_000, 1_000);
    env.expect_error(instruction, &manager, RewardsError::InvalidSharePercent);
}

#[test]
fn create_ticket_and_claim_rejects_invalid_requests() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let manager = env.manager.insecure_clone();
    let outsider = env.user.insecure_clone();

    let instruction = env.create_ticket_and_claim_ix(&outsider.pubkey(), ONE_TOKEN, env.charity_shares([2_500, 1_500]));
    env.expect_error(instruction, &outsider, RewardsError::UnauthorizedSender);

    let instruction = env.create_ticket_and_claim_ix(&manager.pubkey(), 0, env.charity_shares([2_500, 1_500]));
    env.expect_error(instruction, &manager, RewardsError::InvalidAmount);

    let instruction =
        env.create_ticket_and_claim_ix(&manager.pubkey(), 5_000 * ONE_TOKEN + 1, env.charity_shares([2_500, 1_500]));
    env.expect_error(instruction, &manager, RewardsError::AmountExceedsMaxClaimLimit);

    let instruction = env.create_ticket_and_claim_ix(&manager.pubkey(), ONE_TOKEN, env.charity_shares([2_500, 1_501]));
    env.expect_error(instruction, &manager, RewardsError::ExceedsCharityShare);

    let mut wrong_receiver = env.charity_shares([2_500, 1_500]);
    wrong_receiver[1].receiver = Pubkey::new_unique();
    let instruction = env.create_ticket_and_claim_ix(&manager.pubkey(), ONE_TOKEN, wrong_receiver);
    env.expect_error(instruction, &manager, RewardsError::InvalidCharityAccount);

    let mut missing_charity_account = env.create_ticket_and_claim_ix(&manager.pubkey(), ONE_TOKEN, env.charity_shares([2_500, 1_500]));
    missing_charity_account.accounts.pop();
    env.expect_error(missing_charity_account, &manager, RewardsError::MissingCharityAccount);

    assert_eq!(env.config().claim_count, 0);
}

#[test]
fn request_claim_waits_for_delay_then_anyone_can_claim() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let amount = 200 * ONE_TOKEN;
    env.request(1, amount, None);

    let request = env.claim_request(1);
    assert_eq!(request.user, env.user.pubkey());
    assert_eq!(request.claim_time, NOW + CLAIM_DELAY);
    assert_eq!(request.status, ClaimStatus::Pending);
    assert_eq!(request.charities.len(), 2);

    let caller = Keypair::new();
    env.svm.airdrop(&caller.pubkey(), 1_000_000_000).unwrap();
    let instruction = env.execute_claim_ix(&caller.pubkey(), 1, false);
    env.expect_error(instruction, &caller, RewardsError::RequestIsNotClaimableYet);

    env.set_time(NOW + CLAIM_DELAY);
    let instruction = env.execute_claim_ix(&caller.pubkey(), 1, false);
    env.send(instruction, &caller).unwrap();
    env.assert_split_paid(amount);
    assert_eq!(env.claim_request(1).status, ClaimStatus::Claimed);

    let instruction = env.execute_claim_ix(&caller.pubkey(), 1, false);
    env.expect_error(instruction, &caller, RewardsError::RequestShouldBePending);
}

#[test]
fn request_custom_claim_uses_given_delay() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    env.request(1, ONE_TOKEN, Some(60));
    assert_eq!(env.claim_request(1).claim_time, NOW + 60);

    let manager = env.manager.insecure_clone();
    let instruction = env.request_ix(1, ONE_TOKEN, Some(-1));
    assert!(env.send(instruction, &manager).is_err());
    let instruction = env.request_ix(2, ONE_TOKEN, Some(-1));
    env.expect_error(instruction, &manager, RewardsError::InvalidClaimDelay);
}

#[test]
fn request_claim_requires_sequential_id_and_manager() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let manager = env.manager.insecure_clone();
    let instruction = env.request_ix(2, ONE_TOKEN, None);
    env.expect_error(instruction, &manager, RewardsError::InvalidClaimId);

    let instruction = env.create_ticket_and_claim_ix(&manager.pubkey(), ONE_TOKEN, env.charity_shares([2_500, 1_500]));
    env.send(instruction, &manager).unwrap();
    env.request(2, ONE_TOKEN, None);
    assert_eq!(env.config().claim_count, 2);

    let outsider = env.user.insecure_clone();
    let mut instruction = env.request_ix(3, ONE_TOKEN, None);
    instruction.accounts[0] = AccountMeta::new(outsider.pubkey(), true);
    env.expect_error(instruction, &outsider, RewardsError::UnauthorizedSender);
}

#[test]
fn claim_single_instant_is_manager_only_and_skips_delay() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let amount = 40 * ONE_TOKEN;
    env.request(1, amount, None);

    let outsider = env.user.insecure_clone();
    let instruction = env.execute_claim_ix(&outsider.pubkey(), 1, true);
    env.expect_error(instruction, &outsider, RewardsError::UnauthorizedSender);

    let manager = env.manager.insecure_clone();
    let instruction = env.execute_claim_ix(&manager.pubkey(), 1, true);
    env.send(instruction, &manager).unwrap();
    env.assert_split_paid(amount);
}

#[test]
fn cancel_claim_blocks_payout() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    env.request(1, ONE_TOKEN, Some(0));

    let outsider = env.user.insecure_clone();
    let instruction = env.cancel_ix(&outsider.pubkey(), 1);
    env.expect_error(instruction, &outsider, RewardsError::UnauthorizedSender);

    let manager = env.manager.insecure_clone();
    let instruction = env.cancel_ix(&manager.pubkey(), 1);
    env.send(instruction, &manager).unwrap();
    assert_eq!(env.claim_request(1).status, ClaimStatus::Rejected);

    let instruction = env.cancel_ix(&manager.pubkey(), 1);
    env.expect_error(instruction, &manager, RewardsError::RequestShouldBePending);
    let instruction = env.execute_claim_ix(&manager.pubkey(), 1, false);
    env.expect_error(instruction, &manager, RewardsError::RequestShouldBePending);
    assert_eq!(env.balance(&vault_pda()), VAULT_FUNDING);
}

#[test]
fn update_config_rotates_manager_and_withdraw_drains_vault() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let old_manager = env.manager.insecure_clone();
    let new_manager = Keypair::new();
    env.svm.airdrop(&new_manager.pubkey(), 1_000_000_000).unwrap();

    let instruction = env.update_config_ix(
        &old_manager.pubkey(),
        UpdateConfigParams { manager: Some(new_manager.pubkey()), claim_delay: Some(0), ..Default::default() },
    );
    env.send(instruction, &old_manager).unwrap();
    let config = env.config();
    assert_eq!(config.manager, new_manager.pubkey());
    assert_eq!(config.claim_delay, 0);
    assert_eq!(config.user_share_bps, 5_000);

    let instruction = env.update_config_ix(&old_manager.pubkey(), UpdateConfigParams::default());
    env.expect_error(instruction, &old_manager, RewardsError::UnauthorizedSender);
    let instruction = env.update_config_ix(
        &new_manager.pubkey(),
        UpdateConfigParams { user_share_bps: Some(6_000), ..Default::default() },
    );
    env.expect_error(instruction, &new_manager, RewardsError::SharesExceedTotal);

    let destination = env.put_token_account(new_manager.pubkey(), 0);
    let withdraw_ix = |signer: Pubkey| {
        Instruction::new_with_bytes(
            phl_rewards::id(),
            &phl_rewards::instruction::Withdraw { amount: VAULT_FUNDING }.data(),
            phl_rewards::accounts::Withdraw {
                config: config_pda(),
                manager: signer,
                mint: env.mint,
                vault: vault_pda(),
                destination,
                token_program: env.token_program,
            }
            .to_account_metas(None),
        )
    };
    let old_attempt = withdraw_ix(old_manager.pubkey());
    let new_attempt = withdraw_ix(new_manager.pubkey());
    env.expect_error(old_attempt, &old_manager, RewardsError::UnauthorizedSender);
    env.send(new_attempt, &new_manager).unwrap();
    assert_eq!(env.balance(&destination), VAULT_FUNDING);
    assert_eq!(env.balance(&vault_pda()), 0);
}
