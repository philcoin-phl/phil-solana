use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::token::spl_token::state::{Account as TokenAccountState, AccountState, Mint as MintState},
    litesvm::LiteSVM,
    phl_airdrop::{
        constants::{CAMPAIGN_SEED, CONFIG_SEED, VAULT_SEED, WHITELIST_SEED},
        error::AirdropError,
        state::{Campaign, Config, WhitelistEntry},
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
const PER_WALLET: u64 = 100;
const START: i64 = 1_000;
const END: i64 = 2_000;

struct Env {
    svm: LiteSVM,
    admin: Keypair,
    mint: Pubkey,
    token_program: Pubkey,
}

fn config_pda() -> Pubkey {
    Pubkey::find_program_address(&[CONFIG_SEED], &phl_airdrop::id()).0
}

fn campaign_pda(id: u64) -> Pubkey {
    Pubkey::find_program_address(&[CAMPAIGN_SEED, &id.to_le_bytes()], &phl_airdrop::id()).0
}

fn vault_pda(campaign: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[VAULT_SEED, campaign.as_ref()], &phl_airdrop::id()).0
}

fn whitelist_pda(campaign: &Pubkey, user: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[WHITELIST_SEED, campaign.as_ref(), user.as_ref()], &phl_airdrop::id()).0
}

fn custom_error(error: AirdropError) -> String {
    format!("Custom({})", u32::from(error))
}

impl Env {
    fn new(token_program: Pubkey) -> Self {
        let mut svm = LiteSVM::new();
        let bytes = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/phl_airdrop.so"));
        svm.add_program(phl_airdrop::id(), bytes).unwrap();
        let admin = Keypair::new();
        svm.airdrop(&admin.pubkey(), 10_000_000_000).unwrap();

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

        let mut env = Env { svm, admin, mint, token_program };
        env.set_time(START);
        env
    }

    fn set_time(&mut self, unix_timestamp: i64) {
        let mut clock: Clock = self.svm.get_sysvar();
        clock.unix_timestamp = unix_timestamp;
        self.svm.set_sysvar(&clock);
    }

    fn funded_user(&mut self, balance: u64) -> (Keypair, Pubkey) {
        let user = Keypair::new();
        self.svm.airdrop(&user.pubkey(), 10_000_000_000).unwrap();
        let token_account = Pubkey::new_unique();
        let mut data = vec![0u8; TokenAccountState::LEN];
        TokenAccountState {
            mint: self.mint,
            owner: user.pubkey(),
            amount: balance,
            delegate: None.into(),
            state: AccountState::Initialized,
            is_native: None.into(),
            delegated_amount: 0,
            close_authority: None.into(),
        }
        .pack_into_slice(&mut data);
        self.svm
            .set_account(
                token_account,
                Account { lamports: 1_000_000_000, data, owner: self.token_program, executable: false, rent_epoch: 0 },
            )
            .unwrap();
        (user, token_account)
    }

    fn send(&mut self, instruction: Instruction, signer: &Keypair) -> Result<(), String> {
        self.svm.expire_blockhash();
        let blockhash = self.svm.latest_blockhash();
        let message = Message::new_with_blockhash(&[instruction], Some(&signer.pubkey()), &blockhash);
        let transaction = VersionedTransaction::try_new(VersionedMessage::Legacy(message), &[signer]).unwrap();
        self.svm.send_transaction(transaction).map(|_| ()).map_err(|failure| format!("{:?}", failure.err))
    }

    fn expect_error(&mut self, instruction: Instruction, signer: &Keypair, error: AirdropError) {
        let result = self.send(instruction, signer);
        let failure = result.expect_err("transaction should fail");
        assert!(failure.contains(&custom_error(error)), "expected {}, got {}", custom_error(error), failure);
    }

    fn token_balance(&self, token_account: &Pubkey) -> u64 {
        TokenAccountState::unpack(&self.svm.get_account(token_account).unwrap().data).unwrap().amount
    }

    fn campaign(&self, id: u64) -> Campaign {
        let account = self.svm.get_account(&campaign_pda(id)).unwrap();
        Campaign::try_deserialize(&mut account.data.as_slice()).unwrap()
    }

    fn config(&self) -> Config {
        let account = self.svm.get_account(&config_pda()).unwrap();
        Config::try_deserialize(&mut account.data.as_slice()).unwrap()
    }

