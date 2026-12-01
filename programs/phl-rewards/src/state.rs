use anchor_lang::prelude::*;

use crate::{
    constants::{BASIS_POINTS_TOTAL, MAX_CHARITIES},
    error::RewardsError,
};

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub manager: Pubkey,
    pub fee_receiver: Pubkey,
    pub mint: Pubkey,
    pub user_share_bps: u16,
    pub charity_share_bps: u16,
    pub development_share_bps: u16,
    pub claim_delay: i64,
    pub max_claim_amount: u64,
    pub claim_count: u64,
    pub bump: u8,
    pub vault_bump: u8,
}

impl Config {
    pub fn validate_shares(&self) -> Result<()> {
        let shares = [self.user_share_bps, self.charity_share_bps, self.development_share_bps];
        require!(
            shares.iter().all(|share| *share > 0 && *share <= BASIS_POINTS_TOTAL),
            RewardsError::InvalidSharePercent
        );
        let total: u32 = shares.iter().map(|share| u32::from(*share)).sum();
        require!(total <= u32::from(BASIS_POINTS_TOTAL), RewardsError::SharesExceedTotal);
        Ok(())
    }

    pub fn validate_request(&self, amount: u64, charities: &[CharityShare]) -> Result<()> {
        require!(amount > 0, RewardsError::InvalidAmount);
        require!(amount <= self.max_claim_amount, RewardsError::AmountExceedsMaxClaimLimit);
        require!(charities.len() <= MAX_CHARITIES, RewardsError::TooManyCharities);
        let total_charity_bps: u32 = charities.iter().map(|charity| u32::from(charity.share_bps)).sum();
        require!(
            total_charity_bps <= u32::from(self.charity_share_bps),
            RewardsError::ExceedsCharityShare
        );
        Ok(())
    }

    pub fn next_claim_id(&mut self) -> Result<u64> {
        self.claim_count = self.claim_count.checked_add(1).ok_or(RewardsError::MathOverflow)?;
        Ok(self.claim_count)
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum ClaimStatus {
    Pending,
    Rejected,
    Claimed,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub struct CharityShare {
    pub receiver: Pubkey,
    pub share_bps: u16,
}

#[account]
#[derive(InitSpace)]
pub struct ClaimRequest {
    pub user: Pubkey,
    pub id: u64,
    pub amount: u64,
    pub claim_time: i64,
    pub status: ClaimStatus,
    pub bump: u8,
    #[max_len(MAX_CHARITIES)]
    pub charities: Vec<CharityShare>,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct InitializeParams {
    pub manager: Pubkey,
    pub fee_receiver: Pubkey,
    pub user_share_bps: u16,
    pub charity_share_bps: u16,
    pub development_share_bps: u16,
    pub claim_delay: i64,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, Default)]
pub struct UpdateConfigParams {
    pub manager: Option<Pubkey>,
    pub fee_receiver: Option<Pubkey>,
    pub user_share_bps: Option<u16>,
    pub charity_share_bps: Option<u16>,
    pub development_share_bps: Option<u16>,
    pub claim_delay: Option<i64>,
}

#[event]
pub struct ClaimRequested {
    pub user: Pubkey,
    pub id: u64,
    pub amount: u64,
    pub claim_time: i64,
}

#[event]
pub struct ClaimCanceled {
    pub id: u64,
}

#[event]
pub struct ClaimExecuted {
    pub id: u64,
    pub user: Pubkey,
    pub amount: u64,
    pub user_amount: u64,
    pub development_amount: u64,
    pub charities: Vec<Pubkey>,
    pub charity_amounts: Vec<u64>,
}
