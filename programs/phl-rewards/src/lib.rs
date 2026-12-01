pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("GbUpEe6xjs2Mn8iLycxqkYZHjKRXar74hzfSxK76i1fP");

#[program]
pub mod phl_rewards {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, params: InitializeParams) -> Result<()> {
        crate::instructions::initialize::handle_initialize(ctx, params)
    }

    pub fn update_config(ctx: Context<ManagerOnly>, params: UpdateConfigParams) -> Result<()> {
        crate::instructions::admin::handle_update_config(ctx, params)
    }

    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        crate::instructions::admin::handle_withdraw(ctx, amount)
    }

    pub fn request_claim(
        ctx: Context<RequestClaim>,
        claim_id: u64,
        user: Pubkey,
        amount: u64,
        charities: Vec<CharityShare>,
    ) -> Result<()> {
        crate::instructions::request::handle_request_claim(ctx, claim_id, user, amount, charities, None)
    }

    pub fn request_custom_claim(
        ctx: Context<RequestClaim>,
        claim_id: u64,
        user: Pubkey,
        amount: u64,
        charities: Vec<CharityShare>,
        delay: i64,
    ) -> Result<()> {
        crate::instructions::request::handle_request_claim(ctx, claim_id, user, amount, charities, Some(delay))
    }

    pub fn cancel_claim(ctx: Context<CancelClaim>) -> Result<()> {
        crate::instructions::request::handle_cancel_claim(ctx)
    }

    pub fn claim<'info>(ctx: Context<'info, ExecuteClaim<'info>>) -> Result<()> {
        crate::instructions::payout::handle_claim(ctx, false)
    }

    pub fn claim_single_instant<'info>(ctx: Context<'info, ExecuteClaim<'info>>) -> Result<()> {
        crate::instructions::payout::handle_claim(ctx, true)
    }

    pub fn create_ticket_and_claim<'info>(
        ctx: Context<'info, CreateTicketAndClaim<'info>>,
        user: Pubkey,
        amount: u64,
        charities: Vec<CharityShare>,
    ) -> Result<()> {
        crate::instructions::payout::handle_create_ticket_and_claim(ctx, user, amount, charities)
    }
}
