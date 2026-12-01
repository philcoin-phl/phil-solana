use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    constants::*,
    error::PoolError,
    pricing::{quote_buy, quote_sell},
    state::{day_of, Pool, SellRecord, SellRecorded},
    token_transfer::move_tokens,
};

#[derive(Accounts)]
pub struct Swap<'info> {
    #[account(
        has_one = phl_mint,
        has_one = usdt_mint,
        seeds = [POOL_SEED, phl_mint.key().as_ref(), usdt_mint.key().as_ref()],
        bump = pool.bump
    )]
    pub pool: Box<Account<'info, Pool>>,
    #[account(mut)]
    pub trader: Signer<'info>,
    pub phl_mint: Box<InterfaceAccount<'info, Mint>>,
    pub usdt_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, seeds = [VAULT_SEED, pool.key().as_ref(), phl_mint.key().as_ref()], bump)]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, seeds = [VAULT_SEED, pool.key().as_ref(), usdt_mint.key().as_ref()], bump)]
    pub usdt_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = phl_mint, token::authority = trader, token::token_program = token_program)]
    pub trader_phl: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = usdt_mint, token::authority = trader, token::token_program = token_program)]
    pub trader_usdt: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[derive(Accounts)]
pub struct Sell<'info> {
    pub swap: Swap<'info>,
    #[account(
        init_if_needed,
        payer = swap.trader,
        space = 8 + SellRecord::INIT_SPACE,
        seeds = [SELL_RECORD_SEED, swap.pool.key().as_ref(), swap.trader.key().as_ref()],
        bump
    )]
    pub sell_record: Account<'info, SellRecord>,
    pub system_program: Program<'info, System>,
}

impl<'info> Swap<'info> {
    fn settle(
        &self,
        trader_source: &InterfaceAccount<'info, TokenAccount>,
        vault_in: &InterfaceAccount<'info, TokenAccount>,
        mint_in: &InterfaceAccount<'info, Mint>,
        amount_in: u64,
        vault_out: &InterfaceAccount<'info, TokenAccount>,
        trader_destination: &InterfaceAccount<'info, TokenAccount>,
        mint_out: &InterfaceAccount<'info, Mint>,
        amount_out: u64,
    ) -> Result<()> {
        move_tokens(&self.token_program, trader_source, vault_in, mint_in, self.trader.to_account_info(), amount_in, &[])?;
        let pool_seeds: &[&[u8]] = &[POOL_SEED, self.pool.phl_mint.as_ref(), self.pool.usdt_mint.as_ref(), &[self.pool.bump]];
        move_tokens(&self.token_program, vault_out, trader_destination, mint_out, self.pool.to_account_info(), amount_out, &[pool_seeds])
    }
}

pub fn handle_buy(ctx: Context<Swap>, usdt_amount: u64, min_phl_out: u64) -> Result<()> {
    let swap = &ctx.accounts;
    let quote = quote_buy(&swap.pool, usdt_amount, swap.usdt_vault.amount, swap.phl_vault.amount)?;
    require!(quote.amount_out >= min_phl_out, PoolError::SlippageExceeded);
    swap.settle(
        &swap.trader_usdt,
        &swap.usdt_vault,
        &swap.usdt_mint,
        usdt_amount,
        &swap.phl_vault,
        &swap.trader_phl,
        &swap.phl_mint,
        quote.amount_out,
    )
}

pub fn handle_sell(ctx: Context<Sell>, phl_amount: u64, min_usdt_out: u64) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let today = day_of(now);
    let swap = &ctx.accounts.swap;
    let already_sold = ctx.accounts.sell_record.sold_on(today);
    let quote = quote_sell(&swap.pool, phl_amount, already_sold, now, swap.phl_vault.amount, swap.usdt_vault.amount)?;
    require!(quote.amount_out >= min_usdt_out, PoolError::SlippageExceeded);
    swap.settle(
        &swap.trader_phl,
        &swap.phl_vault,
        &swap.phl_mint,
        phl_amount,
        &swap.usdt_vault,
        &swap.trader_usdt,
        &swap.usdt_mint,
        quote.amount_out,
    )?;
    let sold_today_after = already_sold + phl_amount;
    let trader = swap.trader.key();
    let sell_record = &mut ctx.accounts.sell_record;
    sell_record.day = today;
    sell_record.sold = sold_today_after;
    emit!(SellRecorded {
        trader,
        phl_amount,
        usdt_out: quote.amount_out,
        sold_today_after,
        fee_pips: quote.fee_pips,
    });
    Ok(())
}
