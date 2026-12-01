use anchor_lang::prelude::*;

#[constant]
pub const CONFIG_SEED: &[u8] = b"config";

#[constant]
pub const VAULT_SEED: &[u8] = b"vault";

#[constant]
pub const CLAIM_SEED: &[u8] = b"claim";

#[constant]
pub const BASIS_POINTS_TOTAL: u16 = 10_000;

#[constant]
pub const MAX_CLAIM_WHOLE_TOKENS: u64 = 5_000;

pub const MAX_CHARITIES: usize = 10;
