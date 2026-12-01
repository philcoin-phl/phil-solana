use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::{
            instruction::Instruction, program_option::COption, program_pack::Pack,
            system_program,
        },
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::{associated_token, token::spl_token},
    ed25519_dalek::{Signer as DalekSigner, SigningKey},
    litesvm::LiteSVM,
    phl_sale::{quote::quote_message, InitializeParams},
    solana_account::Account,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const NOW: i64 = 1_700_000_000;
const MIN_PRICE_E18: u128 = 1_000_000_000_000_000;
const PRICE_E18: u128 = 10_000_000_000_000_000;
const USDT_AMOUNT: u64 = 5_000_000;
const EXPECTED_PHL_OUT: u64 = 500_000_000_000;
const INVENTORY: u64 = 1_000_000_000_000_000;

struct Sale {
    svm: LiteSVM,
    owner: Keypair,
    buyer: Keypair,
    quote_signer: SigningKey,
    treasury: Pubkey,
    usdt_mint: Pubkey,
    phl_mint: Pubkey,
    config: Pubkey,
    phl_vault: Pubkey,
    buyer_usdt: Pubkey,
    buyer_phl: Pubkey,
    treasury_usdt: Pubkey,
}

struct Quote {
    usdt_amount: u64,
    price_e18: u128,
    deadline: i64,
    nonce: [u8; 32],
}

fn valid_quote(nonce_byte: u8) -> Quote {
    Quote {
        usdt_amount: USDT_AMOUNT,
        price_e18: PRICE_E18,
        deadline: NOW + 120,
        nonce: [nonce_byte; 32],
    }
}

fn associated_address(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[owner.as_ref(), spl_token::ID.as_ref(), mint.as_ref()],
        &associated_token::ID,
    )
    .0
}

fn put_mint(svm: &mut LiteSVM, mint: Pubkey, decimals: u8) {
    let mut data = vec![0u8; spl_token::state::Mint::LEN];
    spl_token::state::Mint {
        mint_authority: COption::None,
        supply: u64::MAX,
        decimals,
        is_initialized: true,
        freeze_authority: COption::None,
    }
    .pack_into_slice(&mut data);
    store_token_program_account(svm, mint, data);
}

fn put_token_account(svm: &mut LiteSVM, address: Pubkey, mint: Pubkey, owner: Pubkey, amount: u64) {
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
    store_token_program_account(svm, address, data);
}

