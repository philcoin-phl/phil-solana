use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub admin: Pubkey,
    pub mint: Pubkey,
    pub campaign_count: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Campaign {
    pub id: u64,
    pub owner: Pubkey,
    pub owner_user_id: u128,
    pub start_time: i64,
    pub end_time: i64,
    pub total_allocation: u64,
    pub claimed_amount: u64,
    pub per_wallet_amount: u64,
    pub unclaimed_whitelisted: u64,
    pub approved: bool,
    pub paused: bool,
    pub deleted: bool,
    pub bump: u8,
    pub vault_bump: u8,
}

impl Campaign {
    pub fn is_live_at(&self, now: i64) -> bool {
        now >= self.start_time && now <= self.end_time
    }
}

#[account]
#[derive(InitSpace)]
pub struct WhitelistEntry {
    pub campaign: Pubkey,
    pub user: Pubkey,
    pub user_id: u128,
    pub claimed: bool,
    pub bump: u8,
}
