use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    constants::{CAMPAIGN_SEED, CONFIG_SEED, VAULT_SEED},
    error::AirdropError,
    instructions::{require_admin_or_owner, transfer_from_vault},
    state::{Campaign, Config},
};

#[derive(Accounts)]
pub struct DeleteCampaign<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    pub authority: Signer<'info>,
    #[account(mut, seeds = [CAMPAIGN_SEED, &campaign.id.to_le_bytes()], bump = campaign.bump)]
    pub campaign: Account<'info, Campaign>,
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
        token::authority = campaign.owner,
        token::token_program = token_program
    )]
    pub owner_token_account: InterfaceAccount<'info, TokenAccount>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_delete_campaign(ctx: Context<DeleteCampaign>) -> Result<()> {
    let campaign = &mut ctx.accounts.campaign;
    require_admin_or_owner(ctx.accounts.config.admin, campaign, ctx.accounts.authority.key())?;
    require!(!campaign.deleted, AirdropError::AlreadyDeleted);
    campaign.deleted = true;

    let allocated_to_whitelisted = campaign
        .unclaimed_whitelisted
        .checked_mul(campaign.per_wallet_amount)
        .ok_or(AirdropError::MathOverflow)?;
    let reserved = campaign
        .claimed_amount
        .checked_add(allocated_to_whitelisted)
        .ok_or(AirdropError::MathOverflow)?;
    let available_for_refund = campaign
        .total_allocation
        .checked_sub(reserved)
        .ok_or(AirdropError::MathOverflow)?;

    if available_for_refund > 0 {
        campaign.total_allocation = reserved;
        transfer_from_vault(
            &ctx.accounts.campaign,
            &ctx.accounts.vault,
            &ctx.accounts.mint,
            &ctx.accounts.owner_token_account,
            &ctx.accounts.token_program,
            available_for_refund,
        )?;
    }
    Ok(())
}
