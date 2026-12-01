use anchor_lang::prelude::*;

#[error_code]
pub enum MembershipError {
    #[msg("Invalid or inactive tier")]
    InvalidTier,
    #[msg("Membership expired")]
    MembershipExpired,
    #[msg("Wallet already has a membership")]
    AlreadyHasMembership,
    #[msg("Wallet has no membership")]
    NoMembership,
    #[msg("New tier must be higher than the current tier")]
    CannotDowngrade,
    #[msg("KYC not approved")]
    KycNotApproved,
    #[msg("Signer is not the purchase buyer")]
    NotPurchaseBuyer,
    #[msg("Not enough KYC rejections for self refund")]
    InsufficientRejections,
    #[msg("Membership is not in the expected status")]
    InvalidStatus,
    #[msg("Nothing escrowed for this membership")]
    NoEscrowToRelease,
    #[msg("Payment token is not active")]
    InactivePaymentToken,
    #[msg("Payment exceeds max payment")]
    PaymentExceedsMax,
    #[msg("Invalid treasury")]
    InvalidTreasury,
    #[msg("Invalid fee recipient")]
    InvalidFeeRecipient,
    #[msg("Token price is stale")]
    StalePrice,
    #[msg("Amount exceeds free balance")]
    InsufficientFreeBalance,
    #[msg("Membership certificate not minted")]
    MembershipNotMinted,
    #[msg("Only the owner can call this instruction")]
    Unauthorized,
    #[msg("Sale is paused")]
    Paused,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("Referrer accounts missing or mismatched")]
    InvalidReferrerAccounts,
    #[msg("Payout token account missing or mismatched")]
    InvalidPayoutAccount,
    #[msg("Missing Ed25519 instruction before this instruction")]
    MissingEd25519Instruction,
    #[msg("Invalid KYC signature")]
    InvalidKycSignature,
    #[msg("KYC attestation expired")]
    KycAttestationExpired,
    #[msg("Certificate transfer is locked")]
    TransferLocked,
    #[msg("Account does not match the membership")]
    AccountMismatch,
}
