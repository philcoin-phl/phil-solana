use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::{instruction::Instruction, system_instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::{
        associated_token::{
            get_associated_token_address_with_program_id,
            spl_associated_token_account::instruction::create_associated_token_account,
        },
        token::spl_token,
        token_2022::spl_token_2022,
    },
    litesvm::LiteSVM,
    phl_membership::{
        accounts as ix_accounts, instruction as ix_data, kyc::kyc_message, Certificate, Member,
        Membership, MembershipStatus, CERTIFICATE_MINT_SEED, CERTIFICATE_SEED, CONFIG_SEED,
        MEMBERSHIP_SEED, MEMBER_SEED, PAYMENT_TOKEN_SEED,
    },
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const USDT: u64 = 1_000_000;
const PROCESS_FEE: u64 = 5 * USDT;
const TRANSFER_LOCK_SECONDS: i64 = 30 * 86_400;
const ED25519_PROGRAM_ID: Pubkey =
    anchor_lang::pubkey!("Ed25519SigVerify111111111111111111111111111");
const INSTRUCTIONS_SYSVAR_ID: Pubkey =
    anchor_lang::pubkey!("Sysvar1nstructions1111111111111111111111111");
const TOKEN_PROGRAM: Pubkey = spl_token::ID;
const TOKEN_2022_PROGRAM: Pubkey = spl_token_2022::ID;

fn pda(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &phl_membership::id()).0
}

fn config_pda() -> Pubkey {
    pda(&[CONFIG_SEED])
}

fn member_pda(wallet: &Pubkey) -> Pubkey {
    pda(&[MEMBER_SEED, wallet.as_ref()])
}

fn membership_pda(id: u64) -> Pubkey {
    pda(&[MEMBERSHIP_SEED, &id.to_le_bytes()])
}

fn certificate_pda(id: u64) -> Pubkey {
    pda(&[CERTIFICATE_SEED, &id.to_le_bytes()])
}

fn certificate_mint_pda(id: u64) -> Pubkey {
    pda(&[CERTIFICATE_MINT_SEED, &id.to_le_bytes()])
}

fn ata(owner: &Pubkey, mint: &Pubkey, token_program: &Pubkey) -> Pubkey {
    get_associated_token_address_with_program_id(owner, mint, token_program)
}

fn ed25519_instruction(signer: &Keypair, message: &[u8]) -> Instruction {
    let header_len = 16u16;
    let public_key_offset = header_len;
    let signature_offset = public_key_offset + 32;
    let message_offset = signature_offset + 64;
    let mut data = vec![1u8, 0u8];
    for value in [
        signature_offset,
        u16::MAX,
        public_key_offset,
        u16::MAX,
        message_offset,
        message.len() as u16,
        u16::MAX,
    ] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.extend_from_slice(signer.pubkey().as_ref());
    data.extend_from_slice(signer.sign_message(message).as_ref());
    data.extend_from_slice(message);
    Instruction {
        program_id: ED25519_PROGRAM_ID,
        accounts: vec![],
        data,
    }
}

#[derive(Default, Clone, Copy)]
struct ReferralChain {
    l1: Option<Pubkey>,
    l2: Option<Pubkey>,
}

struct Fixture {
    svm: LiteSVM,
    owner: Keypair,
    kyc_signer: Keypair,
    treasury: Pubkey,
    fee_recipient: Pubkey,
    usdt: Pubkey,
}

impl Fixture {
    fn new() -> Self {
        let mut svm = LiteSVM::new();
        let bytes = include_bytes!(concat!(
            env!("CARGO_TARGET_TMPDIR"),
            "/../deploy/phl_membership.so"
        ));
        svm.add_program(phl_membership::id(), bytes).unwrap();
        let owner = Keypair::new();
        svm.airdrop(&owner.pubkey(), 100_000_000_000).unwrap();
        let mut fixture = Self {
            svm,
            kyc_signer: Keypair::new(),
            treasury: Pubkey::new_unique(),
            fee_recipient: Pubkey::new_unique(),
            usdt: Pubkey::default(),
            owner,
        };
        fixture.usdt = fixture.create_usdt_mint();
        for wallet in [fixture.treasury, fixture.fee_recipient] {
            fixture.create_usdt_account(&wallet);
        }
        fixture.initialize();
        fixture
    }