fn store_token_program_account(svm: &mut LiteSVM, address: Pubkey, data: Vec<u8>) {
    let lamports = svm.minimum_balance_for_rent_exemption(data.len());
    svm.set_account(
        address,
        Account {
            lamports,
            data,
            owner: spl_token::ID,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();
}

fn token_balance(svm: &LiteSVM, address: &Pubkey) -> u64 {
    spl_token::state::Account::unpack(&svm.get_account(address).unwrap().data)
        .unwrap()
        .amount
}

fn send(svm: &mut LiteSVM, instructions: &[Instruction], signers: &[&Keypair]) -> Result<(), String> {
    svm.expire_blockhash();
    let blockhash = svm.latest_blockhash();
    let message = Message::new_with_blockhash(instructions, Some(&signers[0].pubkey()), &blockhash);
    let transaction =
        VersionedTransaction::try_new(VersionedMessage::Legacy(message), signers).unwrap();
    svm.send_transaction(transaction)
        .map(|_| ())
        .map_err(|failure| failure.meta.logs.join("\n"))
}

fn ed25519_instruction(signing_key: &SigningKey, message: &[u8]) -> Instruction {
    let public_key = signing_key.verifying_key().to_bytes();
    let signature = signing_key.sign(message).to_bytes();
    let header_len: u16 = 16;
    let public_key_offset = header_len;
    let signature_offset = public_key_offset + 32;
    let message_offset = signature_offset + 64;
    let mut data = vec![1u8, 0];
    for field in [
        signature_offset,
        u16::MAX,
        public_key_offset,
        u16::MAX,
        message_offset,
        message.len() as u16,
        u16::MAX,
    ] {
        data.extend_from_slice(&field.to_le_bytes());
    }
    data.extend_from_slice(&public_key);
    data.extend_from_slice(&signature);
    data.extend_from_slice(message);
    Instruction::new_with_bytes(solana_sdk_ids::ed25519_program::ID, &data, vec![])
}

fn setup() -> Sale {
    let mut svm = LiteSVM::new();
    let program_bytes = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/phl_sale.so"));
    svm.add_program(phl_sale::id(), program_bytes).unwrap();
    svm.set_sysvar(&Clock {
        unix_timestamp: NOW,
        ..Clock::default()
    });

    let owner = Keypair::new();
    let buyer = Keypair::new();
    let treasury = Pubkey::new_unique();
    let quote_signer = SigningKey::from_bytes(&[7u8; 32]);
    let usdt_mint = Pubkey::new_unique();
    let phl_mint = Pubkey::new_unique();
    svm.airdrop(&owner.pubkey(), 10_000_000_000).unwrap();
    svm.airdrop(&buyer.pubkey(), 10_000_000_000).unwrap();
    put_mint(&mut svm, usdt_mint, 6);
    put_mint(&mut svm, phl_mint, 9);

    let config = Pubkey::find_program_address(&[phl_sale::CONFIG_SEED], &phl_sale::id()).0;
    let phl_vault = associated_address(&config, &phl_mint);
    let buyer_usdt = associated_address(&buyer.pubkey(), &usdt_mint);
    let buyer_phl = associated_address(&buyer.pubkey(), &phl_mint);
    let treasury_usdt = associated_address(&treasury, &usdt_mint);
    put_token_account(&mut svm, buyer_usdt, usdt_mint, buyer.pubkey(), 1_000_000_000);
    put_token_account(&mut svm, buyer_phl, phl_mint, buyer.pubkey(), 0);
    put_token_account(&mut svm, treasury_usdt, usdt_mint, treasury, 0);

    let initialize = Instruction::new_with_bytes(
        phl_sale::id(),
        &phl_sale::instruction::Initialize {
            params: InitializeParams {
                owner: owner.pubkey(),
                quote_signer: Pubkey::new_from_array(quote_signer.verifying_key().to_bytes()),
                treasury,
                min_price_e18: MIN_PRICE_E18,
                max_usdt_per_tx: 0,
            },
        }
        .data(),
        phl_sale::accounts::Initialize {
            payer: owner.pubkey(),
            config,
            usdt_mint,
            phl_mint,
            phl_vault,
            token_program: spl_token::ID,
            associated_token_program: associated_token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    send(&mut svm, &[initialize], &[&owner]).unwrap();
    put_token_account(&mut svm, phl_vault, phl_mint, config, INVENTORY);

    Sale {
        svm,
        owner,
        buyer,
        quote_signer,
        treasury,
        usdt_mint,
        phl_mint,
        config,
        phl_vault,
        buyer_usdt,
        buyer_phl,
        treasury_usdt,
    }
}

impl Sale {
    fn buy_instruction(&self, quote: &Quote) -> Instruction {
        let used_quote = Pubkey::find_program_address(
            &[phl_sale::USED_QUOTE_SEED, quote.nonce.as_ref()],
            &phl_sale::id(),
        )
        .0;
        Instruction::new_with_bytes(
            phl_sale::id(),
            &phl_sale::instruction::Buy {
                usdt_amount: quote.usdt_amount,
                price_e18: quote.price_e18,
                deadline: quote.deadline,
                nonce: quote.nonce,
            }
            .data(),
            phl_sale::accounts::Buy {
                buyer: self.buyer.pubkey(),
                config: self.config,
                used_quote,
                usdt_mint: self.usdt_mint,
                phl_mint: self.phl_mint,
                buyer_usdt: self.buyer_usdt,
                treasury_usdt: self.treasury_usdt,
                phl_vault: self.phl_vault,
                buyer_phl: self.buyer_phl,
                instructions_sysvar: solana_instructions_sysvar::ID,
                token_program: spl_token::ID,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn signed_message(&self, quote: &Quote) -> Vec<u8> {
        quote_message(
            &self.buyer.pubkey(),
            quote.usdt_amount,
            quote.price_e18,
            quote.deadline,
            &quote.nonce,
        )
        .to_vec()
    }

    fn buy_signed_by(&mut self, signing_key: &SigningKey, signed: &Quote, submitted: &Quote) -> Result<(), String> {
        let instructions = [
            ed25519_instruction(signing_key, &self.signed_message(signed)),
            self.buy_instruction(submitted),
        ];
        let buyer = self.buyer.insecure_clone();
        send(&mut self.svm, &instructions, &[&buyer])
    }

    fn buy(&mut self, quote: &Quote) -> Result<(), String> {
        let signing_key = self.quote_signer.clone();
        self.buy_signed_by(&signing_key, quote, quote)
    }

    fn owner_instruction(&self, signer: &Pubkey, data: Vec<u8>) -> Instruction {
        Instruction::new_with_bytes(
            phl_sale::id(),
            &data,
            phl_sale::accounts::OwnerOnly {
                owner: *signer,
                config: self.config,
            }
            .to_account_metas(None),
        )
    }
}

fn assert_failed_with(result: Result<(), String>, expected: &str) {
    let logs = result.expect_err("transaction should fail");
    assert!(logs.contains(expected), "expected `{expected}` in logs:\n{logs}");
}

#[test]
fn buy_with_valid_quote_delivers_phl_and_pays_treasury() {
    let mut sale = setup();
    sale.buy(&valid_quote(1)).unwrap();

    assert_eq!(token_balance(&sale.svm, &sale.buyer_phl), EXPECTED_PHL_OUT);
    assert_eq!(token_balance(&sale.svm, &sale.treasury_usdt), USDT_AMOUNT);
    assert_eq!(token_balance(&sale.svm, &sale.phl_vault), INVENTORY - EXPECTED_PHL_OUT);

    let config_account = sale.svm.get_account(&sale.config).unwrap();
    let config = phl_sale::Config::try_deserialize(&mut config_account.data.as_slice()).unwrap();
    assert_eq!(config.scale, 10u128.pow(21));
    assert_eq!(config.treasury, sale.treasury);
}

#[test]
fn rejects_expired_quote() {
    let mut sale = setup();
    let quote = Quote {
        deadline: NOW - 1,
        ..valid_quote(2)
    };
    assert_failed_with(sale.buy(&quote), "QuoteExpired");
}

#[test]
fn rejects_replayed_quote() {
    let mut sale = setup();
    sale.buy(&valid_quote(3)).unwrap();
    assert_failed_with(sale.buy(&valid_quote(3)), "Program 11111111111111111111111111111111 failed");
    assert_eq!(token_balance(&sale.svm, &sale.buyer_phl), EXPECTED_PHL_OUT);
}

#[test]
fn rejects_quote_from_wrong_signer() {
    let mut sale = setup();
    let impostor = SigningKey::from_bytes(&[9u8; 32]);
    let quote = valid_quote(4);
    assert_failed_with(sale.buy_signed_by(&impostor, &quote, &quote), "InvalidSignature");
}

#[test]
fn rejects_tampered_amount() {
    let mut sale = setup();
    let signed = valid_quote(5);
    let submitted = Quote {
        usdt_amount: USDT_AMOUNT * 2,
        ..valid_quote(5)
    };
    let signing_key = sale.quote_signer.clone();
    assert_failed_with(sale.buy_signed_by(&signing_key, &signed, &submitted), "InvalidSignature");
}

#[test]
fn rejects_missing_ed25519_instruction() {
    let mut sale = setup();
    let instruction = sale.buy_instruction(&valid_quote(6));
    let buyer = sale.buyer.insecure_clone();
    assert_failed_with(
        send(&mut sale.svm, &[instruction], &[&buyer]),
        "MissingEd25519Instruction",
    );
}

#[test]
fn owner_controls_pause_and_withdraw() {
    let mut sale = setup();
    let stranger = Keypair::new();
    sale.svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();

    let stranger_pause = sale.owner_instruction(
        &stranger.pubkey(),
        phl_sale::instruction::SetPaused { paused: true }.data(),
    );
    assert_failed_with(send(&mut sale.svm, &[stranger_pause], &[&stranger]), "Unauthorized");

    let owner = sale.owner.insecure_clone();
    let owner_pause = sale.owner_instruction(
        &owner.pubkey(),
        phl_sale::instruction::SetPaused { paused: true }.data(),
    );
    send(&mut sale.svm, &[owner_pause], &[&owner]).unwrap();
    assert_failed_with(sale.buy(&valid_quote(7)), "Paused");

    let owner_phl = associated_address(&owner.pubkey(), &sale.phl_mint);
    put_token_account(&mut sale.svm, owner_phl, sale.phl_mint, owner.pubkey(), 0);
    let withdraw = Instruction::new_with_bytes(
        phl_sale::id(),
        &phl_sale::instruction::WithdrawPhl { amount: 42 }.data(),
        phl_sale::accounts::WithdrawPhl {
            owner: owner.pubkey(),
            config: sale.config,
            phl_mint: sale.phl_mint,
            phl_vault: sale.phl_vault,
            destination: owner_phl,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
    );
    send(&mut sale.svm, &[withdraw], &[&owner]).unwrap();
    assert_eq!(token_balance(&sale.svm, &owner_phl), 42);
}
