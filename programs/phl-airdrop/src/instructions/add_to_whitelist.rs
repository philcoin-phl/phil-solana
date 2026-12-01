use anchor_lang::prelude::*;

use crate::{
    constants::{CAMPAIGN_SEED, WHITELIST_SEED},
    error::AirdropError,
    state::{Campaign, WhitelistEntry},
};

#[derive(Accounts)]
#[instruction(user: Pubkey)]
pub struct AddToWhitelist<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut, seeds = [CAMPAIGN_SEED, &campaign.id.to_le_bytes()], bump = campaign.bump)]
    pub campaign: Account<'info, Campaign>,
    #[account(
        init,
        payer = payer,
        space = 8 + WhitelistEntry::INIT_SPACE,
        seeds = [WHITELIST_SEED, campaign.key().as_ref(), user.as_ref()],
        bump
    )]
    pub whitelist_entry: Account<'info, WhitelistEntry>,
    pub system_program: Program<'info, System>,
}

pub fn handle_add_to_whitelist(ctx: Context<AddToWhitelist>, user: Pubkey, user_id: u128) -> Result<()> {
    let campaign = &mut ctx.accounts.campaign;
    require!(campaign.approved, AirdropError::NotApproved);
    require!(!campaign.deleted, AirdropError::Deleted);
    require!(!campaign.paused, AirdropError::CampaignPaused);
    require!(campaign.is_live_at(Clock::get()?.unix_timestamp), AirdropError::InvalidTimeRange);

    let unclaimed_after_join = campaign
        .unclaimed_whitelisted
        .checked_add(1)
        .ok_or(AirdropError::MathOverflow)?;
    let required = unclaimed_after_join
        .checked_mul(campaign.per_wallet_amount)
        .ok_or(AirdropError::MathOverflow)?;
    let available = campaign
        .total_allocation
        .checked_sub(campaign.claimed_amount)
        .ok_or(AirdropError::MathOverflow)?;
    require!(required <= available, AirdropError::ExceedsAvailableAllocation);

    campaign.unclaimed_whitelisted = unclaimed_after_join;
    ctx.accounts.whitelist_entry.set_inner(WhitelistEntry {
        campaign: campaign.key(),
        user,
        user_id,
        claimed: false,
        bump: ctx.bumps.whitelist_entry,
    });
    Ok(())
}
