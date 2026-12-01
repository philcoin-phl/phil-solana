pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("91CLiE2W5bZnyUMvHKRmauqc9G132iQc74Q8hbaDCCC9");

#[program]
pub mod phl_airdrop {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, admin: Pubkey) -> Result<()> {
        crate::instructions::initialize::handle_initialize(ctx, admin)
    }

    pub fn update_admin(ctx: Context<UpdateAdmin>, new_admin: Pubkey) -> Result<()> {
        crate::instructions::update_admin::handle_update_admin(ctx, new_admin)
    }

    pub fn propose_campaign(
        ctx: Context<ProposeCampaign>,
        campaign_id: u64,
        start_time: i64,
        end_time: i64,
        total_allocation: u64,
        per_wallet_amount: u64,
        user_id: u128,
    ) -> Result<()> {
        crate::instructions::propose_campaign::handle_propose_campaign(
            ctx,
            campaign_id,
            start_time,
            end_time,
            total_allocation,
            per_wallet_amount,
            user_id,
        )
    }

    pub fn approve_campaign(ctx: Context<ApproveCampaign>) -> Result<()> {
        crate::instructions::approve_campaign::handle_approve_campaign(ctx)
    }

    pub fn update_campaign_end_date(ctx: Context<ManageCampaign>, new_end_time: i64) -> Result<()> {
        crate::instructions::update_campaign_end_date::handle_update_campaign_end_date(ctx, new_end_time)
    }

    pub fn pause_campaign(ctx: Context<ManageCampaign>) -> Result<()> {
        crate::instructions::set_campaign_paused::handle_set_campaign_paused(ctx, true)
    }

    pub fn unpause_campaign(ctx: Context<ManageCampaign>) -> Result<()> {
        crate::instructions::set_campaign_paused::handle_set_campaign_paused(ctx, false)
    }

    pub fn delete_campaign(ctx: Context<DeleteCampaign>) -> Result<()> {
        crate::instructions::delete_campaign::handle_delete_campaign(ctx)
    }

    pub fn add_to_whitelist(ctx: Context<AddToWhitelist>, user: Pubkey, user_id: u128) -> Result<()> {
        crate::instructions::add_to_whitelist::handle_add_to_whitelist(ctx, user, user_id)
    }

    pub fn claim(ctx: Context<Claim>) -> Result<()> {
        crate::instructions::claim::handle_claim(ctx)
    }
}
