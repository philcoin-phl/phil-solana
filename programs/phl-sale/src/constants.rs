use anchor_lang::prelude::*;

#[constant]
pub const CONFIG_SEED: &[u8] = b"config";

#[constant]
pub const USED_QUOTE_SEED: &[u8] = b"quote";

pub const PRICE_DECIMALS: u8 = 18;

pub const QUOTE_DOMAIN: &[u8; 16] = b"PHLSale:quote:v1";

pub const QUOTE_MESSAGE_LEN: usize = 144;