    fn initialize_ix(&self, payer: Pubkey, admin: Pubkey) -> Instruction {
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::Initialize { admin }.data(),
            phl_airdrop::accounts::Initialize { payer, config: config_pda(), mint: self.mint, system_program: system_program::ID }
                .to_account_metas(None),
        )
    }

    fn initialize(&mut self) {
        let instruction = self.initialize_ix(self.admin.pubkey(), self.admin.pubkey());
        let admin = self.admin.insecure_clone();
        self.send(instruction, &admin).unwrap();
    }

    fn propose_ix(&self, proposer: &Pubkey, proposer_token_account: &Pubkey, id: u64, start: i64, end: i64, total: u64, per_wallet: u64) -> Instruction {
        let campaign = campaign_pda(id);
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::ProposeCampaign {
                campaign_id: id,
                start_time: start,
                end_time: end,
                total_allocation: total,
                per_wallet_amount: per_wallet,
                user_id: 42,
            }
            .data(),
            phl_airdrop::accounts::ProposeCampaign {
                proposer: *proposer,
                config: config_pda(),
                mint: self.mint,
                campaign,
                vault: vault_pda(&campaign),
                proposer_token_account: *proposer_token_account,
                token_program: self.token_program,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn approve_ix(&self, admin: &Pubkey, id: u64) -> Instruction {
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::ApproveCampaign {}.data(),
            phl_airdrop::accounts::ApproveCampaign { config: config_pda(), admin: *admin, campaign: campaign_pda(id) }
                .to_account_metas(None),
        )
    }

    fn manage_accounts(authority: &Pubkey, id: u64) -> Vec<anchor_lang::solana_program::instruction::AccountMeta> {
        phl_airdrop::accounts::ManageCampaign { config: config_pda(), authority: *authority, campaign: campaign_pda(id) }
            .to_account_metas(None)
    }

    fn update_end_ix(&self, authority: &Pubkey, id: u64, new_end_time: i64) -> Instruction {
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::UpdateCampaignEndDate { new_end_time }.data(),
            Self::manage_accounts(authority, id),
        )
    }

    fn pause_ix(&self, authority: &Pubkey, id: u64) -> Instruction {
        Instruction::new_with_bytes(phl_airdrop::id(), &phl_airdrop::instruction::PauseCampaign {}.data(), Self::manage_accounts(authority, id))
    }

    fn unpause_ix(&self, authority: &Pubkey, id: u64) -> Instruction {
        Instruction::new_with_bytes(phl_airdrop::id(), &phl_airdrop::instruction::UnpauseCampaign {}.data(), Self::manage_accounts(authority, id))
    }

    fn delete_ix(&self, authority: &Pubkey, id: u64, owner_token_account: &Pubkey) -> Instruction {
        let campaign = campaign_pda(id);
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::DeleteCampaign {}.data(),
            phl_airdrop::accounts::DeleteCampaign {
                config: config_pda(),
                authority: *authority,
                campaign,
                mint: self.mint,
                vault: vault_pda(&campaign),
                owner_token_account: *owner_token_account,
                token_program: self.token_program,
            }
            .to_account_metas(None),
        )
    }

    fn whitelist_ix(&self, payer: &Pubkey, id: u64, user: &Pubkey) -> Instruction {
        let campaign = campaign_pda(id);
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::AddToWhitelist { user: *user, user_id: 7 }.data(),
            phl_airdrop::accounts::AddToWhitelist {
                payer: *payer,
                campaign,
                whitelist_entry: whitelist_pda(&campaign, user),
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn claim_ix_for_entry(&self, claimant: &Pubkey, id: u64, entry_owner: &Pubkey, claimant_token_account: &Pubkey) -> Instruction {
        let campaign = campaign_pda(id);
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::Claim {}.data(),
            phl_airdrop::accounts::Claim {
                claimant: *claimant,
                config: config_pda(),
                campaign,
                whitelist_entry: whitelist_pda(&campaign, entry_owner),
                mint: self.mint,
                vault: vault_pda(&campaign),
                claimant_token_account: *claimant_token_account,
                token_program: self.token_program,
            }
            .to_account_metas(None),
        )
    }

    fn claim_ix(&self, claimant: &Pubkey, id: u64, claimant_token_account: &Pubkey) -> Instruction {
        self.claim_ix_for_entry(claimant, id, claimant, claimant_token_account)
    }

    fn approved_campaign(&mut self, total: u64) -> (Keypair, Pubkey) {
        let (owner, owner_tokens) = self.funded_user(total);
        let id = self.config().campaign_count + 1;
        let instruction = self.propose_ix(&owner.pubkey(), &owner_tokens, id, START, END, total, PER_WALLET);
        self.send(instruction, &owner).unwrap();
        let instruction = self.approve_ix(&self.admin.pubkey(), id);
        let admin = self.admin.insecure_clone();
        self.send(instruction, &admin).unwrap();
        (owner, owner_tokens)
    }

    fn join(&mut self, id: u64) -> (Keypair, Pubkey) {
        let (user, user_tokens) = self.funded_user(0);
        let instruction = self.whitelist_ix(&user.pubkey(), id, &user.pubkey());
        self.send(instruction, &user).unwrap();
        (user, user_tokens)
    }
}

