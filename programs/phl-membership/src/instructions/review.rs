use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_2022::Token2022,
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
pub struct ReviewMembership<'info> {
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ MembershipError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MEMBERSHIP_SEED, &membership.id.to_le_bytes()], bump = membership.bump)]
    pub membership: Box<Account<'info, Membership>>,
}

pub fn handle_reject_kyc(ctx: Context<ReviewMembership>) -> Result<()> {
    let membership = &mut ctx.accounts.membership;
    require!(
        membership.status == MembershipStatus::Pending,
        MembershipError::InvalidStatus
    );
    membership.status = MembershipStatus::Rejected;
    Ok(())
}

#[derive(Accounts)]
pub struct ApproveKyc<'info> {
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ MembershipError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MEMBERSHIP_SEED, &membership.id.to_le_bytes()], bump = membership.bump)]
    pub membership: Box<Account<'info, Membership>>,
    #[account(mut, seeds = [PAYMENT_TOKEN_SEED, membership.payment_mint.as_ref()], bump = payment_token.bump)]
    pub payment_token: Box<Account<'info, PaymentToken>>,
    #[account(address = membership.payment_mint @ MembershipError::AccountMismatch, mint::token_program = payment_token_program)]
    pub payment_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        associated_token::mint = payment_mint,
        associated_token::authority = config,
        associated_token::token_program = payment_token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub payouts: PayoutAccounts<'info>,
    pub payment_token_program: Interface<'info, TokenInterface>,
}

fn approve_membership<'info>(
    payment_token_program: &Interface<'info, TokenInterface>,
    payment_mint: &InterfaceAccount<'info, Mint>,
    vault: &InterfaceAccount<'info, TokenAccount>,
    config: &Account<'info, Config>,
    payouts: &PayoutAccounts<'info>,
    membership: &mut Membership,
    payment_token: &mut PaymentToken,
) -> Result<()> {
    require!(
        membership.status == MembershipStatus::Pending,
        MembershipError::InvalidStatus
    );
    membership.status = MembershipStatus::Approved;
    let config_bump = [config.bump];
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &config_bump];
    release_escrow(
        &PaymentSource {
            token_program: payment_token_program,
            mint: payment_mint,
            from: vault.to_account_info(),
            authority: config.to_account_info(),
            signer_seeds: &[config_seeds],
        },
        config,
        payouts,
        membership,
        payment_token,
    )
}

pub fn handle_approve_kyc(ctx: Context<ApproveKyc>) -> Result<()> {
    let accounts = ctx.accounts;
    approve_membership(
        &accounts.payment_token_program,
        &accounts.payment_mint,
        &accounts.vault,
        &accounts.config,
        &accounts.payouts,
        &mut accounts.membership,
        &mut accounts.payment_token,
    )
}

#[derive(Accounts)]
pub struct IssueCertificate<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ MembershipError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MEMBERSHIP_SEED, &membership.id.to_le_bytes()], bump = membership.bump)]
    pub membership: Box<Account<'info, Membership>>,
    #[account(address = membership.buyer @ MembershipError::AccountMismatch)]
    pub buyer: SystemAccount<'info>,
    #[account(mut, seeds = [CERTIFICATE_MINT_SEED, &membership.id.to_le_bytes()], bump)]
    pub certificate_mint: SystemAccount<'info>,
    #[account(
        init,
        payer = owner,
        space = 8 + Certificate::INIT_SPACE,
        seeds = [CERTIFICATE_SEED, &membership.id.to_le_bytes()],
        bump
    )]
    pub certificate: Box<Account<'info, Certificate>>,
    #[account(mut)]
    pub buyer_certificate_token: SystemAccount<'info>,
    pub certificate_token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

impl<'info> IssueCertificate<'info> {
    fn issue(&mut self, bumps: &IssueCertificateBumps) -> Result<()> {
        issue_certificate(
            CertificateIssue {
                payer: self.owner.to_account_info(),
                config: &self.config,
                mint: self.certificate_mint.to_account_info(),
                mint_bump: bumps.certificate_mint,
                recipient: self.buyer.to_account_info(),
                recipient_token: self.buyer_certificate_token.to_account_info(),
                token_program: &self.certificate_token_program,
                associated_token_program: &self.associated_token_program,
                system_program: &self.system_program,
            },
            &mut self.membership,
            &mut self.certificate,
            bumps.certificate,
        )
    }
}

pub fn handle_mint_certificate(ctx: Context<IssueCertificate>) -> Result<()> {
    require!(
        ctx.accounts.membership.status == MembershipStatus::Approved,
        MembershipError::InvalidStatus
    );
    ctx.accounts.issue(&ctx.bumps)
}

