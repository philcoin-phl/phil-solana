use anchor_lang::prelude::*;
use anchor_spl::token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked};

use crate::{
    constants::{CAMPAIGN_SEED, CONFIG_SEED, VAULT_SEED},
    error::AirdropError,
    state::{Campaign, Config},
};

#[derive(Accounts)]
#[instruction(campaign_id: u64)]
pub struct ProposeCampaign<'info> {
    #[account(mut)]
    pub proposer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(address = config.mint)]
    pub mint: InterfaceAccount<'info, Mint>,
    #[account(
        init,
        payer = proposer,
        space = 8 + Campaign::INIT_SPACE,
        seeds = [CAMPAIGN_SEED, &campaign_id.to_le_bytes()],
        bump
    )]
    pub campaign: Account<'info, Campaign>,
    #[account(
        init,
        payer = proposer,
        seeds = [VAULT_SEED, campaign.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = campaign,
        token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = proposer,
        token::token_program = token_program
    )]
    pub proposer_token_account: InterfaceAccount<'info, TokenAccount>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_propose_campaign(
    ctx: Context<ProposeCampaign>,
    campaign_id: u64,
    start_time: i64,
    end_time: i64,
    total_allocation: u64,
    per_wallet_amount: u64,
    user_id: u128,
) -> Result<()> {
    require!(start_time < end_time, AirdropError::InvalidTimeRange);
    require!(total_allocation > 0 && per_wallet_amount > 0, AirdropError::InvalidAmounts);
    require!(total_allocation % per_wallet_amount == 0, AirdropError::UnevenAllocation);

    let config = &mut ctx.accounts.config;
    let next_id = config.campaign_count.checked_add(1).ok_or(AirdropError::MathOverflow)?;
    require!(campaign_id == next_id, AirdropError::InvalidCampaignId);
    config.campaign_count = next_id;

    ctx.accounts.campaign.set_inner(Campaign {
        id: campaign_id,
        owner: ctx.accounts.proposer.key(),
        owner_user_id: user_id,
        start_time,
        end_time,
        total_allocation,
        claimed_amount: 0,
        per_wallet_amount,
        unclaimed_whitelisted: 0,
        approved: false,
        paused: false,
        deleted: false,
        bump: ctx.bumps.campaign,
        vault_bump: ctx.bumps.vault,
    });

    let accounts = TransferChecked {
        from: ctx.accounts.proposer_token_account.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.vault.to_account_info(),
        authority: ctx.accounts.proposer.to_account_info(),
    };
    transfer_checked(
        CpiContext::new(ctx.accounts.token_program.key(), accounts),
        total_allocation,
        ctx.accounts.mint.decimals,
    )
}
