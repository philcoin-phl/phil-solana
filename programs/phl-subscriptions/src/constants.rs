use anchor_lang::prelude::*;

#[constant]
pub const DELEGATE_SEED: &[u8] = b"delegate";
#[constant]
pub const PRO_CONFIG_SEED: &[u8] = b"pro_config";
#[constant]
pub const PRO_TOKEN_SEED: &[u8] = b"pro_token";
#[constant]
pub const PRO_USER_SEED: &[u8] = b"pro_user";
#[constant]
pub const PRO_UUID_SEED: &[u8] = b"pro_uuid";
#[constant]
pub const PRO_FREE_UUID_SEED: &[u8] = b"pro_free_uuid";
#[constant]
pub const PRO_WALLET_SEED: &[u8] = b"pro_wallet";
#[constant]
pub const PRO_FREE_WALLET_SEED: &[u8] = b"pro_free_wallet";
#[constant]
pub const PRO_PENDING_LINK_SEED: &[u8] = b"pro_pending_link";
#[constant]
pub const PRO_DATE_OFFER_SEED: &[u8] = b"pro_date_offer";
#[constant]
pub const PRO_PROMO_OFFER_SEED: &[u8] = b"pro_promo_offer";
#[constant]
pub const PRO_PROMO_CODE_SEED: &[u8] = b"pro_promo_code";
#[constant]
pub const PRO_PROMO_USAGE_SEED: &[u8] = b"pro_promo_usage";
#[constant]
pub const RADIO_CONFIG_SEED: &[u8] = b"radio_config";
#[constant]
pub const RADIO_USER_SEED: &[u8] = b"radio_user";
#[constant]
pub const RADIO_UUID_SEED: &[u8] = b"radio_uuid";

pub const MAX_EXTERNAL_ID_LEN: usize = 64;
pub const MAX_DESCRIPTION_LEN: usize = 200;
pub const MAX_PERCENT: u64 = 100;
pub const BPS_DENOMINATOR: u64 = 10_000;
pub const TOKEN_STATUS_UNREGISTERED: u8 = 0;
pub const TOKEN_STATUS_ACTIVE: u8 = 1;
pub const TOKEN_STATUS_PAUSED: u8 = 2;

pub const RADIO_DEFAULT_MONTHLY_PERIOD: i64 = 30 * 86_400;
pub const RADIO_DEFAULT_ANNUAL_PERIOD: i64 = 365 * 86_400;
pub const RADIO_DEFAULT_STARTER_MONTHLY: u64 = 99_990_000;
pub const RADIO_DEFAULT_STARTER_ANNUAL: u64 = 999_990_000;
pub const RADIO_DEFAULT_PRO_MONTHLY: u64 = 199_990_000;
pub const RADIO_DEFAULT_PRO_ANNUAL: u64 = 1_999_990_000;

pub fn uuid_hash(external_user_id: &str) -> [u8; 32] {
    solana_sha256_hasher::hash(external_user_id.as_bytes()).to_bytes()
}

pub fn require_uuid_hash(external_user_id: &str, expected_hash: &[u8; 32]) -> Result<()> {
    require!(
        uuid_hash(external_user_id) == *expected_hash,
        crate::error::ErrorCode::ExternalUserIdHashMismatch
    );
    Ok(())
}