fn run_happy_path(token_program: Pubkey) {
    let mut env = Env::new(token_program);
    env.initialize();
    let (owner, owner_tokens) = env.funded_user(1_000);

    let instruction = env.propose_ix(&owner.pubkey(), &owner_tokens, 1, START, END, 300, PER_WALLET);
    env.send(instruction, &owner).unwrap();
    let campaign = env.campaign(1);
    assert_eq!(env.token_balance(&owner_tokens), 700);
    assert_eq!(env.token_balance(&vault_pda(&campaign_pda(1))), 300);
    assert_eq!(campaign.owner, owner.pubkey());
    assert_eq!(campaign.owner_user_id, 42);
    assert!(!campaign.approved);
    assert_eq!(env.config().campaign_count, 1);

    let instruction = env.approve_ix(&env.admin.pubkey(), 1);
    let admin = env.admin.insecure_clone();
    env.send(instruction, &admin).unwrap();
    assert!(env.campaign(1).approved);

    let (alice, alice_tokens) = env.join(1);
    let (bob, bob_tokens) = env.join(1);
    let entry_account = env.svm.get_account(&whitelist_pda(&campaign_pda(1), &alice.pubkey())).unwrap();
    let entry = WhitelistEntry::try_deserialize(&mut entry_account.data.as_slice()).unwrap();
    assert_eq!(entry.user, alice.pubkey());
    assert_eq!(entry.user_id, 7);
    assert_eq!(env.campaign(1).unclaimed_whitelisted, 2);

    env.set_time(1_500);
    let instruction = env.claim_ix(&alice.pubkey(), 1, &alice_tokens);
    env.send(instruction, &alice).unwrap();
    let instruction = env.claim_ix(&bob.pubkey(), 1, &bob_tokens);
    env.send(instruction, &bob).unwrap();

    assert_eq!(env.token_balance(&alice_tokens), PER_WALLET);
    assert_eq!(env.token_balance(&bob_tokens), PER_WALLET);
    assert_eq!(env.token_balance(&vault_pda(&campaign_pda(1))), 100);
    let campaign = env.campaign(1);
    assert_eq!(campaign.claimed_amount, 200);
    assert_eq!(campaign.unclaimed_whitelisted, 0);
}

#[test]
fn happy_path_spl_token() {
    run_happy_path(anchor_spl::token::ID);
}

#[test]
fn happy_path_token_2022() {
    run_happy_path(anchor_spl::token_2022::ID);
}

#[test]
fn initialize_rejects_second_call_and_default_admin() {
    let mut env = Env::new(anchor_spl::token::ID);
    let admin = env.admin.insecure_clone();
    let instruction = env.initialize_ix(admin.pubkey(), Pubkey::default());
    env.expect_error(instruction, &admin, AirdropError::InvalidAdmin);
    env.initialize();
    let instruction = env.initialize_ix(admin.pubkey(), admin.pubkey());
    assert!(env.send(instruction, &admin).is_err());
    assert_eq!(env.config().admin, admin.pubkey());
    assert_eq!(env.config().mint, env.mint);
}

