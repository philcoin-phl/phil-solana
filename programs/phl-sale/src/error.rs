use anchor_lang::prelude::*;

#[error_code]
pub enum SaleError {
    #[msg("Zero address")]
    ZeroAddress,
    #[msg("Zero amount")]
    ZeroAmount,
    #[msg("Zero price")]
    ZeroPrice,
    #[msg("Quote expired")]
    QuoteExpired,
    #[msg("Invalid quote signature")]
    InvalidSignature,
    #[msg("Ed25519 verification instruction must precede buy")]
    MissingEd25519Instruction,
    #[msg("PHL output rounds to zero")]
    PhlOutZero,
    #[msg("Insufficient PHL inventory")]
    InsufficientInventory,
    #[msg("Price below floor")]
    PriceBelowFloor,
    #[msg("Amount exceeds max per transaction")]
    ExceedsMaxPerTx,
    #[msg("PHL inventory cannot be recovered, use withdraw_phl")]
    CannotRecoverInventory,
    #[msg("Unsupported token decimals")]
    UnsupportedDecimals,
    #[msg("Sale is paused")]
    Paused,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("Only the owner can call this")]
    Unauthorized,
}
