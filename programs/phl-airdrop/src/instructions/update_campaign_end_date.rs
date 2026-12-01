use anchor_lang::prelude::*;

use crate::{
    constants::{CAMPAIGN_SEED, CONFIG_SEED},
    error::AirdropError,
    instructions::require_admin_or_owner,
    state::{Campaign, Config},
};

#[derive(Accounts)]
pub struct ManageCampaign<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    pub authority: Signer<'info>,
    #[account(mut, seeds = [CAMPAIGN_SEED, &campaign.id.to_le_bytes()], bump = campaign.bump)]
    pub campaign: Account<'info, Campaign>,
}

pub fn handle_update_campaign_end_date(ctx: Context<ManageCampaign>, new_end_time: i64) -> Result<()> {
    let campaign = &mut ctx.accounts.campaign;
    require_admin_or_owner(ctx.accounts.config.admin, campaign, ctx.accounts.authority.key())?;
    require!(!campaign.deleted, AirdropError::Deleted);
    require!(new_end_time >= Clock::get()?.unix_timestamp, AirdropError::EndDateInPast);
    require!(new_end_time > campaign.start_time, AirdropError::EndBeforeStart);
    campaign.end_time = new_end_time;
    Ok(())
}
