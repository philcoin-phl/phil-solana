use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_2022::Token2022,
    token_interface::{Mint, TokenAccount, TokenInterface},
};
use solana_sdk_ids::sysvar::instructions::ID as INSTRUCTIONS_SYSVAR_ID;

use crate::{
    certificate::{issue_certificate, CertificateIssue},
    constants::*,
    error::MembershipError,
    kyc::verify_kyc_attestation,
    payments::*,
    state::*,
};

#[derive(Accounts)]
pub struct PurchaseMembership<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init_if_needed,
        payer = buyer,
        space = 8 + Member::INIT_SPACE,
        seeds = [MEMBER_SEED, buyer.key().as_ref()],
        bump
    )]
    pub member: Box<Account<'info, Member>>,
    #[account(
        init,
        payer = buyer,
        space = 8 + Membership::INIT_SPACE,
        seeds = [MEMBERSHIP_SEED, &config.next_membership_id.to_le_bytes()],
        bump
    )]
    pub membership: Box<Account<'info, Membership>>,
    #[account(mut, seeds = [PAYMENT_TOKEN_SEED, payment_mint.key().as_ref()], bump = payment_token.bump)]
    pub payment_token: Box<Account<'info, PaymentToken>>,
    #[account(mint::token_program = payment_token_program)]
    pub payment_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        token::mint = payment_mint,
        token::authority = buyer,
        token::token_program = payment_token_program
    )]
    pub buyer_payment_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        associated_token::mint = payment_mint,
        associated_token::authority = config,
        associated_token::token_program = payment_token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub referral: ReferralAccounts<'info>,
    pub payment_token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_purchase_membership(
    ctx: Context<PurchaseMembership>,
    tier: u8,
    max_payment: u64,
    referrer: Option<Pubkey>,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let accounts = ctx.accounts;
    let buyer = accounts.buyer.key();
    require!(!accounts.config.paused, MembershipError::Paused);
    let usd_value = accounts.config.active_tier(tier)?.price_usd;
    accounts.member.register(buyer, ctx.bumps.member);
    require!(
        accounts.member.active_membership == 0,
        MembershipError::AlreadyHasMembership
    );

    let quote = quote(&accounts.config, &accounts.payment_token, usd_value, max_payment, now)?;
    let referral = resolve_referral(
        &accounts.config,
        &buyer,
        &mut accounts.member,
        referrer,
        &accounts.referral,
        quote.payment_amount,
        now,
    )?;

    PaymentSource {
        token_program: &accounts.payment_token_program,
        mint: &accounts.payment_mint,
        from: accounts.buyer_payment_token.to_account_info(),
        authority: accounts.buyer.to_account_info(),
        signer_seeds: &[],
    }
    .send(&accounts.vault, quote.total)?;
    accounts.payment_token.total_escrowed = accounts
        .payment_token
        .total_escrowed
        .checked_add(quote.total)
        .ok_or(MembershipError::MathOverflow)?;

    accounts.member.active_membership = open_membership(
        &mut accounts.config,
        &mut accounts.membership,
        ctx.bumps.membership,
        buyer,
        accounts.payment_mint.key(),
        tier,
        usd_value,
        &quote,
        &referral,
        true,
        now,
    )?;
    Ok(())
}

