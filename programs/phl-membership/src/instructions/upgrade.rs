use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_2022::{self, Burn, Token2022},
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{
    certificate::{issue_certificate, CertificateIssue},
    constants::*,
    error::MembershipError,
    payments::*,
    state::*,
};

#[derive(Accounts)]
pub struct UpgradeMembership<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MEMBER_SEED, buyer.key().as_ref()], bump = member.bump)]
    pub member: Box<Account<'info, Member>>,
    #[account(
        mut,
        seeds = [MEMBERSHIP_SEED, &member.active_membership.to_le_bytes()],
        bump = current_membership.bump
    )]
    pub current_membership: Box<Account<'info, Membership>>,
    #[account(
        mut,
        close = buyer,
        seeds = [CERTIFICATE_SEED, &current_membership.id.to_le_bytes()],
        bump = current_certificate.bump
    )]
    pub current_certificate: Box<Account<'info, Certificate>>,
    #[account(mut, address = current_certificate.mint @ MembershipError::AccountMismatch)]
    pub current_certificate_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        token::mint = current_certificate_mint,
        token::authority = current_certificate.holder,
        token::token_program = certificate_token_program
    )]
    pub current_holder_token: Box<InterfaceAccount<'info, TokenAccount>>,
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
    pub payment_token_program: Interface<'info, TokenInterface>,
    pub certificate_token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_upgrade_membership(
    ctx: Context<UpgradeMembership>,
    new_tier: u8,
    max_payment: u64,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let accounts = ctx.accounts;
    let buyer = accounts.buyer.key();
    require!(!accounts.config.paused, MembershipError::Paused);
    let new_price = accounts.config.active_tier(new_tier)?.price_usd;
    require!(accounts.member.kyc_approved, MembershipError::KycNotApproved);
    require!(
        accounts.member.active_membership != 0,
        MembershipError::NoMembership
    );

    let current = &accounts.current_membership;
    require!(
        current.status == MembershipStatus::Minted,
        MembershipError::MembershipNotMinted
    );
    require!(
        !accounts.config.is_expired(current, now)?,
        MembershipError::MembershipExpired
    );
    require!(new_tier > current.tier, MembershipError::CannotDowngrade);
    let price_difference = new_price
        .checked_sub(accounts.config.tier(current.tier)?.price_usd)
        .ok_or(MembershipError::MathOverflow)?;

    let quote = quote(
        &accounts.config,
        &accounts.payment_token,
        price_difference,
        max_payment,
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
        &Referral::default(),
        quote.payment_amount,
        quote.fee_amount,
    )?;

    let config_bump = [accounts.config.bump];
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &config_bump];
    token_2022::burn(
        CpiContext::new_with_signer(
            token_2022::ID,
            Burn {
                mint: accounts.current_certificate_mint.to_account_info(),
                from: accounts.current_holder_token.to_account_info(),
                authority: accounts.config.to_account_info(),
            },
            &[config_seeds],
        ),
        1,
    )?;
    accounts.current_membership.status = MembershipStatus::Upgraded;

    let inherited = Referral {
        referrer_l1: accounts.current_membership.referrer_l1,
        referrer_l2: accounts.current_membership.referrer_l2,
        ..Referral::default()
    };
    accounts.member.active_membership = open_membership(
        &mut accounts.config,
        &mut accounts.membership,
        ctx.bumps.membership,
        buyer,
        accounts.payment_mint.key(),
        new_tier,
        price_difference,
        &quote,
        &inherited,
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
