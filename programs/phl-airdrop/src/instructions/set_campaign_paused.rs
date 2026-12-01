use anchor_lang::prelude::*;

use crate::instructions::{require_admin_or_owner, ManageCampaign};

pub fn handle_set_campaign_paused(ctx: Context<ManageCampaign>, paused: bool) -> Result<()> {
    let campaign = &mut ctx.accounts.campaign;
    require_admin_or_owner(ctx.accounts.config.admin, campaign, ctx.accounts.authority.key())?;
    campaign.paused = paused;
    Ok(())
}