#[derive(Accounts)]
pub struct ApproveAndMint<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ MembershipError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MEMBERSHIP_SEED, &membership.id.to_le_bytes()], bump = membership.bump)]
    pub membership: Box<Account<'info, Membership>>,
    #[account(mut, seeds = [PAYMENT_TOKEN_SEED, membership.payment_mint.as_ref()], bump = payment_token.bump)]
    pub payment_token: Box<Account<'info, PaymentToken>>,
    #[account(address = membership.payment_mint @ MembershipError::AccountMismatch, mint::token_program = payment_token_program)]
    pub payment_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        associated_token::mint = payment_mint,
        associated_token::authority = config,
        associated_token::token_program = payment_token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub payouts: PayoutAccounts<'info>,
    #[account(address = membership.buyer @ MembershipError::AccountMismatch)]
    pub buyer: SystemAccount<'info>,
    #[account(mut, seeds = [CERTIFICATE_MINT_SEED, &membership.id.to_le_bytes()], bump)]
    pub certificate_mint: SystemAccount<'info>,
    #[account(
        init,
        payer = owner,
        space = 8 + Certificate::INIT_SPACE,
        seeds = [CERTIFICATE_SEED, &membership.id.to_le_bytes()],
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

pub fn handle_approve_and_mint(ctx: Context<ApproveAndMint>) -> Result<()> {
    let accounts = ctx.accounts;
    approve_membership(
        &accounts.payment_token_program,
        &accounts.payment_mint,
        &accounts.vault,
        &accounts.config,
        &accounts.payouts,
        &mut accounts.membership,
        &mut accounts.payment_token,
    )?;
    issue_certificate(
        CertificateIssue {
            payer: accounts.owner.to_account_info(),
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

#[derive(Accounts)]
pub struct RefundMembership<'info> {
    pub authority: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MEMBERSHIP_SEED, &membership.id.to_le_bytes()], bump = membership.bump)]
    pub membership: Box<Account<'info, Membership>>,
    #[account(mut, seeds = [MEMBER_SEED, membership.buyer.as_ref()], bump = member.bump)]
    pub member: Box<Account<'info, Member>>,
    #[account(mut, seeds = [PAYMENT_TOKEN_SEED, membership.payment_mint.as_ref()], bump = payment_token.bump)]
    pub payment_token: Box<Account<'info, PaymentToken>>,
    #[account(address = membership.payment_mint @ MembershipError::AccountMismatch, mint::token_program = payment_token_program)]
    pub payment_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        associated_token::mint = payment_mint,
        associated_token::authority = config,
        associated_token::token_program = payment_token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = payment_mint,
        token::authority = membership.buyer,
        token::token_program = payment_token_program
    )]
    pub buyer_payment_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub payment_token_program: Interface<'info, TokenInterface>,
}

impl<'info> RefundMembership<'info> {
    fn refund(&mut self) -> Result<()> {
        require!(
            self.membership.status == MembershipStatus::Rejected,
            MembershipError::InvalidStatus
        );
        let amount = self.membership.escrowed_amount;
        require!(amount > 0, MembershipError::NoEscrowToRelease);
        self.membership.status = MembershipStatus::Refunded;
        self.membership.escrowed_amount = 0;
        self.payment_token.total_escrowed = self
            .payment_token
            .total_escrowed
            .checked_sub(amount)
            .ok_or(MembershipError::MathOverflow)?;
        if self.member.active_membership == self.membership.id {
            self.member.active_membership = 0;
        }
        let config_bump = [self.config.bump];
        let config_seeds: &[&[u8]] = &[CONFIG_SEED, &config_bump];
        PaymentSource {
            token_program: &self.payment_token_program,
            mint: &self.payment_mint,
            from: self.vault.to_account_info(),
            authority: self.config.to_account_info(),
            signer_seeds: &[config_seeds],
        }
        .send(&self.buyer_payment_token, amount)
    }
}

pub fn handle_refund(ctx: Context<RefundMembership>) -> Result<()> {
    require_keys_eq!(
        ctx.accounts.authority.key(),
        ctx.accounts.config.owner,
        MembershipError::Unauthorized
    );
    ctx.accounts.refund()
}

pub fn handle_self_refund(ctx: Context<RefundMembership>) -> Result<()> {
    require_keys_eq!(
        ctx.accounts.authority.key(),
        ctx.accounts.membership.buyer,
        MembershipError::NotPurchaseBuyer
    );
    require!(
        ctx.accounts.member.kyc_rejection_count >= MIN_REJECTIONS_FOR_SELF_REFUND,
        MembershipError::InsufficientRejections
    );
    ctx.accounts.refund()
}
