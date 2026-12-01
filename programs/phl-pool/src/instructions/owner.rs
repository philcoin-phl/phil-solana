use anchor_lang::prelude::*;

use crate::{error::PoolError, state::Pool};

#[derive(Accounts)]
pub struct OwnerOnly<'info> {
    #[account(mut, has_one = owner @ PoolError::Unauthorized)]
    pub pool: Account<'info, Pool>,
    pub owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct AcceptOwnership<'info> {
    #[account(mut, constraint = pool.pending_owner == pending_owner.key() @ PoolError::NotPendingOwner)]
    pub pool: Account<'info, Pool>,
    pub pending_owner: Signer<'info>,
}

pub fn handle_set_fee_curve(ctx: Context<OwnerOnly>, buy_pips: u32, sell_floor_pips: u32, sell_at_cap_pips: u32) -> Result<()> {
    ctx.accounts.pool.set_fee_curve(buy_pips, sell_floor_pips, sell_at_cap_pips)
}

pub fn handle_set_limits(ctx: Context<OwnerOnly>, minimum_phl_per_sell: u64, daily_cap_phl: u64) -> Result<()> {
    ctx.accounts.pool.set_limits(minimum_phl_per_sell, daily_cap_phl)
}

pub fn handle_set_cap_expiry(ctx: Context<OwnerOnly>, new_expiry: i64) -> Result<()> {
    ctx.accounts.pool.set_cap_expiry(new_expiry);
    Ok(())
}

pub fn handle_transfer_ownership(ctx: Context<OwnerOnly>, new_owner: Pubkey) -> Result<()> {
    ctx.accounts.pool.pending_owner = new_owner;
    Ok(())
}

pub fn handle_accept_ownership(ctx: Context<AcceptOwnership>) -> Result<()> {
    let pool = &mut ctx.accounts.pool;
    pool.owner = pool.pending_owner;
    pool.pending_owner = Pubkey::default();
    Ok(())
}
