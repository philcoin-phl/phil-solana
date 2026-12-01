use anchor_lang::prelude::*;

#[constant]
pub const POOL_SEED: &[u8] = b"pool";

#[constant]
pub const VAULT_SEED: &[u8] = b"vault";

#[constant]
pub const SELL_RECORD_SEED: &[u8] = b"sell_record";

pub const SECONDS_PER_DAY: i64 = 86_400;

pub const MAX_LP_FEE_PIPS: u32 = 1_000_000;

pub const MAX_DAILY_CAP: u64 = 1_000_000_000_000_000_000;
