use anchor_lang::prelude::*;

use crate::{constants::*, error::PoolError};

#[account]
#[derive(InitSpace)]
pub struct Pool {
    pub owner: Pubkey,
    pub pending_owner: Pubkey,
    pub phl_mint: Pubkey,
    pub usdt_mint: Pubkey,
    pub minimum_phl_per_sell: u64,
    pub daily_cap_phl: u64,
    pub cap_expires_at: i64,
    pub buy_fee_pips: u32,
    pub sell_fee_floor_pips: u32,
    pub sell_fee_at_cap_pips: u32,
    pub bump: u8,
}

impl Pool {
    pub fn cap_active(&self, now: i64) -> bool {
        now < self.cap_expires_at
    }

    pub fn sell_fee_marginal_ceiling_pips(&self) -> u32 {
        2 * self.sell_fee_at_cap_pips - self.sell_fee_floor_pips
    }

    pub fn set_fee_curve(&mut self, buy_pips: u32, sell_floor_pips: u32, sell_at_cap_pips: u32) -> Result<()> {
        require!(sell_at_cap_pips >= sell_floor_pips, PoolError::FeeCurveOutOfRange);
        let marginal_ceiling = 2 * u64::from(sell_at_cap_pips) - u64::from(sell_floor_pips);
        require!(marginal_ceiling <= u64::from(MAX_LP_FEE_PIPS), PoolError::FeeCurveOutOfRange);
        require!(buy_pips <= MAX_LP_FEE_PIPS, PoolError::FeeCurveOutOfRange);
        self.buy_fee_pips = buy_pips;
        self.sell_fee_floor_pips = sell_floor_pips;
        self.sell_fee_at_cap_pips = sell_at_cap_pips;
        emit!(FeeCurveUpdated { buy_pips, sell_floor_pips, sell_at_cap_pips });
        Ok(())
    }

    pub fn set_limits(&mut self, minimum_phl_per_sell: u64, daily_cap_phl: u64) -> Result<()> {
        require!(
            daily_cap_phl != 0 && daily_cap_phl >= minimum_phl_per_sell && daily_cap_phl <= MAX_DAILY_CAP,
            PoolError::DailyCapOutOfRange
        );
        self.minimum_phl_per_sell = minimum_phl_per_sell;
        self.daily_cap_phl = daily_cap_phl;
        emit!(LimitsUpdated { minimum_phl_per_sell, daily_cap_phl });
        Ok(())
    }

    pub fn set_cap_expiry(&mut self, new_expiry: i64) {
        emit!(CapExpiryUpdated { previous_expiry: self.cap_expires_at, new_expiry });
        self.cap_expires_at = new_expiry;
    }
}

#[account]
#[derive(InitSpace)]
pub struct SellRecord {
    pub day: i64,
    pub sold: u64,
}

impl SellRecord {
    pub fn sold_on(&self, day: i64) -> u64 {
        if self.day == day {
            self.sold
        } else {
            0
        }
    }
}

pub fn day_of(unix_timestamp: i64) -> i64 {
    unix_timestamp.div_euclid(SECONDS_PER_DAY)
}

#[event]
pub struct FeeCurveUpdated {
    pub buy_pips: u32,
    pub sell_floor_pips: u32,
    pub sell_at_cap_pips: u32,
}

#[event]
pub struct LimitsUpdated {
    pub minimum_phl_per_sell: u64,
    pub daily_cap_phl: u64,
}

#[event]
pub struct CapExpiryUpdated {
    pub previous_expiry: i64,
    pub new_expiry: i64,
}

#[event]
pub struct SellRecorded {
    pub trader: Pubkey,
    pub phl_amount: u64,
    pub usdt_out: u64,
    pub sold_today_after: u64,
    pub fee_pips: u32,
}
