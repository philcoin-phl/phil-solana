use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    constants::{CAMPAIGN_SEED, CONFIG_SEED, VAULT_SEED, WHITELIST_SEED},
    error::AirdropError,
    instructions::transfer_from_vault,
    state::{Campaign, Config, WhitelistEntry},
};

#[derive(Accounts)]
pub struct Claim<'info> {
    pub claimant: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(mut, seeds = [CAMPAIGN_SEED, &campaign.id.to_le_bytes()], bump = campaign.bump)]
    pub campaign: Account<'info, Campaign>,
    #[account(
        mut,
        seeds = [WHITELIST_SEED, campaign.key().as_ref(), claimant.key().as_ref()],
        bump = whitelist_entry.bump
    )]
    pub whitelist_entry: Account<'info, WhitelistEntry>,
    #[account(address = config.mint)]
    pub mint: InterfaceAccount<'info, Mint>,
    #[account(
        mut,
        seeds = [VAULT_SEED, campaign.key().as_ref()],
        bump = campaign.vault_bump,
        token::mint = mint,
        token::authority = campaign,
        token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = claimant,
        token::token_program = token_program
    )]
    pub claimant_token_account: InterfaceAccount<'info, TokenAccount>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_claim(ctx: Context<Claim>) -> Result<()> {
    let campaign = &mut ctx.accounts.campaign;
    require!(campaign.approved, AirdropError::NotApproved);
    require!(!ctx.accounts.whitelist_entry.claimed, AirdropError::AlreadyClaimed);

    let claimed_after = campaign
        .claimed_amount
        .checked_add(campaign.per_wallet_amount)
        .ok_or(AirdropError::MathOverflow)?;
    require!(claimed_after <= campaign.total_allocation, AirdropError::ExceedsAllocation);

    if !campaign.deleted && !campaign.paused {
        require!(campaign.is_live_at(Clock::get()?.unix_timestamp), AirdropError::InvalidTime);
    }

    ctx.accounts.whitelist_entry.claimed = true;
    campaign.claimed_amount = claimed_after;
    campaign.unclaimed_whitelisted = campaign
        .unclaimed_whitelisted
        .checked_sub(1)
        .ok_or(AirdropError::MathOverflow)?;
    let amount = campaign.per_wallet_amount;

    transfer_from_vault(
        &ctx.accounts.campaign,
        &ctx.accounts.vault,
        &ctx.accounts.mint,
        &ctx.accounts.claimant_token_account,
        &ctx.accounts.token_program,
        amount,
    )
}