#[test]
fn update_admin_rotates_and_rejects_others() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let old_admin = env.admin.insecure_clone();
    let (stranger, _) = env.funded_user(0);
    let (new_admin, _) = env.funded_user(0);

    let update = |signer: &Pubkey, new_admin: Pubkey| {
        Instruction::new_with_bytes(
            phl_airdrop::id(),
            &phl_airdrop::instruction::UpdateAdmin { new_admin }.data(),
            phl_airdrop::accounts::UpdateAdmin { config: config_pda(), admin: *signer }.to_account_metas(None),
        )
    };

    env.expect_error(update(&stranger.pubkey(), stranger.pubkey()), &stranger, AirdropError::Unauthorized);
    env.expect_error(update(&old_admin.pubkey(), Pubkey::default()), &old_admin, AirdropError::InvalidNewAdmin);
    env.send(update(&old_admin.pubkey(), new_admin.pubkey()), &old_admin).unwrap();
    assert_eq!(env.config().admin, new_admin.pubkey());

    let (owner, owner_tokens) = env.funded_user(100);
    let instruction = env.propose_ix(&owner.pubkey(), &owner_tokens, 1, START, END, 100, PER_WALLET);
    env.send(instruction, &owner).unwrap();
    let instruction = env.approve_ix(&old_admin.pubkey(), 1);
    env.expect_error(instruction, &old_admin, AirdropError::Unauthorized);
    let instruction = env.approve_ix(&new_admin.pubkey(), 1);
    env.send(instruction, &new_admin).unwrap();
}

#[test]
fn propose_validates_inputs() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let (owner, owner_tokens) = env.funded_user(1_000);
    let key = owner.pubkey();

    let instruction = env.propose_ix(&key, &owner_tokens, 1, END, START, 300, PER_WALLET);
    env.expect_error(instruction, &owner, AirdropError::InvalidTimeRange);
    let instruction = env.propose_ix(&key, &owner_tokens, 1, START, START, 300, PER_WALLET);
    env.expect_error(instruction, &owner, AirdropError::InvalidTimeRange);
    let instruction = env.propose_ix(&key, &owner_tokens, 1, START, END, 0, PER_WALLET);
    env.expect_error(instruction, &owner, AirdropError::InvalidAmounts);
    let instruction = env.propose_ix(&key, &owner_tokens, 1, START, END, 300, 0);
    env.expect_error(instruction, &owner, AirdropError::InvalidAmounts);
    let instruction = env.propose_ix(&key, &owner_tokens, 1, START, END, 250, PER_WALLET);
    env.expect_error(instruction, &owner, AirdropError::UnevenAllocation);
    let instruction = env.propose_ix(&key, &owner_tokens, 2, START, END, 300, PER_WALLET);
    env.expect_error(instruction, &owner, AirdropError::InvalidCampaignId);
    let instruction = env.propose_ix(&key, &owner_tokens, 1, START, END, 2_000, PER_WALLET);
    assert!(env.send(instruction, &owner).is_err());

    let (thief, _) = env.funded_user(0);
    let instruction = env.propose_ix(&thief.pubkey(), &owner_tokens, 1, START, END, 300, PER_WALLET);
    assert!(env.send(instruction, &thief).is_err());

    assert_eq!(env.config().campaign_count, 0);
    assert_eq!(env.token_balance(&owner_tokens), 1_000);
}

#[test]
fn approve_rejects_non_admin_double_approval_and_deleted() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let admin = env.admin.insecure_clone();
    let (owner, owner_tokens) = env.funded_user(200);

    let instruction = env.propose_ix(&owner.pubkey(), &owner_tokens, 1, START, END, 100, PER_WALLET);
    env.send(instruction, &owner).unwrap();
    let instruction = env.approve_ix(&owner.pubkey(), 1);
    env.expect_error(instruction, &owner, AirdropError::Unauthorized);
    let instruction = env.approve_ix(&admin.pubkey(), 1);
    env.send(instruction, &admin).unwrap();
    let instruction = env.approve_ix(&admin.pubkey(), 1);
    env.expect_error(instruction, &admin, AirdropError::AlreadyApproved);

    let instruction = env.propose_ix(&owner.pubkey(), &owner_tokens, 2, START, END, 100, PER_WALLET);
    env.send(instruction, &owner).unwrap();
    let instruction = env.delete_ix(&owner.pubkey(), 2, &owner_tokens);
    env.send(instruction, &owner).unwrap();
    let instruction = env.approve_ix(&admin.pubkey(), 2);
    env.expect_error(instruction, &admin, AirdropError::Deleted);
}

