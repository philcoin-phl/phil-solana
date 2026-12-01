use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub owner: Pubkey,
    pub quote_signer: Pubkey,
    pub treasury: Pubkey,
    pub usdt_mint: Pubkey,
    pub phl_mint: Pubkey,
    pub min_price_e18: u128,
    pub max_usdt_per_tx: u64,
    pub scale: u128,
    pub paused: bool,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct UsedQuote {
    pub buyer: Pubkey,
}

#[event]
pub struct Purchased {
    pub buyer: Pubkey,
    pub usdt_amount: u64,
    pub price_e18: u128,
    pub phl_out: u64,
    pub nonce: [u8; 32],
}
