pub const CONFIG_SEED: &[u8] = b"config";
pub const PAYMENT_TOKEN_SEED: &[u8] = b"payment_token";
pub const MEMBER_SEED: &[u8] = b"member";
pub const MEMBERSHIP_SEED: &[u8] = b"membership";
pub const CERTIFICATE_SEED: &[u8] = b"certificate";
pub const CERTIFICATE_MINT_SEED: &[u8] = b"certificate_mint";

pub const TIER_COUNT: usize = 3;
pub const DEFAULT_TIER_PRICES_USD: [u64; TIER_COUNT] = [200_000_000, 500_000_000, 1_000_000_000];
pub const USD_DECIMALS: u32 = 6;
pub const PRICE_DECIMALS: u32 = 8;
pub const MAX_PRICE_AGE_SECONDS: i64 = 86_400;

pub const REFERRAL_L1_BPS: u128 = 1_500;
pub const REFERRAL_L2_BPS: u128 = 500;
pub const BPS_DENOMINATOR: u128 = 10_000;
pub const MIN_REFERRER_TIER: u8 = 2;
pub const MIN_REJECTIONS_FOR_SELF_REFUND: u8 = 2;

pub const KYC_DOMAIN: &[u8] = b"phl-membership:kyc:v1";
pub const KYC_MESSAGE_LEN: usize = KYC_DOMAIN.len() + 32 + 32 + 8;