#[test]
fn whitelist_enforces_state_time_and_allocation() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let (owner, owner_tokens) = env.funded_user(200);
    let (user, _) = env.funded_user(0);
    let key = user.pubkey();

    let instruction = env.propose_ix(&owner.pubkey(), &owner_tokens, 1, START, END, 200, PER_WALLET);
    env.send(instruction, &owner).unwrap();
    let instruction = env.whitelist_ix(&key, 1, &key);
    env.expect_error(instruction, &user, AirdropError::NotApproved);

    let instruction = env.approve_ix(&env.admin.pubkey(), 1);
    let admin = env.admin.insecure_clone();
    env.send(instruction, &admin).unwrap();

    env.set_time(START - 1);
    let instruction = env.whitelist_ix(&key, 1, &key);
    env.expect_error(instruction, &user, AirdropError::InvalidTimeRange);
    env.set_time(END + 1);
    let instruction = env.whitelist_ix(&key, 1, &key);
    env.expect_error(instruction, &user, AirdropError::InvalidTimeRange);
    env.set_time(START);

    let instruction = env.pause_ix(&owner.pubkey(), 1);
    env.send(instruction, &owner).unwrap();
    let instruction = env.whitelist_ix(&key, 1, &key);
    env.expect_error(instruction, &user, AirdropError::CampaignPaused);
    let instruction = env.unpause_ix(&owner.pubkey(), 1);
    env.send(instruction, &owner).unwrap();

    let instruction = env.whitelist_ix(&key, 1, &key);
    env.send(instruction, &user).unwrap();
    let instruction = env.whitelist_ix(&key, 1, &key);
    assert!(env.send(instruction, &user).is_err());

    env.join(1);
    let (late_user, _) = env.funded_user(0);
    let instruction = env.whitelist_ix(&late_user.pubkey(), 1, &late_user.pubkey());
    env.expect_error(instruction, &late_user, AirdropError::ExceedsAvailableAllocation);

    let instruction = env.delete_ix(&owner.pubkey(), 1, &owner_tokens);
    env.send(instruction, &owner).unwrap();
    let instruction = env.whitelist_ix(&late_user.pubkey(), 1, &late_user.pubkey());
    env.expect_error(instruction, &late_user, AirdropError::Deleted);
}

#[test]
fn claim_rejects_double_claim_time_and_foreign_entries() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    env.approved_campaign(300);
    let (alice, alice_tokens) = env.join(1);
    let (bob, bob_tokens) = env.join(1);
    let (outsider, outsider_tokens) = env.funded_user(0);

    let instruction = env.claim_ix(&outsider.pubkey(), 1, &outsider_tokens);
    assert!(env.send(instruction, &outsider).is_err());

    let instruction = env.claim_ix_for_entry(&outsider.pubkey(), 1, &alice.pubkey(), &outsider_tokens);
    assert!(env.send(instruction, &outsider).is_err());

    let instruction = env.claim_ix(&alice.pubkey(), 1, &bob_tokens);
    assert!(env.send(instruction, &alice).is_err());

    let instruction = env.claim_ix(&alice.pubkey(), 1, &alice_tokens);
    env.send(instruction, &alice).unwrap();
    let instruction = env.claim_ix(&alice.pubkey(), 1, &alice_tokens);
    env.expect_error(instruction, &alice, AirdropError::AlreadyClaimed);

    env.set_time(END + 1);
    let instruction = env.claim_ix(&bob.pubkey(), 1, &bob_tokens);
    env.expect_error(instruction, &bob, AirdropError::InvalidTime);

    let admin = env.admin.insecure_clone();
    let instruction = env.pause_ix(&admin.pubkey(), 1);
    env.send(instruction, &admin).unwrap();
    let instruction = env.claim_ix(&bob.pubkey(), 1, &bob_tokens);
    env.send(instruction, &bob).unwrap();
    assert_eq!(env.token_balance(&alice_tokens), PER_WALLET);
    assert_eq!(env.token_balance(&bob_tokens), PER_WALLET);
    assert_eq!(env.token_balance(&outsider_tokens), 0);
}

