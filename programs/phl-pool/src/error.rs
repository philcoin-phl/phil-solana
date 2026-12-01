use anchor_lang::prelude::*;

#[error_code]
pub enum PoolError {
    #[msg("Pool pair must be two distinct mints, PHL then USDT")]
    PoolPairMustBePhlUsdt,
    #[msg("Sell amount is below the minimum per sell")]
    SellBelowMinimum,
    #[msg("Sell would exceed the wallet daily cap")]
    SellAboveDailyCap,
    #[msg("Fee curve out of range")]
    FeeCurveOutOfRange,
    #[msg("Daily cap out of range")]
    DailyCapOutOfRange,
    #[msg("Caller is not the pool owner")]
    Unauthorized,
    #[msg("Caller is not the pending owner")]
    NotPendingOwner,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Output below the minimum requested")]
    SlippageExceeded,
    #[msg("Not enough liquidity for this swap")]
    InsufficientLiquidity,
    #[msg("Arithmetic overflow")]
    MathOverflow,
}
