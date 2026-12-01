pub mod constants;
pub mod error;
pub mod instructions;
pub mod quote;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("DbwFoJW2yy9gPYxj57zBfCoEDz5dvUeJaDMEg4sobm2E");

#[program]
pub mod phl_sale {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, params: InitializeParams) -> Result<()> {
        crate::instructions::initialize::handle_initialize(ctx, params)
    }

    pub fn buy(
        ctx: Context<Buy>,
        usdt_amount: u64,
        price_e18: u128,
        deadline: i64,
        nonce: [u8; 32],
    ) -> Result<()> {
        crate::instructions::buy::handle_buy(ctx, usdt_amount, price_e18, deadline, nonce)
    }

    pub fn set_owner(ctx: Context<OwnerOnly>, new_owner: Pubkey) -> Result<()> {
        crate::instructions::admin::handle_set_owner(ctx, new_owner)
    }

    pub fn set_quote_signer(ctx: Context<OwnerOnly>, new_signer: Pubkey) -> Result<()> {
        crate::instructions::admin::handle_set_quote_signer(ctx, new_signer)
    }

    pub fn set_treasury(ctx: Context<OwnerOnly>, new_treasury: Pubkey) -> Result<()> {
        crate::instructions::admin::handle_set_treasury(ctx, new_treasury)
    }

    pub fn set_min_price_e18(ctx: Context<OwnerOnly>, new_min_price_e18: u128) -> Result<()> {
        crate::instructions::admin::handle_set_min_price_e18(ctx, new_min_price_e18)
    }

    pub fn set_max_usdt_per_tx(ctx: Context<OwnerOnly>, new_max_usdt_per_tx: u64) -> Result<()> {
        crate::instructions::admin::handle_set_max_usdt_per_tx(ctx, new_max_usdt_per_tx)
    }

    pub fn set_paused(ctx: Context<OwnerOnly>, paused: bool) -> Result<()> {
        crate::instructions::admin::handle_set_paused(ctx, paused)
    }

    pub fn withdraw_phl(ctx: Context<WithdrawPhl>, amount: u64) -> Result<()> {
        crate::instructions::admin::handle_withdraw_phl(ctx, amount)
    }

    pub fn recover_token(ctx: Context<RecoverToken>, amount: u64) -> Result<()> {
        crate::instructions::admin::handle_recover_token(ctx, amount)
    }
}
