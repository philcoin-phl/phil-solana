use anchor_lang::prelude::*;

#[error_code]
pub enum RewardsError {
    #[msg("Manager cannot be the default pubkey")]
    InvalidManager,
    #[msg("Fee receiver cannot be the default pubkey")]
    InvalidFeeReceiver,
    #[msg("Signer is not the manager")]
    UnauthorizedSender,
    #[msg("Each share must be between 1 and 10000 basis points")]
    InvalidSharePercent,
    #[msg("User, charity and development shares together exceed 10000 basis points")]
    SharesExceedTotal,
    #[msg("Claim delay cannot be negative")]
    InvalidClaimDelay,
    #[msg("Amount must be greater than zero")]
    InvalidAmount,
    #[msg("Amount exceeds the maximum claim limit")]
    AmountExceedsMaxClaimLimit,
    #[msg("Too many charities")]
    TooManyCharities,
    #[msg("Charity shares exceed the configured charity share")]
    ExceedsCharityShare,
    #[msg("Claim id must be the next sequential id")]
    InvalidClaimId,
    #[msg("Request should be pending")]
    RequestShouldBePending,
    #[msg("Request is not claimable yet")]
    RequestIsNotClaimableYet,
    #[msg("A token account is required for every charity")]
    MissingCharityAccount,
    #[msg("Charity token account does not match the charity receiver or mint")]
    InvalidCharityAccount,
    #[msg("Arithmetic overflow")]
    MathOverflow,
}