    fn send(&mut self, instructions: &[Instruction], signers: &[&Keypair]) -> Result<(), String> {
        self.svm.expire_blockhash();
        let payer = signers[0].pubkey();
        let message =
            Message::new_with_blockhash(instructions, Some(&payer), &self.svm.latest_blockhash());
        let transaction =
            VersionedTransaction::try_new(VersionedMessage::Legacy(message), signers).unwrap();
        self.svm
            .send_transaction(transaction)
            .map(|_| ())
            .map_err(|failure| format!("{:?}\n{}", failure.err, failure.meta.pretty_logs()))
    }

    fn send_owner(&mut self, instruction: Instruction) {
        let owner = self.owner.insecure_clone();
        self.send(&[instruction], &[&owner]).unwrap();
    }

    fn create_usdt_mint(&mut self) -> Pubkey {
        let mint = Keypair::new();
        let rent = self.svm.minimum_balance_for_rent_exemption(82);
        let owner = self.owner.insecure_clone();
        self.send(
            &[
                system_instruction::create_account(
                    &owner.pubkey(),
                    &mint.pubkey(),
                    rent,
                    82,
                    &TOKEN_PROGRAM,
                ),
                spl_token::instruction::initialize_mint2(
                    &TOKEN_PROGRAM,
                    &mint.pubkey(),
                    &owner.pubkey(),
                    None,
                    6,
                )
                .unwrap(),
            ],
            &[&owner, &mint],
        )
        .unwrap();
        mint.pubkey()
    }

    fn create_usdt_account(&mut self, wallet: &Pubkey) -> Pubkey {
        let owner = self.owner.insecure_clone();
        self.send(
            &[create_associated_token_account(
                &owner.pubkey(),
                wallet,
                &self.usdt,
                &TOKEN_PROGRAM,
            )],
            &[&owner],
        )
        .unwrap();
        ata(wallet, &self.usdt, &TOKEN_PROGRAM)
    }

    fn usdt_account(&self, wallet: &Pubkey) -> Pubkey {
        ata(wallet, &self.usdt, &TOKEN_PROGRAM)
    }

    fn new_buyer(&mut self, usdt_amount: u64) -> Keypair {
        let buyer = Keypair::new();
        self.svm.airdrop(&buyer.pubkey(), 10_000_000_000).unwrap();
        let account = self.create_usdt_account(&buyer.pubkey());
        let owner = self.owner.insecure_clone();
        self.send(
            &[spl_token::instruction::mint_to(
                &TOKEN_PROGRAM,
                &self.usdt,
                &account,
                &owner.pubkey(),
                &[],
                usdt_amount,
            )
            .unwrap()],
            &[&owner],
        )
        .unwrap();
        buyer
    }

    fn balance(&self, token_account: &Pubkey) -> u64 {
        self.svm
            .get_account(token_account)
            .map(|account| u64::from_le_bytes(account.data[64..72].try_into().unwrap()))
            .unwrap_or(0)
    }

    fn mint_supply(&self, mint: &Pubkey) -> u64 {
        let account = self.svm.get_account(mint).unwrap();
        u64::from_le_bytes(account.data[36..44].try_into().unwrap())
    }

    fn read<T: AccountDeserialize>(&self, address: &Pubkey) -> T {
        let account = self.svm.get_account(address).unwrap();
        T::try_deserialize(&mut account.data.as_slice()).unwrap()
    }

    fn next_membership_id(&self) -> u64 {
        self.read::<phl_membership::Config>(&config_pda())
            .next_membership_id
    }

