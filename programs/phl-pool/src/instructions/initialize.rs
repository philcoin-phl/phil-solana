use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{constants::*, error::PoolError, state::Pool};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mint::token_program = token_program)]
    pub phl_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mint::token_program = token_program,
        constraint = usdt_mint.key() != phl_mint.key() @ PoolError::PoolPairMustBePhlUsdt
    )]
    pub usdt_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        init,
        payer = payer,
        space = 8 + Pool::INIT_SPACE,
        seeds = [POOL_SEED, phl_mint.key().as_ref(), usdt_mint.key().as_ref()],
        bump
    )]
    pub pool: Box<Account<'info, Pool>>,
    #[account(
        init,
        payer = payer,
        seeds = [VAULT_SEED, pool.key().as_ref(), phl_mint.key().as_ref()],
        bump,
        token::mint = phl_mint,
        token::authority = pool,
        token::token_program = token_program
    )]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        init,
        payer = payer,
        seeds = [VAULT_SEED, pool.key().as_ref(), usdt_mint.key().as_ref()],
        bump,
        token::mint = usdt_mint,
        token::authority = pool,
        token::token_program = token_program
    )]
    pub usdt_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitializeParams {
    pub initial_owner: Pubkey,
    pub minimum_phl_per_sell: u64,
    pub daily_cap_phl: u64,
    pub cap_duration: i64,
    pub buy_fee_pips: u32,
    pub sell_fee_floor_pips: u32,
    pub sell_fee_at_cap_pips: u32,
}

pub fn handle_initialize(ctx: Context<Initialize>, params: InitializeParams) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let pool = &mut ctx.accounts.pool;
    pool.owner = params.initial_owner;
    pool.pending_owner = Pubkey::default();
    pool.phl_mint = ctx.accounts.phl_mint.key();
    pool.usdt_mint = ctx.accounts.usdt_mint.key();
    pool.bump = ctx.bumps.pool;
    pool.set_limits(params.minimum_phl_per_sell, params.daily_cap_phl)?;
    pool.set_fee_curve(params.buy_fee_pips, params.sell_fee_floor_pips, params.sell_fee_at_cap_pips)?;
    pool.cap_expires_at = 0;
    pool.set_cap_expiry(now.checked_add(params.cap_duration).ok_or(PoolError::MathOverflow)?);
    Ok(())
}
