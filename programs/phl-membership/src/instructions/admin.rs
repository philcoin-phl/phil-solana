use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{
    constants::*,
    error::MembershipError,
    payments::PaymentSource,
    state::*,
};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        init,
        payer = owner,
        space = 8 + Config::INIT_SPACE,
        seeds = [CONFIG_SEED],
        bump
    )]
    pub config: Account<'info, Config>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize(
    ctx: Context<Initialize>,
    treasury: Pubkey,
    kyc_signer: Pubkey,
    transfer_lock_duration: i64,
) -> Result<()> {
    require_keys_neq!(treasury, Pubkey::default(), MembershipError::InvalidTreasury);
    let tiers = DEFAULT_TIER_PRICES_USD.map(|price_usd| Tier {
        price_usd,
        active: true,
        duration_seconds: 0,
    });
    ctx.accounts.config.set_inner(Config {
        owner: ctx.accounts.owner.key(),
        kyc_signer,
        treasury,
        fee_recipient: Pubkey::default(),
        process_fee_usd: 0,
        next_membership_id: 1,
        transfer_lock_duration,
        tiers,
        paused: false,
        bump: ctx.bumps.config,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct OwnerConfig<'info> {
    pub owner: Signer<'info>,
    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = owner @ MembershipError::Unauthorized
    )]
    pub config: Account<'info, Config>,
}

pub fn handle_transfer_ownership(ctx: Context<OwnerConfig>, new_owner: Pubkey) -> Result<()> {
    require_keys_neq!(new_owner, Pubkey::default(), MembershipError::Unauthorized);
    ctx.accounts.config.owner = new_owner;
    Ok(())
}

pub fn handle_set_kyc_signer(ctx: Context<OwnerConfig>, kyc_signer: Pubkey) -> Result<()> {
    ctx.accounts.config.kyc_signer = kyc_signer;
    Ok(())
}

pub fn handle_set_treasury(ctx: Context<OwnerConfig>, treasury: Pubkey) -> Result<()> {
    require_keys_neq!(treasury, Pubkey::default(), MembershipError::InvalidTreasury);
    ctx.accounts.config.treasury = treasury;
    Ok(())
}

pub fn handle_set_fee_recipient(ctx: Context<OwnerConfig>, fee_recipient: Pubkey) -> Result<()> {
    require_keys_neq!(
        fee_recipient,
        Pubkey::default(),
        MembershipError::InvalidFeeRecipient
    );
    ctx.accounts.config.fee_recipient = fee_recipient;
    Ok(())
}

pub fn handle_set_process_fee_usd(ctx: Context<OwnerConfig>, process_fee_usd: u64) -> Result<()> {
    ctx.accounts.config.process_fee_usd = process_fee_usd;
    Ok(())
}

pub fn handle_set_tier_duration(
    ctx: Context<OwnerConfig>,
    tier: u8,
    duration_seconds: i64,
) -> Result<()> {
    ctx.accounts.config.tier(tier)?;
    ctx.accounts.config.tiers[usize::from(tier - 1)].duration_seconds = duration_seconds;
    Ok(())
}

pub fn handle_set_transfer_lock_duration(ctx: Context<OwnerConfig>, duration: i64) -> Result<()> {
    ctx.accounts.config.transfer_lock_duration = duration;
    Ok(())
}

pub fn handle_set_paused(ctx: Context<OwnerConfig>, paused: bool) -> Result<()> {
    ctx.accounts.config.paused = paused;
    Ok(())
}

#[derive(Accounts)]
pub struct AddPaymentToken<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = owner @ MembershipError::Unauthorized
    )]
    pub config: Account<'info, Config>,
    #[account(mint::token_program = payment_token_program)]
    pub payment_mint: InterfaceAccount<'info, Mint>,
    #[account(
        init_if_needed,
        payer = owner,
        space = 8 + PaymentToken::INIT_SPACE,
        seeds = [PAYMENT_TOKEN_SEED, payment_mint.key().as_ref()],
        bump
    )]
    pub payment_token: Account<'info, PaymentToken>,
    #[account(
        init_if_needed,
        payer = owner,
        associated_token::mint = payment_mint,
        associated_token::authority = config,
        associated_token::token_program = payment_token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,
    pub payment_token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_add_payment_token(ctx: Context<AddPaymentToken>, price_usd_e8: u64) -> Result<()> {
    let payment_token = &mut ctx.accounts.payment_token;
    payment_token.mint = ctx.accounts.payment_mint.key();
    payment_token.decimals = ctx.accounts.payment_mint.decimals;
    payment_token.price_usd_e8 = price_usd_e8;
    payment_token.price_updated_at = Clock::get()?.unix_timestamp;
    payment_token.is_active = true;
    payment_token.bump = ctx.bumps.payment_token;
    Ok(())
}

