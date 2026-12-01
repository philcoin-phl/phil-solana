use anchor_lang::prelude::*;

use crate::constants::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, InitSpace)]
pub struct Tier {
    pub price_usd: u64,
    pub active: bool,
    pub duration_seconds: i64,
}

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub owner: Pubkey,
    pub kyc_signer: Pubkey,
    pub treasury: Pubkey,
    pub fee_recipient: Pubkey,
    pub process_fee_usd: u64,
    pub next_membership_id: u64,
    pub transfer_lock_duration: i64,
    pub tiers: [Tier; TIER_COUNT],
    pub paused: bool,
    pub bump: u8,
}

impl Config {
    pub fn tier(&self, tier: u8) -> Result<&Tier> {
        let index = tier
            .checked_sub(1)
            .map(usize::from)
            .filter(|&index| index < TIER_COUNT)
            .ok_or(crate::error::MembershipError::InvalidTier)?;
        Ok(&self.tiers[index])
    }

    pub fn active_tier(&self, tier: u8) -> Result<&Tier> {
        let found = self.tier(tier)?;
        require!(found.active, crate::error::MembershipError::InvalidTier);
        Ok(found)
    }

    pub fn is_expired(&self, membership: &Membership, now: i64) -> Result<bool> {
        let duration = self.tier(membership.tier)?.duration_seconds;
        Ok(duration > 0 && now >= membership.timestamp.saturating_add(duration))
    }
}

#[account]
#[derive(InitSpace)]
pub struct PaymentToken {
    pub mint: Pubkey,
    pub decimals: u8,
    pub price_usd_e8: u64,
    pub price_updated_at: i64,
    pub is_active: bool,
    pub total_escrowed: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Member {
    pub wallet: Pubkey,
    pub kyc_approved: bool,
    pub kyc_approved_at: i64,
    pub kyc_rejection_count: u8,
    pub referrer: Pubkey,
    pub active_membership: u64,
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace, Debug)]
pub enum MembershipStatus {
    Pending,
    Approved,
    Minted,
    Rejected,
    Refunded,
    Upgraded,
}

#[account]
#[derive(InitSpace)]
pub struct Membership {
    pub id: u64,
    pub buyer: Pubkey,
    pub payment_mint: Pubkey,
    pub referrer_l1: Pubkey,
    pub referrer_l2: Pubkey,
    pub amount_paid: u64,
    pub usd_value: u64,
    pub referral_l1_paid: u64,
    pub referral_l2_paid: u64,
    pub escrowed_amount: u64,
    pub fee_amount: u64,
    pub certificate_mint: Pubkey,
    pub timestamp: i64,
    pub tier: u8,
    pub status: MembershipStatus,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Certificate {
    pub membership_id: u64,
    pub mint: Pubkey,
    pub holder: Pubkey,
    pub tier: u8,
    pub purchase_timestamp: i64,
    pub transfer_unlock_time: i64,
    pub bump: u8,
}

impl Member {
    pub fn register(&mut self, wallet: Pubkey, bump: u8) {
        if self.wallet == Pubkey::default() {
            self.wallet = wallet;
            self.bump = bump;
        }
    }
}