#[test]
fn claim_needs_entry_in_that_campaign() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    env.approved_campaign(100);
    let (user, user_tokens) = env.join(1);

    let (owner, owner_tokens) = env.funded_user(100);
    let instruction = env.propose_ix(&owner.pubkey(), &owner_tokens, 2, START, END, 100, PER_WALLET);
    env.send(instruction, &owner).unwrap();
    let claim_on_unapproved = env.claim_ix_for_entry(&user.pubkey(), 2, &user.pubkey(), &user_tokens);
    assert!(env.send(claim_on_unapproved, &user).is_err());

    let instruction = env.claim_ix(&user.pubkey(), 1, &user_tokens);
    env.send(instruction, &user).unwrap();
}

#[test]
fn delete_refunds_unreserved_tokens_and_keeps_whitelisted_claims() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let (owner, owner_tokens) = env.approved_campaign(400);
    let (claimer, claimer_tokens) = env.join(1);
    let (waiter, waiter_tokens) = env.join(1);
    let instruction = env.claim_ix(&claimer.pubkey(), 1, &claimer_tokens);
    env.send(instruction, &claimer).unwrap();

    let (stranger, stranger_tokens) = env.funded_user(0);
    let instruction = env.delete_ix(&stranger.pubkey(), 1, &owner_tokens);
    env.expect_error(instruction, &stranger, AirdropError::Unauthorized);
    let instruction = env.delete_ix(&owner.pubkey(), 1, &stranger_tokens);
    assert!(env.send(instruction, &owner).is_err());

    let instruction = env.delete_ix(&owner.pubkey(), 1, &owner_tokens);
    env.send(instruction, &owner).unwrap();
    assert_eq!(env.token_balance(&owner_tokens), 200);
    assert_eq!(env.token_balance(&vault_pda(&campaign_pda(1))), 100);
    let campaign = env.campaign(1);
    assert!(campaign.deleted);
    assert_eq!(campaign.total_allocation, 200);

    let instruction = env.delete_ix(&owner.pubkey(), 1, &owner_tokens);
    env.expect_error(instruction, &owner, AirdropError::AlreadyDeleted);

    env.set_time(END + 1_000);
    let instruction = env.claim_ix(&waiter.pubkey(), 1, &waiter_tokens);
    env.send(instruction, &waiter).unwrap();
    assert_eq!(env.token_balance(&waiter_tokens), PER_WALLET);
    assert_eq!(env.token_balance(&vault_pda(&campaign_pda(1))), 0);
}

#[test]
fn admin_can_delete_and_refund_goes_to_owner() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let (_, owner_tokens) = env.approved_campaign(300);
    let admin = env.admin.insecure_clone();
    let instruction = env.delete_ix(&admin.pubkey(), 1, &owner_tokens);
    env.send(instruction, &admin).unwrap();
    assert_eq!(env.token_balance(&owner_tokens), 300);
}

#[test]
fn end_date_update_rules() {
    let mut env = Env::new(anchor_spl::token::ID);
    env.initialize();
    let (owner, owner_tokens) = env.approved_campaign(100);
    let (stranger, _) = env.funded_user(0);
    env.set_time(1_500);

    let instruction = env.update_end_ix(&stranger.pubkey(), 1, 3_000);
    env.expect_error(instruction, &stranger, AirdropError::Unauthorized);
    let instruction = env.update_end_ix(&owner.pubkey(), 1, 1_499);
    env.expect_error(instruction, &owner, AirdropError::EndDateInPast);
    env.set_time(500);
    let instruction = env.update_end_ix(&owner.pubkey(), 1, START);
    env.expect_error(instruction, &owner, AirdropError::EndBeforeStart);

    let instruction = env.update_end_ix(&owner.pubkey(), 1, 3_000);
    env.send(instruction, &owner).unwrap();
    assert_eq!(env.campaign(1).end_time, 3_000);
    let admin = env.admin.insecure_clone();
    let instruction = env.update_end_ix(&admin.pubkey(), 1, 4_000);
    env.send(instruction, &admin).unwrap();
    assert_eq!(env.campaign(1).end_time, 4_000);

    let instruction = env.pause_ix(&stranger.pubkey(), 1);
    env.expect_error(instruction, &stranger, AirdropError::Unauthorized);

    let instruction = env.delete_ix(&owner.pubkey(), 1, &owner_tokens);
    env.send(instruction, &owner).unwrap();
    let instruction = env.update_end_ix(&owner.pubkey(), 1, 5_000);
    env.expect_error(instruction, &owner, AirdropError::Deleted);
}
