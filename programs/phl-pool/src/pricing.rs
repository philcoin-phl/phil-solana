use anchor_lang::prelude::*;

use crate::{constants::MAX_LP_FEE_PIPS, error::PoolError, state::Pool};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwapQuote {
    pub amount_out: u64,
    pub fee_pips: u32,
    pub fee_amount: u64,
}

fn overflow() -> Error {
    error!(PoolError::MathOverflow)
}

fn mul_div_floor(multiplicand: u128, multiplier: u128, divisor: u128) -> Result<u128> {
    let quotient = multiplicand / divisor;
    let remainder = multiplicand % divisor;
    let whole = quotient.checked_mul(multiplier).ok_or_else(overflow)?;
    let fraction = remainder.checked_mul(multiplier).ok_or_else(overflow)? / divisor;
    whole.checked_add(fraction).ok_or_else(overflow)
}

fn fee_integral(pool: &Pool, volume: u128) -> Result<u128> {
    let floor_pips = u128::from(pool.sell_fee_floor_pips);
    let ceiling_pips = u128::from(pool.sell_fee_marginal_ceiling_pips());
    let cap = u128::from(pool.daily_cap_phl);
    if volume <= cap {
        let slope_times_volume = (ceiling_pips - floor_pips) * volume;
        let quadratic = mul_div_floor(slope_times_volume, volume, 2 * cap)?;
        return (floor_pips * volume).checked_add(quadratic).ok_or_else(overflow);
    }
    let up_to_cap = cap * (floor_pips + ceiling_pips) / 2;
    let beyond_cap = ceiling_pips.checked_mul(volume - cap).ok_or_else(overflow)?;
    up_to_cap.checked_add(beyond_cap).ok_or_else(overflow)
}

pub fn quote_sell_fee_pips(pool: &Pool, already_sold: u64, phl_amount: u64) -> Result<u32> {
    require!(phl_amount > 0, PoolError::ZeroAmount);
    let before = u128::from(already_sold);
    let after = before + u128::from(phl_amount);
    let accrued = fee_integral(pool, after)? - fee_integral(pool, before)?;
    u32::try_from(accrued / u128::from(phl_amount)).map_err(|_| overflow())
}

pub fn swap_exact_input(amount_in: u64, fee_pips: u32, reserve_in: u64, reserve_out: u64) -> Result<SwapQuote> {
    require!(amount_in > 0, PoolError::ZeroAmount);
    let pips_denominator = u128::from(MAX_LP_FEE_PIPS);
    let amount_in_less_fee = u128::from(amount_in) * (pips_denominator - u128::from(fee_pips)) / pips_denominator;
    let amount_out = u128::from(reserve_out) * amount_in_less_fee / (u128::from(reserve_in) + amount_in_less_fee).max(1);
    require!(amount_out > 0, PoolError::InsufficientLiquidity);
    Ok(SwapQuote {
        amount_out: u64::try_from(amount_out).map_err(|_| overflow())?,
        fee_pips,
        fee_amount: amount_in - u64::try_from(amount_in_less_fee).map_err(|_| overflow())?,
    })
}

pub fn quote_buy(pool: &Pool, usdt_amount: u64, usdt_reserve: u64, phl_reserve: u64) -> Result<SwapQuote> {
    swap_exact_input(usdt_amount, pool.buy_fee_pips, usdt_reserve, phl_reserve)
}

pub fn quote_sell(
    pool: &Pool,
    phl_amount: u64,
    already_sold: u64,
    now: i64,
    phl_reserve: u64,
    usdt_reserve: u64,
) -> Result<SwapQuote> {
    require!(phl_amount > 0, PoolError::ZeroAmount);
    require!(phl_amount >= pool.minimum_phl_per_sell, PoolError::SellBelowMinimum);
    let sold_after = already_sold.checked_add(phl_amount).ok_or_else(overflow)?;
    if pool.cap_active(now) {
        require!(sold_after <= pool.daily_cap_phl, PoolError::SellAboveDailyCap);
    }
    let fee_pips = quote_sell_fee_pips(pool, already_sold, phl_amount)?;
    swap_exact_input(phl_amount, fee_pips, phl_reserve, usdt_reserve)
}
