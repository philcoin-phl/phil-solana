use anchor_lang::prelude::*;
use anchor_spl::token_interface::TokenAccount;

use crate::{
    constants::*,
    pricing::{self, SwapQuote},
    state::Pool,
};

#[derive(Accounts)]
pub struct Quote<'info> {
    pub pool: Box<Account<'info, Pool>>,
    #[account(seeds = [VAULT_SEED, pool.key().as_ref(), pool.phl_mint.as_ref()], bump)]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(seeds = [VAULT_SEED, pool.key().as_ref(), pool.usdt_mint.as_ref()], bump)]
    pub usdt_vault: Box<InterfaceAccount<'info, TokenAccount>>,
}

pub fn handle_quote_buy(ctx: Context<Quote>, usdt_amount: u64) -> Result<SwapQuote> {
    let accounts = &ctx.accounts;
    pricing::quote_buy(&accounts.pool, usdt_amount, accounts.usdt_vault.amount, accounts.phl_vault.amount)
}

pub fn handle_quote_sell(ctx: Context<Quote>, phl_amount: u64, already_sold: u64) -> Result<SwapQuote> {
    let accounts = &ctx.accounts;
    let now = Clock::get()?.unix_timestamp;
    pricing::quote_sell(&accounts.pool, phl_amount, already_sold, now, accounts.phl_vault.amount, accounts.usdt_vault.amount)
}
