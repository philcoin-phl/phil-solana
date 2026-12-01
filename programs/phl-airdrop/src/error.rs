use anchor_lang::prelude::*;

#[error_code]
pub enum AirdropError {
    #[msg("Admin cannot be the default pubkey")]
    InvalidAdmin,
    #[msg("Signer is not allowed to perform this action")]
    Unauthorized,
    #[msg("New admin cannot be the default pubkey")]
    InvalidNewAdmin,
    #[msg("Start time must be before end time")]
    InvalidTimeRange,
    #[msg("Total and per-wallet amounts must be greater than zero")]
    InvalidAmounts,
    #[msg("Total allocation must be a multiple of the per-wallet amount")]
    UnevenAllocation,
    #[msg("Campaign id must be the next sequential id")]
    InvalidCampaignId,
    #[msg("Campaign is already approved")]
    AlreadyApproved,
    #[msg("Campaign is deleted")]
    Deleted,
    #[msg("Campaign is already deleted")]
    AlreadyDeleted,
    #[msg("End date is in the past")]
    EndDateInPast,
    #[msg("End date must be after start date")]
    EndBeforeStart,
    #[msg("Campaign is not approved")]
    NotApproved,
    #[msg("Wallet already claimed")]
    AlreadyClaimed,
    #[msg("Claim exceeds campaign allocation")]
    ExceedsAllocation,
    #[msg("Campaign is outside its time window")]
    InvalidTime,
    #[msg("Campaign is paused")]
    CampaignPaused,
    #[msg("Whitelisting would exceed the available allocation")]
    ExceedsAvailableAllocation,
    #[msg("Arithmetic overflow")]
    MathOverflow,
}