#[derive(Accounts)]
pub struct UpdatePaymentToken<'info> {
    pub owner: Signer<'info>,
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = owner @ MembershipError::Unauthorized
    )]
    pub config: Account<'info, Config>,
    #[account(mut, seeds = [PAYMENT_TOKEN_SEED, payment_token.mint.as_ref()], bump = payment_token.bump)]
    pub payment_token: Account<'info, PaymentToken>,
}

pub fn handle_set_payment_token_price(
    ctx: Context<UpdatePaymentToken>,
    price_usd_e8: u64,
) -> Result<()> {
    ctx.accounts.payment_token.price_usd_e8 = price_usd_e8;
    ctx.accounts.payment_token.price_updated_at = Clock::get()?.unix_timestamp;
    Ok(())
}

pub fn handle_remove_payment_token(ctx: Context<UpdatePaymentToken>) -> Result<()> {
    ctx.accounts.payment_token.is_active = false;
    Ok(())
}

#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct SetKycApproved<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = owner @ MembershipError::Unauthorized
    )]
    pub config: Account<'info, Config>,
    #[account(
        init_if_needed,
        payer = owner,
        space = 8 + Member::INIT_SPACE,
        seeds = [MEMBER_SEED, wallet.as_ref()],
        bump
    )]
    pub member: Account<'info, Member>,
    pub system_program: Program<'info, System>,
}

pub fn handle_set_kyc_approved(
    ctx: Context<SetKycApproved>,
    wallet: Pubkey,
    approved: bool,
) -> Result<()> {
    let member = &mut ctx.accounts.member;
    member.register(wallet, ctx.bumps.member);
    member.kyc_approved = approved;
    if approved {
        member.kyc_approved_at = Clock::get()?.unix_timestamp;
    }
    Ok(())
}

#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct IncrementKycRejection<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = owner @ MembershipError::Unauthorized
    )]
    pub config: Account<'info, Config>,
    #[account(
        init_if_needed,
        payer = owner,
        space = 8 + Member::INIT_SPACE,
        seeds = [MEMBER_SEED, wallet.as_ref()],
        bump
    )]
    pub member: Account<'info, Member>,
    #[account(mut)]
    pub active_membership: Option<Account<'info, Membership>>,
    pub system_program: Program<'info, System>,
}

pub fn handle_increment_kyc_rejection(
    ctx: Context<IncrementKycRejection>,
    wallet: Pubkey,
) -> Result<()> {
    let member = &mut ctx.accounts.member;
    member.register(wallet, ctx.bumps.member);
    if member.kyc_rejection_count == u8::MAX {
        return Ok(());
    }
    member.kyc_rejection_count += 1;
    if member.kyc_rejection_count < MIN_REJECTIONS_FOR_SELF_REFUND || member.active_membership == 0 {
        return Ok(());
    }
    let membership = ctx
        .accounts
        .active_membership
        .as_mut()
        .ok_or(MembershipError::AccountMismatch)?;
    require!(
        membership.id == member.active_membership,
        MembershipError::AccountMismatch
    );
    if membership.status == MembershipStatus::Pending {
        membership.status = MembershipStatus::Rejected;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct EmergencyWithdrawToken<'info> {
    pub owner: Signer<'info>,
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = owner @ MembershipError::Unauthorized
    )]
    pub config: Account<'info, Config>,
    #[account(seeds = [PAYMENT_TOKEN_SEED, payment_mint.key().as_ref()], bump = payment_token.bump)]
    pub payment_token: Account<'info, PaymentToken>,
    #[account(mint::token_program = payment_token_program)]
    pub payment_mint: InterfaceAccount<'info, Mint>,
    #[account(
        mut,
        associated_token::mint = payment_mint,
        associated_token::authority = config,
        associated_token::token_program = payment_token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,
    #[account(mut, token::mint = payment_mint, token::token_program = payment_token_program)]
    pub destination: InterfaceAccount<'info, TokenAccount>,
    pub payment_token_program: Interface<'info, TokenInterface>,
}

pub fn handle_emergency_withdraw_token(
    ctx: Context<EmergencyWithdrawToken>,
    amount: u64,
) -> Result<()> {
    let accounts = &ctx.accounts;
    let free = accounts
        .vault
        .amount
        .checked_sub(accounts.payment_token.total_escrowed)
        .ok_or(MembershipError::MathOverflow)?;
    require!(amount <= free, MembershipError::InsufficientFreeBalance);
    let config_bump = [accounts.config.bump];
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &config_bump];
    PaymentSource {
        token_program: &accounts.payment_token_program,
        mint: &accounts.payment_mint,
        from: accounts.vault.to_account_info(),
        authority: accounts.config.to_account_info(),
        signer_seeds: &[config_seeds],
    }
    .send(&accounts.destination, amount)
}
