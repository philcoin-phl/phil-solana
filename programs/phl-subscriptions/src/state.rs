use anchor_lang::prelude::*;

use crate::constants::{MAX_DESCRIPTION_LEN, MAX_EXTERNAL_ID_LEN};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, InitSpace)]
pub enum Plan {
    Monthly,
    Annual,
}

impl Plan {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Plan::Monthly),
            1 => Some(Plan::Annual),
            _ => None,
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum OfferType {
    None,
    Date,
    Promo,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, InitSpace)]
pub enum Tier {
    Starter,
    Pro,
}

impl Tier {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Tier::Starter),
            1 => Some(Tier::Pro),
            _ => None,
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkipReason {
    NotRegistered,
    NoPrimaryWallet,
    Inactive,
    FreeTier,
    NotDue,
    CircuitBreaker,
    AltAmountZero,
    LowAllowance,
    LowBalance,
}

#[account]
#[derive(InitSpace)]
pub struct ProConfig {
    pub admin: Pubkey,
    pub keeper: Pubkey,
    pub base_token: Pubkey,
    pub executive_wallet: Pubkey,
    pub development_wallet: Pubkey,
    pub alt_token: Pubkey,
    pub monthly_payment: u64,
    pub receiver1_share: u64,
    pub receiver2_share: u64,
    pub period: i64,
    pub annual_payment: u64,
    pub annual_period: i64,
    pub circuit_breaker: bool,
    pub imported: bool,
    pub user_counter: u64,
    pub date_offer_counter: u64,
    pub promo_offer_counter: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct ProPaymentToken {
    pub mint: Pubkey,
    pub status: u8,
    pub decimals: u8,
    pub is_base: bool,
    pub registered_at: i64,
    pub last_alt_amount: u64,
}

#[account]
#[derive(InitSpace)]
pub struct ProUser {
    pub id: u64,
    pub last_payment_timestamp: i64,
    pub primary_wallet: Pubkey,
    pub active: bool,
    pub is_free: bool,
    pub offer_type: OfferType,
    pub plan: Plan,
    pub paid_cycles: u64,
    pub payment_token: Pubkey,
    pub remaining_discounted_payments: u64,
    pub active_offer_id: u64,
    pub wallet_count: u32,
    #[max_len(MAX_EXTERNAL_ID_LEN)]
    pub external_user_id: String,
}

#[account]
#[derive(InitSpace)]
pub struct ProUuidIndex {
    pub user_id: u64,
}

#[account]
#[derive(InitSpace)]
pub struct ProWalletLink {
    pub user_id: u64,
}

#[account]
#[derive(InitSpace)]
pub struct ProFreeFlag {
    pub enabled: bool,
}

#[account]
#[derive(InitSpace)]
pub struct ProPendingLink {
    pub approved: bool,
}

#[account]
#[derive(InitSpace)]
pub struct ProDateOffer {
    pub id: u64,
    pub start_timestamp: i64,
    pub end_timestamp: i64,
    pub discount_percent: u64,
    pub discounted_payments: u64,
    pub active: bool,
    #[max_len(MAX_DESCRIPTION_LEN)]
    pub description: String,
}

#[account]
#[derive(InitSpace)]
pub struct ProPromoOffer {
    pub id: u64,
    pub code_hash: [u8; 32],
    pub discount_percent: u64,
    pub discounted_payments: u64,
    pub max_uses: u64,
    pub current_uses: u64,
    pub active: bool,
    #[max_len(MAX_DESCRIPTION_LEN)]
    pub description: String,
}

#[account]
#[derive(InitSpace)]
pub struct ProPromoCodeIndex {
    pub offer_id: u64,
}

#[account]
#[derive(InitSpace)]
pub struct ProPromoUsage {
    pub used: bool,
}

#[account]
#[derive(InitSpace)]
pub struct RadioConfig {
    pub owner: Pubkey,
    pub keeper: Pubkey,
    pub payment_mint: Pubkey,
    pub executive_wallet: Pubkey,
    pub development_wallet: Pubkey,
    pub executive_share_bps: u64,
    pub monthly_period: i64,
    pub annual_period: i64,
    pub user_count: u64,
    pub prices: [[u64; 2]; 2],
    pub paused: bool,
    pub bump: u8,
}

impl RadioConfig {
    pub fn price(&self, tier: Tier, plan: Plan) -> u64 {
        self.prices[tier as usize][plan as usize]
    }

    pub fn period(&self, plan: Plan) -> i64 {
        match plan {
            Plan::Monthly => self.monthly_period,
            Plan::Annual => self.annual_period,
        }
    }
}

#[account]
#[derive(InitSpace)]
pub struct RadioUser {
    pub id: u64,
    pub last_payment_timestamp: i64,
    pub primary_wallet: Pubkey,
    pub active: bool,
    pub is_free: bool,
    pub plan: Plan,
    pub paid_cycles: u64,
    pub payment_token: Pubkey,
    pub tier: Tier,
    pub has_pending_change: bool,
    pub pending_tier: Tier,
    pub pending_plan: Plan,
    #[max_len(MAX_EXTERNAL_ID_LEN)]
    pub external_user_id: String,
}

#[account]
#[derive(InitSpace)]
pub struct RadioUuidIndex {
    pub user_id: u64,
    pub free_preapproved: bool,
}
