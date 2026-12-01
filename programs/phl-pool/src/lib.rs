pub mod constants;
pub mod error;
pub mod instructions;
pub mod pricing;
pub mod state;
pub mod token_transfer;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use pricing::SwapQuote;
pub use state::*;

declare_id!("9GCoKGXADt8Cjp7EAuxBSN8UCD2oD179smZHFVeQhev1");

#[program]
pub mod phl_pool {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, params: InitializeParams) -> Result<()> {
        crate::instructions::initialize::handle_initialize(ctx, params)
    }

    pub fn add_liquidity(ctx: Context<OwnerLiquidity>, phl_amount: u64, usdt_amount: u64) -> Result<()> {
        crate::instructions::liquidity::handle_add_liquidity(ctx, phl_amount, usdt_amount)
    }

    pub fn remove_liquidity(ctx: Context<OwnerLiquidity>, phl_amount: u64, usdt_amount: u64) -> Result<()> {
        crate::instructions::liquidity::handle_remove_liquidity(ctx, phl_amount, usdt_amount)
    }

    pub fn buy(ctx: Context<Swap>, usdt_amount: u64, min_phl_out: u64) -> Result<()> {
        crate::instructions::swap::handle_buy(ctx, usdt_amount, min_phl_out)
    }

    pub fn sell(ctx: Context<Sell>, phl_amount: u64, min_usdt_out: u64) -> Result<()> {
        crate::instructions::swap::handle_sell(ctx, phl_amount, min_usdt_out)
    }

    pub fn quote_buy(ctx: Context<Quote>, usdt_amount: u64) -> Result<SwapQuote> {
        crate::instructions::quote::handle_quote_buy(ctx, usdt_amount)
    }

    pub fn quote_sell(ctx: Context<Quote>, phl_amount: u64, already_sold: u64) -> Result<SwapQuote> {
        crate::instructions::quote::handle_quote_sell(ctx, phl_amount, already_sold)
    }

    pub fn set_fee_curve(ctx: Context<OwnerOnly>, buy_pips: u32, sell_floor_pips: u32, sell_at_cap_pips: u32) -> Result<()> {
        crate::instructions::owner::handle_set_fee_curve(ctx, buy_pips, sell_floor_pips, sell_at_cap_pips)
    }

    pub fn set_limits(ctx: Context<OwnerOnly>, minimum_phl_per_sell: u64, daily_cap_phl: u64) -> Result<()> {
        crate::instructions::owner::handle_set_limits(ctx, minimum_phl_per_sell, daily_cap_phl)
    }

    pub fn set_cap_expiry(ctx: Context<OwnerOnly>, new_expiry: i64) -> Result<()> {
        crate::instructions::owner::handle_set_cap_expiry(ctx, new_expiry)
    }

    pub fn transfer_ownership(ctx: Context<OwnerOnly>, new_owner: Pubkey) -> Result<()> {
        crate::instructions::owner::handle_transfer_ownership(ctx, new_owner)
    }

    pub fn accept_ownership(ctx: Context<AcceptOwnership>) -> Result<()> {
        crate::instructions::owner::handle_accept_ownership(ctx)
    }
}
