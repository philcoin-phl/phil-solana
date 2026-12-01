use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{constants::*, error::PoolError, state::Pool, token_transfer::move_tokens};

#[derive(Accounts)]
pub struct OwnerLiquidity<'info> {
    #[account(
        has_one = owner @ PoolError::Unauthorized,
        has_one = phl_mint,
        has_one = usdt_mint,
        seeds = [POOL_SEED, phl_mint.key().as_ref(), usdt_mint.key().as_ref()],
        bump = pool.bump
    )]
    pub pool: Box<Account<'info, Pool>>,
    pub owner: Signer<'info>,
    pub phl_mint: Box<InterfaceAccount<'info, Mint>>,
    pub usdt_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, seeds = [VAULT_SEED, pool.key().as_ref(), phl_mint.key().as_ref()], bump)]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, seeds = [VAULT_SEED, pool.key().as_ref(), usdt_mint.key().as_ref()], bump)]
    pub usdt_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = phl_mint, token::authority = owner, token::token_program = token_program)]
    pub owner_phl: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = usdt_mint, token::authority = owner, token::token_program = token_program)]
    pub owner_usdt: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_add_liquidity(ctx: Context<OwnerLiquidity>, phl_amount: u64, usdt_amount: u64) -> Result<()> {
    let accounts = &ctx.accounts;
    let owner = accounts.owner.to_account_info();
    move_tokens(&accounts.token_program, &accounts.owner_phl, &accounts.phl_vault, &accounts.phl_mint, owner.clone(), phl_amount, &[])?;
    move_tokens(&accounts.token_program, &accounts.owner_usdt, &accounts.usdt_vault, &accounts.usdt_mint, owner, usdt_amount, &[])
}

pub fn handle_remove_liquidity(ctx: Context<OwnerLiquidity>, phl_amount: u64, usdt_amount: u64) -> Result<()> {
    let accounts = &ctx.accounts;
    let pool = &accounts.pool;
    let pool_seeds: &[&[u8]] = &[POOL_SEED, pool.phl_mint.as_ref(), pool.usdt_mint.as_ref(), &[pool.bump]];
    let pool_authority = pool.to_account_info();
    move_tokens(&accounts.token_program, &accounts.phl_vault, &accounts.owner_phl, &accounts.phl_mint, pool_authority.clone(), phl_amount, &[pool_seeds])?;
    move_tokens(&accounts.token_program, &accounts.usdt_vault, &accounts.owner_usdt, &accounts.usdt_mint, pool_authority, usdt_amount, &[pool_seeds])
}