#[derive(Accounts)]
pub struct PurchaseMembershipWithKyc<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init_if_needed,
        payer = buyer,
        space = 8 + Member::INIT_SPACE,
        seeds = [MEMBER_SEED, buyer.key().as_ref()],
        bump
    )]
    pub member: Box<Account<'info, Member>>,
    #[account(
        init,
        payer = buyer,
        space = 8 + Membership::INIT_SPACE,
        seeds = [MEMBERSHIP_SEED, &config.next_membership_id.to_le_bytes()],
        bump
    )]
    pub membership: Box<Account<'info, Membership>>,
    #[account(seeds = [PAYMENT_TOKEN_SEED, payment_mint.key().as_ref()], bump = payment_token.bump)]
    pub payment_token: Box<Account<'info, PaymentToken>>,
    #[account(mint::token_program = payment_token_program)]
    pub payment_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        token::mint = payment_mint,
        token::authority = buyer,
        token::token_program = payment_token_program
    )]
    pub buyer_payment_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub payouts: PayoutAccounts<'info>,
    pub referral: ReferralAccounts<'info>,
    #[account(
        mut,
        seeds = [CERTIFICATE_MINT_SEED, &config.next_membership_id.to_le_bytes()],
        bump
    )]
    pub certificate_mint: SystemAccount<'info>,
    #[account(
        init,
        payer = buyer,
        space = 8 + Certificate::INIT_SPACE,
        seeds = [CERTIFICATE_SEED, &config.next_membership_id.to_le_bytes()],
        bump
    )]
    pub certificate: Box<Account<'info, Certificate>>,
    #[account(mut)]
    pub buyer_certificate_token: SystemAccount<'info>,
    #[account(address = INSTRUCTIONS_SYSVAR_ID)]
    pub instructions_sysvar: UncheckedAccount<'info>,
    pub payment_token_program: Interface<'info, TokenInterface>,
    pub certificate_token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_purchase_membership_with_kyc(
    ctx: Context<PurchaseMembershipWithKyc>,
    tier: u8,
    max_payment: u64,
    referrer: Option<Pubkey>,
    kyc_expires_at: Option<i64>,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let accounts = ctx.accounts;
    let buyer = accounts.buyer.key();
    require!(!accounts.config.paused, MembershipError::Paused);
    let usd_value = accounts.config.active_tier(tier)?.price_usd;
    accounts.member.register(buyer, ctx.bumps.member);

    if !accounts.member.kyc_approved {
        let expires_at = kyc_expires_at.ok_or(MembershipError::KycNotApproved)?;
        verify_kyc_attestation(
            &accounts.instructions_sysvar,
            &accounts.config.kyc_signer,
            &buyer,
            expires_at,
            now,
        )?;
        accounts.member.kyc_approved = true;
        accounts.member.kyc_approved_at = now;
    }
    require!(
        accounts.member.active_membership == 0,
        MembershipError::AlreadyHasMembership
    );

    let quote = quote(&accounts.config, &accounts.payment_token, usd_value, max_payment, now)?;
    let referral = resolve_referral(
        &accounts.config,
        &buyer,
        &mut accounts.member,
        referrer,
        &accounts.referral,
        quote.payment_amount,
        now,
    )?;

    distribute(
        &PaymentSource {
            token_program: &accounts.payment_token_program,
            mint: &accounts.payment_mint,
            from: accounts.buyer_payment_token.to_account_info(),
            authority: accounts.buyer.to_account_info(),
            signer_seeds: &[],
        },
        &accounts.config,
        &accounts.payouts,
        &referral,
        quote.payment_amount,
        quote.fee_amount,
    )?;

    accounts.member.active_membership = open_membership(
        &mut accounts.config,
        &mut accounts.membership,
        ctx.bumps.membership,
        buyer,
        accounts.payment_mint.key(),
        tier,
        usd_value,
        &quote,
        &referral,
        false,
        now,
    )?;

    issue_certificate(
        CertificateIssue {
            payer: accounts.buyer.to_account_info(),
            config: &accounts.config,
            mint: accounts.certificate_mint.to_account_info(),
            mint_bump: ctx.bumps.certificate_mint,
            recipient: accounts.buyer.to_account_info(),
            recipient_token: accounts.buyer_certificate_token.to_account_info(),
            token_program: &accounts.certificate_token_program,
            associated_token_program: &accounts.associated_token_program,
            system_program: &accounts.system_program,
        },
        &mut accounts.membership,
        &mut accounts.certificate,
        ctx.bumps.certificate,
    )
}
