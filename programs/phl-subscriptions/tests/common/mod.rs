#![allow(dead_code)]

use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, program_option::COption, program_pack::Pack, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::token::spl_token,
    litesvm::LiteSVM,
    solana_account::Account,
    solana_clock::Clock,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

pub const DAY: i64 = 86_400;
pub const START_TIMESTAMP: i64 = 1_700_000_000;

pub struct Harness {
    pub svm: LiteSVM,
    pub payer: Keypair,
    pub admin: Keypair,
    pub keeper: Keypair,
    pub executive: Pubkey,
    pub development: Pubkey,
}

impl Harness {
    pub fn new() -> Self {
        let mut svm = LiteSVM::new();
        let bytes = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/phl_subscriptions.so"));
        svm.add_program(phl_subscriptions::id(), bytes).unwrap();
        let payer = Keypair::new();
        let admin = Keypair::new();
        let keeper = Keypair::new();
        for signer in [&payer, &admin, &keeper] {
            svm.airdrop(&signer.pubkey(), 10_000_000_000).unwrap();
        }
        let mut harness = Self {
            svm,
            payer,
            admin,
            keeper,
            executive: Pubkey::new_unique(),
            development: Pubkey::new_unique(),
        };
        harness.set_time(START_TIMESTAMP);
        harness
    }

    pub fn now(&self) -> i64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp
    }

    pub fn set_time(&mut self, timestamp: i64) {
        let mut clock = self.svm.get_sysvar::<Clock>();
        clock.unix_timestamp = timestamp;
        self.svm.set_sysvar(&clock);
    }

    pub fn warp(&mut self, seconds: i64) {
        let target = self.now() + seconds;
        self.set_time(target);
    }

    pub fn new_user(&mut self) -> Keypair {
        let user = Keypair::new();
        self.svm.airdrop(&user.pubkey(), 10_000_000_000).unwrap();
        user
    }

    pub fn create_mint(&mut self, decimals: u8) -> Pubkey {
        let mint = Pubkey::new_unique();
        let state = spl_token::state::Mint {
            mint_authority: COption::Some(self.admin.pubkey()),
            supply: u64::MAX / 2,
            decimals,
            is_initialized: true,
            freeze_authority: COption::None,
        };
        let mut data = vec![0u8; spl_token::state::Mint::LEN];
        state.pack_into_slice(&mut data);
        self.put_token_owned(mint, data);
        mint
    }

    pub fn create_token_account(&mut self, mint: Pubkey, owner: Pubkey, amount: u64) -> Pubkey {
        let address = Pubkey::new_unique();
        let state = spl_token::state::Account {
            mint,
            owner,
            amount,
            delegate: COption::None,
            state: spl_token::state::AccountState::Initialized,
            is_native: COption::None,
            delegated_amount: 0,
            close_authority: COption::None,
        };
        let mut data = vec![0u8; spl_token::state::Account::LEN];
        state.pack_into_slice(&mut data);
        self.put_token_owned(address, data);
        address
    }

    fn put_token_owned(&mut self, address: Pubkey, data: Vec<u8>) {
        let lamports = self.svm.minimum_balance_for_rent_exemption(data.len());
        self.svm
            .set_account(
                address,
                Account { lamports, data, owner: spl_token::ID, executable: false, rent_epoch: 0 },
            )
            .unwrap();
    }

    pub fn token_account(&self, address: Pubkey) -> spl_token::state::Account {
        spl_token::state::Account::unpack(&self.svm.get_account(&address).unwrap().data).unwrap()
    }

    pub fn balance(&self, address: Pubkey) -> u64 {
        self.token_account(address).amount
    }

    pub fn approve(&mut self, owner: &Keypair, source: Pubkey, amount: u64) {
        let instruction =
            spl_token::instruction::approve(&spl_token::ID, &source, &delegate(), &owner.pubkey(), &[], amount)
                .unwrap();
        self.send(&[instruction], &[owner]).unwrap();
    }

    pub fn send(&mut self, instructions: &[Instruction], signers: &[&Keypair]) -> Result<(), String> {
        self.svm.expire_blockhash();
        let blockhash = self.svm.latest_blockhash();
        let fee_payer = signers[0].pubkey();
        let message = Message::new_with_blockhash(instructions, Some(&fee_payer), &blockhash);
        let transaction = VersionedTransaction::try_new(VersionedMessage::Legacy(message), signers).unwrap();
        self.svm
            .send_transaction(transaction)
            .map(|_| ())
            .map_err(|failure| format!("{:?} {}", failure.err, failure.meta.logs.join("\n")))
    }

    pub fn fetch<T: AccountDeserialize>(&self, address: Pubkey) -> T {
        let account = self.svm.get_account(&address).unwrap();
        T::try_deserialize(&mut account.data.as_slice()).unwrap()
    }
}

pub fn instruction(data: impl InstructionData, accounts: impl ToAccountMetas) -> Instruction {
    Instruction::new_with_bytes(phl_subscriptions::id(), &data.data(), accounts.to_account_metas(None))
}

pub fn pda(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &phl_subscriptions::id()).0
}

pub fn delegate() -> Pubkey {
    pda(&[phl_subscriptions::DELEGATE_SEED])
}

pub fn system() -> Pubkey {
    system_program::ID
}

pub fn expect_error(result: Result<(), String>, code: &str) {
    let message = result.expect_err("transaction should fail");
    assert!(message.contains(code), "expected {code}, got: {message}");
}

pub fn payment_accounts(
    mint: Pubkey,
    source: Pubkey,
    executive_destination: Pubkey,
    development_destination: Pubkey,
) -> phl_subscriptions::accounts::PaymentAccounts {
    phl_subscriptions::accounts::PaymentAccounts {
        mint,
        source,
        executive_destination,
        development_destination,
        delegate: delegate(),
        token_program: spl_token::ID,
    }
}

impl Harness {
    pub fn set_token_balance(&mut self, address: Pubkey, amount: u64) {
        let mut state = self.token_account(address);
        state.amount = amount;
        let mut data = vec![0u8; spl_token::state::Account::LEN];
        state.pack_into_slice(&mut data);
        self.put_token_owned(address, data);
    }
}