    fn now(&self) -> i64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp
    }

    fn warp(&mut self, seconds: i64) {
        let mut clock = self.svm.get_sysvar::<Clock>();
        clock.unix_timestamp += seconds;
        self.svm.set_sysvar(&clock);
    }

    fn owner_config_ix<T: InstructionData>(&self, data: T) -> Instruction {
        Instruction::new_with_bytes(
            phl_membership::id(),
            &data.data(),
            ix_accounts::OwnerConfig {
                owner: self.owner.pubkey(),
                config: config_pda(),
            }
            .to_account_metas(None),
        )
    }

    fn initialize(&mut self) {
        let initialize = Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::Initialize {
                treasury: self.treasury,
                kyc_signer: self.kyc_signer.pubkey(),
                transfer_lock_duration: TRANSFER_LOCK_SECONDS,
            }
            .data(),
            ix_accounts::Initialize {
                owner: self.owner.pubkey(),
                config: config_pda(),
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        );
        self.send_owner(initialize);
        let add_token = Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::AddPaymentToken { price_usd_e8: 0 }.data(),
            ix_accounts::AddPaymentToken {
                owner: self.owner.pubkey(),
                config: config_pda(),
                payment_mint: self.usdt,
                payment_token: pda(&[PAYMENT_TOKEN_SEED, self.usdt.as_ref()]),
                vault: self.vault(),
                payment_token_program: TOKEN_PROGRAM,
                associated_token_program: anchor_spl::associated_token::ID,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        );
        self.send_owner(add_token);
        let set_fee_recipient = self.owner_config_ix(ix_data::SetFeeRecipient {
            fee_recipient: self.fee_recipient,
        });
        self.send_owner(set_fee_recipient);
        let set_fee = self.owner_config_ix(ix_data::SetProcessFeeUsd {
            process_fee_usd: PROCESS_FEE,
        });
        self.send_owner(set_fee);
    }

    fn vault(&self) -> Pubkey {
        ata(&config_pda(), &self.usdt, &TOKEN_PROGRAM)
    }

    fn referral_accounts(&self, chain: ReferralChain) -> ix_accounts::ReferralAccounts {
        let active = |wallet: Option<Pubkey>| {
            wallet.and_then(|wallet| {
                let address = member_pda(&wallet);
                self.svm.get_account(&address).map(|_| {
                    let member: Member = self.read(&address);
                    (address, membership_pda(member.active_membership))
                })
            })
        };
        let l1 = active(chain.l1);
        let l2 = active(chain.l2);
        ix_accounts::ReferralAccounts {
            referrer_l1_member: l1.map(|pair| pair.0),
            referrer_l1_membership: l1.map(|pair| pair.1),
            referrer_l2_member: l2.map(|pair| pair.0),
            referrer_l2_membership: l2.map(|pair| pair.1),
        }
    }

    fn payout_accounts(&self, chain: ReferralChain) -> ix_accounts::PayoutAccounts {
        ix_accounts::PayoutAccounts {
            treasury_token: self.usdt_account(&self.treasury),
            referrer_l1_token: chain.l1.map(|wallet| self.usdt_account(&wallet)),
            referrer_l2_token: chain.l2.map(|wallet| self.usdt_account(&wallet)),
            fee_token: Some(self.usdt_account(&self.fee_recipient)),
        }
    }

    fn purchase_with_kyc_ix(
        &self,
        buyer: &Pubkey,
        tier: u8,
        max_payment: u64,
        referrer: Option<Pubkey>,
        chain: ReferralChain,
        kyc_expires_at: Option<i64>,
    ) -> Instruction {
        let id = self.next_membership_id();
        let certificate_mint = certificate_mint_pda(id);
        Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::PurchaseMembershipWithKyc {
                tier,
                max_payment,
                referrer,
                kyc_expires_at,
            }
            .data(),
            ix_accounts::PurchaseMembershipWithKyc {
                buyer: *buyer,
                config: config_pda(),
                member: member_pda(buyer),
                membership: membership_pda(id),
                payment_token: pda(&[PAYMENT_TOKEN_SEED, self.usdt.as_ref()]),
                payment_mint: self.usdt,
                buyer_payment_token: self.usdt_account(buyer),
                payouts: self.payout_accounts(chain),
                referral: self.referral_accounts(chain),
                certificate_mint,
                certificate: certificate_pda(id),
                buyer_certificate_token: ata(buyer, &certificate_mint, &TOKEN_2022_PROGRAM),
                instructions_sysvar: INSTRUCTIONS_SYSVAR_ID,
                payment_token_program: TOKEN_PROGRAM,
                certificate_token_program: TOKEN_2022_PROGRAM,
                associated_token_program: anchor_spl::associated_token::ID,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn purchase_ix(&self, buyer: &Pubkey, tier: u8, max_payment: u64) -> Instruction {
        let id = self.next_membership_id();
        Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::PurchaseMembership {
                tier,
                max_payment,
                referrer: None,
            }
            .data(),
            ix_accounts::PurchaseMembership {
                buyer: *buyer,
                config: config_pda(),
                member: member_pda(buyer),
                membership: membership_pda(id),
                payment_token: pda(&[PAYMENT_TOKEN_SEED, self.usdt.as_ref()]),
                payment_mint: self.usdt,
                buyer_payment_token: self.usdt_account(buyer),
                vault: self.vault(),
                referral: self.referral_accounts(ReferralChain::default()),
                payment_token_program: TOKEN_PROGRAM,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn attested_purchase(
        &mut self,
        buyer: &Keypair,
        tier: u8,
        referrer: Option<Pubkey>,
        chain: ReferralChain,
    ) -> Result<u64, String> {
        let id = self.next_membership_id();
        let expires_at = self.now() + 600;
        let attestation = ed25519_instruction(
            &self.kyc_signer.insecure_clone(),
            &kyc_message(&buyer.pubkey(), expires_at),
        );
        let purchase = self.purchase_with_kyc_ix(
            &buyer.pubkey(),
            tier,
            u64::MAX,
            referrer,
            chain,
            Some(expires_at),
        );
        self.send(&[attestation, purchase], &[buyer]).map(|_| id)
    }

    fn approve_and_mint_ix(&self, id: u64) -> Instruction {
        let membership: Membership = self.read(&membership_pda(id));
        let certificate_mint = certificate_mint_pda(id);
        Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::ApproveAndMint {}.data(),
            ix_accounts::ApproveAndMint {
                owner: self.owner.pubkey(),
                config: config_pda(),
                membership: membership_pda(id),
                payment_token: pda(&[PAYMENT_TOKEN_SEED, self.usdt.as_ref()]),
                payment_mint: self.usdt,
                vault: self.vault(),
                payouts: self.payout_accounts(ReferralChain::default()),
                buyer: membership.buyer,
                certificate_mint,
                certificate: certificate_pda(id),
                buyer_certificate_token: ata(
                    &membership.buyer,
                    &certificate_mint,
                    &TOKEN_2022_PROGRAM,
                ),
                payment_token_program: TOKEN_PROGRAM,
                certificate_token_program: TOKEN_2022_PROGRAM,
                associated_token_program: anchor_spl::associated_token::ID,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn refund_ix<T: InstructionData>(&self, data: T, authority: &Pubkey, id: u64) -> Instruction {
        let membership: Membership = self.read(&membership_pda(id));
        Instruction::new_with_bytes(
            phl_membership::id(),
            &data.data(),
            ix_accounts::RefundMembership {
                authority: *authority,
                config: config_pda(),
                membership: membership_pda(id),
                member: member_pda(&membership.buyer),
                payment_token: pda(&[PAYMENT_TOKEN_SEED, self.usdt.as_ref()]),
                payment_mint: self.usdt,
                vault: self.vault(),
                buyer_payment_token: self.usdt_account(&membership.buyer),
                payment_token_program: TOKEN_PROGRAM,
            }
            .to_account_metas(None),
        )
    }

    fn review_ix<T: InstructionData>(&self, data: T, id: u64) -> Instruction {
        Instruction::new_with_bytes(
            phl_membership::id(),
            &data.data(),
            ix_accounts::ReviewMembership {
                owner: self.owner.pubkey(),
                config: config_pda(),
                membership: membership_pda(id),
            }
            .to_account_metas(None),
        )
    }

    fn increment_rejection_ix(&self, wallet: &Pubkey) -> Instruction {
        let member: Member = self.read(&member_pda(wallet));
        Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::IncrementKycRejection { wallet: *wallet }.data(),
            ix_accounts::IncrementKycRejection {
                owner: self.owner.pubkey(),
                config: config_pda(),
                member: member_pda(wallet),
                active_membership: Some(membership_pda(member.active_membership)),
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    fn transfer_certificate_ix(&self, holder: &Pubkey, recipient: &Pubkey, id: u64) -> Instruction {
        let mint = certificate_mint_pda(id);
        Instruction::new_with_bytes(
            phl_membership::id(),
            &ix_data::TransferCertificate {}.data(),
            ix_accounts::TransferCertificate {
                holder: *holder,
                config: config_pda(),
                certificate: certificate_pda(id),
                certificate_mint: mint,
                holder_token: ata(holder, &mint, &TOKEN_2022_PROGRAM),
                recipient: *recipient,
                recipient_token: ata(recipient, &mint, &TOKEN_2022_PROGRAM),
                certificate_token_program: TOKEN_2022_PROGRAM,
                associated_token_program: anchor_spl::associated_token::ID,
                system_program: system_program::ID,
            }
            .to_account_metas(None),
        )
    }
}

fn assert_error(result: Result<(), String>, expected: &str) {
    let logs = result.expect_err("transaction should fail");
    assert!(logs.contains(expected), "expected {expected}, got:\n{logs}");
}

#[test]
fn kyc_signed_purchase_mints_non_transferable_certificate() {
    let mut fixture = Fixture::new();
    let buyer = fixture.new_buyer(1_000 * USDT);

    let id = fixture
        .attested_purchase(&buyer, 1, None, ReferralChain::default())
        .unwrap();

    let membership: Membership = fixture.read(&membership_pda(id));
    assert_eq!(membership.status, MembershipStatus::Minted);
    assert_eq!(membership.amount_paid, 205 * USDT);
    assert_eq!(membership.certificate_mint, certificate_mint_pda(id));
    let member: Member = fixture.read(&member_pda(&buyer.pubkey()));
    assert!(member.kyc_approved);
    assert_eq!(member.active_membership, id);
    let certificate: Certificate = fixture.read(&certificate_pda(id));
    assert_eq!(certificate.holder, buyer.pubkey());
    assert_eq!(certificate.tier, 1);
    assert_eq!(
        certificate.transfer_unlock_time,
        membership.timestamp + TRANSFER_LOCK_SECONDS
    );

    let mint = certificate_mint_pda(id);
    let buyer_certificate = ata(&buyer.pubkey(), &mint, &TOKEN_2022_PROGRAM);
    assert_eq!(fixture.balance(&buyer_certificate), 1);
    assert_eq!(fixture.mint_supply(&mint), 1);
    assert_eq!(fixture.balance(&fixture.usdt_account(&fixture.treasury)), 200 * USDT);
    assert_eq!(fixture.balance(&fixture.usdt_account(&fixture.fee_recipient)), PROCESS_FEE);
    assert_eq!(fixture.balance(&fixture.usdt_account(&buyer.pubkey())), 795 * USDT);

    let recipient = Keypair::new();
    fixture.svm.airdrop(&recipient.pubkey(), 1_000_000_000).unwrap();
    let recipient_certificate = ata(&recipient.pubkey(), &mint, &TOKEN_2022_PROGRAM);
    let direct_transfer = [
        create_associated_token_account(
            &buyer.pubkey(),
            &recipient.pubkey(),
            &mint,
            &TOKEN_2022_PROGRAM,
        ),
        spl_token_2022::instruction::transfer_checked(
            &TOKEN_2022_PROGRAM,
            &buyer_certificate,
            &mint,
            &recipient_certificate,
            &buyer.pubkey(),
            &[],
            1,
            0,
        )
        .unwrap(),
    ];
    assert_error(
        fixture.send(&direct_transfer, &[&buyer]),
        "Transfer is disabled for this mint",
    );

    let locked_transfer = fixture.transfer_certificate_ix(&buyer.pubkey(), &recipient.pubkey(), id);
    assert_error(fixture.send(&[locked_transfer], &[&buyer]), "TransferLocked");

    fixture.warp(TRANSFER_LOCK_SECONDS);
    let unlocked_transfer =
        fixture.transfer_certificate_ix(&buyer.pubkey(), &recipient.pubkey(), id);
    fixture.send(&[unlocked_transfer], &[&buyer]).unwrap();
    assert_eq!(fixture.balance(&buyer_certificate), 0);
    assert_eq!(fixture.balance(&recipient_certificate), 1);
    assert_eq!(fixture.mint_supply(&mint), 1);
    let certificate: Certificate = fixture.read(&certificate_pda(id));
    assert_eq!(certificate.holder, recipient.pubkey());
}

#[test]
fn kyc_purchase_rejects_missing_or_invalid_attestation() {
    let mut fixture = Fixture::new();
    let buyer = fixture.new_buyer(1_000 * USDT);
    let other = Keypair::new();
    let expires_at = fixture.now() + 600;

    let without_kyc = fixture.purchase_with_kyc_ix(
        &buyer.pubkey(),
        1,
        u64::MAX,
        None,
        ReferralChain::default(),
        None,
    );
    assert_error(fixture.send(&[without_kyc], &[&buyer]), "KycNotApproved");

    let purchase = fixture.purchase_with_kyc_ix(
        &buyer.pubkey(),
        1,
        u64::MAX,
        None,
        ReferralChain::default(),
        Some(expires_at),
    );
    assert_error(
        fixture.send(&[purchase.clone()], &[&buyer]),
        "MissingEd25519Instruction",
    );

    let wrong_signer = ed25519_instruction(&other, &kyc_message(&buyer.pubkey(), expires_at));
    assert_error(
        fixture.send(&[wrong_signer, purchase.clone()], &[&buyer]),
        "InvalidKycSignature",
    );

    let kyc_signer = fixture.kyc_signer.insecure_clone();
    let wrong_wallet = ed25519_instruction(&kyc_signer, &kyc_message(&other.pubkey(), expires_at));
    assert_error(
        fixture.send(&[wrong_wallet, purchase.clone()], &[&buyer]),
        "InvalidKycSignature",
    );

    let mut forged = ed25519_instruction(&kyc_signer, &kyc_message(&buyer.pubkey(), expires_at));
    forged.data[48] ^= 0xff;
    let forged_result = fixture.send(&[forged, purchase.clone()], &[&buyer]);
    assert!(forged_result.unwrap_err().contains("InstructionError(0"));

    let expired_at = fixture.now() - 1;
    let expired = ed25519_instruction(&kyc_signer, &kyc_message(&buyer.pubkey(), expired_at));
    let expired_purchase = fixture.purchase_with_kyc_ix(
        &buyer.pubkey(),
        1,
        u64::MAX,
        None,
        ReferralChain::default(),
        Some(expired_at),
    );
    assert_error(
        fixture.send(&[expired, expired_purchase], &[&buyer]),
        "KycAttestationExpired",
    );

    let approve = Instruction::new_with_bytes(
        phl_membership::id(),
        &ix_data::SetKycApproved {
            wallet: buyer.pubkey(),
            approved: true,
        }
        .data(),
        ix_accounts::SetKycApproved {
            owner: fixture.owner.pubkey(),
            config: config_pda(),
            member: member_pda(&buyer.pubkey()),
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    fixture.send_owner(approve);
    let approved_purchase = fixture.purchase_with_kyc_ix(
        &buyer.pubkey(),
        1,
        u64::MAX,
        None,
        ReferralChain::default(),
        None,
    );
    fixture.send(&[approved_purchase], &[&buyer]).unwrap();
}

#[test]
fn referral_split_pays_two_levels() {
    let mut fixture = Fixture::new();
    let first = fixture.new_buyer(2_000 * USDT);
    let second = fixture.new_buyer(2_000 * USDT);
    let third = fixture.new_buyer(2_000 * USDT);
    let none = ReferralChain::default();

    fixture.attested_purchase(&first, 2, None, none).unwrap();
    let treasury = fixture.usdt_account(&fixture.treasury);
    let treasury_before = fixture.balance(&treasury);
    let first_before = fixture.balance(&fixture.usdt_account(&first.pubkey()));

    let second_chain = ReferralChain {
        l1: Some(first.pubkey()),
        l2: None,
    };
    fixture
        .attested_purchase(&second, 2, Some(first.pubkey()), second_chain)
        .unwrap();
    assert_eq!(
        fixture.balance(&fixture.usdt_account(&first.pubkey())) - first_before,
        75 * USDT
    );
    assert_eq!(fixture.balance(&treasury) - treasury_before, 425 * USDT);

    let treasury_before = fixture.balance(&treasury);
    let first_before = fixture.balance(&fixture.usdt_account(&first.pubkey()));
    let second_before = fixture.balance(&fixture.usdt_account(&second.pubkey()));
    let third_chain = ReferralChain {
        l1: Some(second.pubkey()),
        l2: Some(first.pubkey()),
    };
    let id = fixture
        .attested_purchase(&third, 3, Some(second.pubkey()), third_chain)
        .unwrap();
    assert_eq!(
        fixture.balance(&fixture.usdt_account(&second.pubkey())) - second_before,
        150 * USDT
    );
    assert_eq!(
        fixture.balance(&fixture.usdt_account(&first.pubkey())) - first_before,
        50 * USDT
    );
    assert_eq!(fixture.balance(&treasury) - treasury_before, 800 * USDT);

    let membership: Membership = fixture.read(&membership_pda(id));
    assert_eq!(membership.referrer_l1, second.pubkey());
    assert_eq!(membership.referrer_l2, first.pubkey());
    assert_eq!(membership.referral_l1_paid, 150 * USDT);
    assert_eq!(membership.referral_l2_paid, 50 * USDT);

    let missing_referrer_accounts = fixture.new_buyer(2_000 * USDT);
    let set_referrer = ReferralChain {
        l1: Some(third.pubkey()),
        l2: None,
    };
    let skip_l2 = fixture.purchase_with_kyc_ix(
        &missing_referrer_accounts.pubkey(),
        1,
        u64::MAX,
        Some(third.pubkey()),
        set_referrer,
        Some(fixture.now() + 600),
    );
    let kyc_signer = fixture.kyc_signer.insecure_clone();
    let attestation = ed25519_instruction(
        &kyc_signer,
        &kyc_message(&missing_referrer_accounts.pubkey(), fixture.now() + 600),
    );
    assert_error(
        fixture.send(&[attestation, skip_l2], &[&missing_referrer_accounts]),
        "InvalidReferrerAccounts",
    );
}

#[test]
fn escrow_is_released_on_approval_and_refunded_on_rejection() {
    let mut fixture = Fixture::new();
    let approved_buyer = fixture.new_buyer(1_000 * USDT);
    let rejected_buyer = fixture.new_buyer(1_000 * USDT);
    let self_refund_buyer = fixture.new_buyer(1_000 * USDT);
    let vault = fixture.vault();
    let treasury = fixture.usdt_account(&fixture.treasury);

    let approved_id = fixture.next_membership_id();
    let purchase = fixture.purchase_ix(&approved_buyer.pubkey(), 1, u64::MAX);
    fixture.send(&[purchase], &[&approved_buyer]).unwrap();
    assert_eq!(fixture.balance(&vault), 205 * USDT);
    let membership: Membership = fixture.read(&membership_pda(approved_id));
    assert_eq!(membership.status, MembershipStatus::Pending);
    assert_eq!(membership.escrowed_amount, 205 * USDT);

    let approve = fixture.approve_and_mint_ix(approved_id);
    fixture.send_owner(approve);
    assert_eq!(fixture.balance(&vault), 0);
    assert_eq!(fixture.balance(&treasury), 200 * USDT);
    let membership: Membership = fixture.read(&membership_pda(approved_id));
    assert_eq!(membership.status, MembershipStatus::Minted);
    assert_eq!(membership.escrowed_amount, 0);
    let mint = certificate_mint_pda(approved_id);
    assert_eq!(
        fixture.balance(&ata(&approved_buyer.pubkey(), &mint, &TOKEN_2022_PROGRAM)),
        1
    );

    let rejected_id = fixture.next_membership_id();
    let purchase = fixture.purchase_ix(&rejected_buyer.pubkey(), 2, u64::MAX);
    fixture.send(&[purchase], &[&rejected_buyer]).unwrap();
    assert_eq!(fixture.balance(&vault), 505 * USDT);
    let reject = fixture.review_ix(ix_data::RejectKyc {}, rejected_id);
    fixture.send_owner(reject);
    let early_self_refund =
        fixture.refund_ix(ix_data::SelfRefund {}, &rejected_buyer.pubkey(), rejected_id);
    assert_error(
        fixture.send(&[early_self_refund], &[&rejected_buyer]),
        "InsufficientRejections",
    );
    let refund = fixture.refund_ix(ix_data::Refund {}, &fixture.owner.pubkey(), rejected_id);
    fixture.send_owner(refund);
    assert_eq!(fixture.balance(&vault), 0);
    assert_eq!(
        fixture.balance(&fixture.usdt_account(&rejected_buyer.pubkey())),
        1_000 * USDT
    );
    let membership: Membership = fixture.read(&membership_pda(rejected_id));
    assert_eq!(membership.status, MembershipStatus::Refunded);
    let member: Member = fixture.read(&member_pda(&rejected_buyer.pubkey()));
    assert_eq!(member.active_membership, 0);

    let self_refund_id = fixture.next_membership_id();
    let purchase = fixture.purchase_ix(&self_refund_buyer.pubkey(), 1, u64::MAX);
    fixture.send(&[purchase], &[&self_refund_buyer]).unwrap();
    for _ in 0..2 {
        let increment = fixture.increment_rejection_ix(&self_refund_buyer.pubkey());
        fixture.send_owner(increment);
    }
    let membership: Membership = fixture.read(&membership_pda(self_refund_id));
    assert_eq!(membership.status, MembershipStatus::Rejected);
    let self_refund = fixture.refund_ix(
        ix_data::SelfRefund {},
        &self_refund_buyer.pubkey(),
        self_refund_id,
    );
    fixture.send(&[self_refund], &[&self_refund_buyer]).unwrap();
    assert_eq!(
        fixture.balance(&fixture.usdt_account(&self_refund_buyer.pubkey())),
        1_000 * USDT
    );
    assert_eq!(fixture.balance(&vault), 0);
}

#[test]
fn purchase_rejects_paused_over_limit_and_duplicate() {
    let mut fixture = Fixture::new();
    let buyer = fixture.new_buyer(1_000 * USDT);

    let pause = fixture.owner_config_ix(ix_data::Pause {});
    fixture.send_owner(pause);
    let purchase = fixture.purchase_ix(&buyer.pubkey(), 1, u64::MAX);
    assert_error(fixture.send(&[purchase], &[&buyer]), "Paused");
    let unpause = fixture.owner_config_ix(ix_data::Unpause {});
    fixture.send_owner(unpause);

    let over_limit = fixture.purchase_ix(&buyer.pubkey(), 1, 205 * USDT - 1);
    assert_error(fixture.send(&[over_limit], &[&buyer]), "PaymentExceedsMax");

    let invalid_tier = fixture.purchase_ix(&buyer.pubkey(), 4, u64::MAX);
    assert_error(fixture.send(&[invalid_tier], &[&buyer]), "InvalidTier");

    let exact = fixture.purchase_ix(&buyer.pubkey(), 1, 205 * USDT);
    fixture.send(&[exact], &[&buyer]).unwrap();
    let duplicate = fixture.purchase_ix(&buyer.pubkey(), 1, u64::MAX);
    assert_error(fixture.send(&[duplicate], &[&buyer]), "AlreadyHasMembership");

    let stranger = Keypair::new();
    fixture.svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
    let hijack = Instruction::new_with_bytes(
        phl_membership::id(),
        &ix_data::Pause {}.data(),
        ix_accounts::OwnerConfig {
            owner: stranger.pubkey(),
            config: config_pda(),
        }
        .to_account_metas(None),
    );
    assert_error(fixture.send(&[hijack], &[&stranger]), "Unauthorized");
}

#[test]
fn upgrade_burns_old_certificate_and_charges_difference() {
    let mut fixture = Fixture::new();
    let buyer = fixture.new_buyer(2_000 * USDT);
    let old_id = fixture
        .attested_purchase(&buyer, 1, None, ReferralChain::default())
        .unwrap();
    let new_id = fixture.next_membership_id();
    let old_mint = certificate_mint_pda(old_id);
    let new_mint = certificate_mint_pda(new_id);
    let treasury = fixture.usdt_account(&fixture.treasury);
    let treasury_before = fixture.balance(&treasury);

    let upgrade = Instruction::new_with_bytes(
        phl_membership::id(),
        &ix_data::UpgradeMembership {
            new_tier: 3,
            max_payment: u64::MAX,
        }
        .data(),
        ix_accounts::UpgradeMembership {
            buyer: buyer.pubkey(),
            config: config_pda(),
            member: member_pda(&buyer.pubkey()),
            current_membership: membership_pda(old_id),
            current_certificate: certificate_pda(old_id),
            current_certificate_mint: old_mint,
            current_holder_token: ata(&buyer.pubkey(), &old_mint, &TOKEN_2022_PROGRAM),
            membership: membership_pda(new_id),
            payment_token: pda(&[PAYMENT_TOKEN_SEED, fixture.usdt.as_ref()]),
            payment_mint: fixture.usdt,
            buyer_payment_token: fixture.usdt_account(&buyer.pubkey()),
            payouts: fixture.payout_accounts(ReferralChain::default()),
            certificate_mint: new_mint,
            certificate: certificate_pda(new_id),
            buyer_certificate_token: ata(&buyer.pubkey(), &new_mint, &TOKEN_2022_PROGRAM),
            payment_token_program: TOKEN_PROGRAM,
            certificate_token_program: TOKEN_2022_PROGRAM,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    fixture.send(&[upgrade], &[&buyer]).unwrap();

    assert_eq!(fixture.balance(&treasury) - treasury_before, 800 * USDT);
    assert_eq!(fixture.mint_supply(&old_mint), 0);
    assert!(fixture
        .svm
        .get_account(&certificate_pda(old_id))
        .map_or(true, |account| account.data.is_empty()));
    let old: Membership = fixture.read(&membership_pda(old_id));
    assert_eq!(old.status, MembershipStatus::Upgraded);
    let new: Membership = fixture.read(&membership_pda(new_id));
    assert_eq!(new.status, MembershipStatus::Minted);
    assert_eq!(new.tier, 3);
    assert_eq!(new.usd_value, 800 * USDT);
    assert_eq!(
        fixture.balance(&ata(&buyer.pubkey(), &new_mint, &TOKEN_2022_PROGRAM)),
        1
    );
    let member: Member = fixture.read(&member_pda(&buyer.pubkey()));
    assert_eq!(member.active_membership, new_id);
}
