use anchor_lang::prelude::*;

use crate::{
    constants::{CAMPAIGN_SEED, CONFIG_SEED},
    error::AirdropError,
    state::{Campaign, Config},
};

#[derive(Accounts)]
pub struct ApproveCampaign<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ AirdropError::Unauthorized)]
    pub config: Account<'info, Config>,
    pub admin: Signer<'info>,
    #[account(mut, seeds = [CAMPAIGN_SEED, &campaign.id.to_le_bytes()], bump = campaign.bump)]
    pub campaign: Account<'info, Campaign>,
}

pub fn handle_approve_campaign(ctx: Context<ApproveCampaign>) -> Result<()> {
    let campaign = &mut ctx.accounts.campaign;
    require!(!campaign.approved, AirdropError::AlreadyApproved);
    require!(!campaign.deleted, AirdropError::Deleted);
    campaign.approved = true;
    Ok(())
}
