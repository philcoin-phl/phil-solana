use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::{constants::*, error::ErrorCode, payment::now, state::*};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct ProConfigParams {
    pub admin: Pubkey,
    pub keeper: Pubkey,
    pub executive_wallet: Pubkey,
    pub development_wallet: Pubkey,
    pub monthly_payment: u64,
    pub receiver1_share: u64,
    pub period: i64,
    pub alt_token: Pubkey,
}

#[derive(Accounts)]
pub struct ProInitialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(init, payer = payer, space = 8 + ProConfig::INIT_SPACE, seeds = [PRO_CONFIG_SEED], bump)]
    pub config: Box<Account<'info, ProConfig>>,
    pub base_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        init,
        payer = payer,
        space = 8 + ProPaymentToken::INIT_SPACE,
        seeds = [PRO_TOKEN_SEED, base_mint.key().as_ref()],
        bump
    )]
    pub base_payment_token: Box<Account<'info, ProPaymentToken>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ProAdmin<'info> {
    pub admin: Signer<'info>,
    #[account(mut, seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
}

#[derive(Accounts)]
pub struct ProAddPaymentToken<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + ProPaymentToken::INIT_SPACE,
        seeds = [PRO_TOKEN_SEED, mint.key().as_ref()],
        bump
    )]
    pub payment_token: Box<Account<'info, ProPaymentToken>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(mint: Pubkey)]
pub struct ProSetPaymentTokenStatus<'info> {
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(mut, seeds = [PRO_TOKEN_SEED, mint.as_ref()], bump)]
    pub payment_token: Box<Account<'info, ProPaymentToken>>,
}

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32])]
pub struct ProSetFreeUuid<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + ProFreeFlag::INIT_SPACE,
        seeds = [PRO_FREE_UUID_SEED, external_user_id_hash.as_ref()],
        bump
    )]
    pub free_uuid: Account<'info, ProFreeFlag>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct ProSetFreeWallet<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + ProFreeFlag::INIT_SPACE,
        seeds = [PRO_FREE_WALLET_SEED, wallet.as_ref()],
        bump
    )]
    pub free_wallet: Account<'info, ProFreeFlag>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(user_id: u64)]
pub struct ProSetUserFree<'info> {
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(mut, seeds = [PRO_USER_SEED, user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct ProImportParams {
    pub external_user_id: String,
    pub primary_wallet: Pubkey,
    pub payment_token: Pubkey,
    pub last_payment_timestamp: i64,
    pub flags: u8,
    pub plan: u8,
}

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32], params: ProImportParams)]
pub struct ProImportUser<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(mut, seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        init,
        payer = admin,
        space = 8 + ProUuidIndex::INIT_SPACE,
        seeds = [PRO_UUID_SEED, external_user_id_hash.as_ref()],
        bump
    )]
    pub uuid_index: Account<'info, ProUuidIndex>,
    #[account(
        init,
        payer = admin,
        space = 8 + ProUser::INIT_SPACE,
        seeds = [PRO_USER_SEED, (config.user_counter + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub user: Box<Account<'info, ProUser>>,
    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + ProWalletLink::INIT_SPACE,
        seeds = [PRO_WALLET_SEED, params.primary_wallet.as_ref()],
        bump
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ProCreateDateOffer<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(mut, seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        init,
        payer = admin,
        space = 8 + ProDateOffer::INIT_SPACE,
        seeds = [PRO_DATE_OFFER_SEED, (config.date_offer_counter + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub offer: Box<Account<'info, ProDateOffer>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(promo_code_hash: [u8; 32])]
pub struct ProCreatePromoOffer<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(mut, seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + ProPromoCodeIndex::INIT_SPACE,
        seeds = [PRO_PROMO_CODE_SEED, promo_code_hash.as_ref()],
        bump
    )]
    pub code_index: Account<'info, ProPromoCodeIndex>,
    #[account(
        init,
        payer = admin,
        space = 8 + ProPromoOffer::INIT_SPACE,
        seeds = [PRO_PROMO_OFFER_SEED, (config.promo_offer_counter + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub offer: Box<Account<'info, ProPromoOffer>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(offer_id: u64)]
pub struct ProSetDateOfferStatus<'info> {
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(mut, seeds = [PRO_DATE_OFFER_SEED, offer_id.to_le_bytes().as_ref()], bump)]
    pub offer: Box<Account<'info, ProDateOffer>>,
}

#[derive(Accounts)]
#[instruction(offer_id: u64)]
pub struct ProSetPromoOfferStatus<'info> {
    pub admin: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump, has_one = admin @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(mut, seeds = [PRO_PROMO_OFFER_SEED, offer_id.to_le_bytes().as_ref()], bump)]
    pub offer: Box<Account<'info, ProPromoOffer>>,
}

fn validate_billing(params: &ProConfigParams, base_token: Pubkey) -> Result<()> {
    require_keys_neq!(params.admin, Pubkey::default(), ErrorCode::InvalidAdmin);
    require_keys_neq!(params.keeper, Pubkey::default(), ErrorCode::InvalidAddress);
    require!(
        params.executive_wallet != Pubkey::default() && params.development_wallet != Pubkey::default(),
        ErrorCode::InvalidReceiver
    );
    require!(params.monthly_payment > 0, ErrorCode::InvalidMonthlyPayment);
    require!(params.period > 0, ErrorCode::InvalidPeriod);
    require!(params.receiver1_share <= params.monthly_payment, ErrorCode::ShareExceedsPayment);
    require_keys_neq!(params.alt_token, base_token, ErrorCode::AltEqBase);
    Ok(())
}

fn apply_billing(config: &mut ProConfig, params: &ProConfigParams) {
    config.admin = params.admin;
    config.keeper = params.keeper;
    config.executive_wallet = params.executive_wallet;
    config.development_wallet = params.development_wallet;
    config.monthly_payment = params.monthly_payment;
    config.receiver1_share = params.receiver1_share;
    config.receiver2_share = params.monthly_payment - params.receiver1_share;
    config.period = params.period;
    config.alt_token = params.alt_token;
}

pub fn register_payment_token(
    payment_token: &mut ProPaymentToken,
    mint: &InterfaceAccount<Mint>,
    is_base: bool,
) -> Result<()> {
    require!(payment_token.status == TOKEN_STATUS_UNREGISTERED, ErrorCode::AlreadyRegistered);
    payment_token.mint = mint.key();
    payment_token.status = TOKEN_STATUS_ACTIVE;
    payment_token.decimals = mint.decimals;
    payment_token.is_base = is_base;
    payment_token.registered_at = now()?;
    payment_token.last_alt_amount = 0;
    Ok(())
}

pub fn handle_pro_initialize(ctx: Context<ProInitialize>, params: ProConfigParams) -> Result<()> {
    let base_token = ctx.accounts.base_mint.key();
    validate_billing(&params, base_token)?;
    let config = &mut ctx.accounts.config;
    apply_billing(config, &params);
    config.base_token = base_token;
    config.annual_payment = 0;
    config.annual_period = 0;
    config.circuit_breaker = false;
    config.imported = false;
    config.user_counter = 0;
    config.date_offer_counter = 0;
    config.promo_offer_counter = 0;
    config.bump = ctx.bumps.config;
    register_payment_token(&mut ctx.accounts.base_payment_token, &ctx.accounts.base_mint, true)
}

pub fn handle_pro_update_config(ctx: Context<ProAdmin>, params: ProConfigParams) -> Result<()> {
    validate_billing(&params, ctx.accounts.config.base_token)?;
    apply_billing(&mut ctx.accounts.config, &params);
    Ok(())
}

pub fn handle_pro_set_circuit_breaker(ctx: Context<ProAdmin>, enabled: bool) -> Result<()> {
    ctx.accounts.config.circuit_breaker = enabled;
    Ok(())
}

pub fn handle_pro_set_annual_plan(ctx: Context<ProAdmin>, annual_payment: u64, annual_period: i64) -> Result<()> {
    require!(annual_period >= 0, ErrorCode::InvalidAnnualPlan);
    require!((annual_payment == 0) == (annual_period == 0), ErrorCode::InvalidAnnualPlan);
    ctx.accounts.config.annual_payment = annual_payment;
    ctx.accounts.config.annual_period = annual_period;
    Ok(())
}

pub fn handle_pro_finalize_import(ctx: Context<ProAdmin>) -> Result<()> {
    ctx.accounts.config.imported = true;
    Ok(())
}

pub fn handle_pro_add_payment_token(ctx: Context<ProAddPaymentToken>, is_base: bool) -> Result<()> {
    register_payment_token(&mut ctx.accounts.payment_token, &ctx.accounts.mint, is_base)
}

pub fn handle_pro_set_payment_token_status(ctx: Context<ProSetPaymentTokenStatus>, _mint: Pubkey, status: u8) -> Result<()> {
    require!(status <= TOKEN_STATUS_PAUSED, ErrorCode::InvalidStatus);
    let payment_token = &mut ctx.accounts.payment_token;
    require!(payment_token.status != TOKEN_STATUS_UNREGISTERED, ErrorCode::NotRegistered);
    payment_token.status = status;
    Ok(())
}

pub fn handle_pro_set_free_uuid(
    ctx: Context<ProSetFreeUuid>,
    _external_user_id_hash: [u8; 32],
    enabled: bool,
) -> Result<()> {
    ctx.accounts.free_uuid.enabled = enabled;
    Ok(())
}

pub fn handle_pro_set_free_wallet(ctx: Context<ProSetFreeWallet>, _wallet: Pubkey, enabled: bool) -> Result<()> {
    ctx.accounts.free_wallet.enabled = enabled;
    Ok(())
}

pub fn handle_pro_set_user_free(ctx: Context<ProSetUserFree>, _user_id: u64, enabled: bool) -> Result<()> {
    ctx.accounts.user.is_free = enabled;
    Ok(())
}

pub fn handle_pro_import_user(
    ctx: Context<ProImportUser>,
    external_user_id_hash: [u8; 32],
    params: ProImportParams,
) -> Result<()> {
    require_uuid_hash(&params.external_user_id, &external_user_id_hash)?;
    let config = &mut ctx.accounts.config;
    require!(!config.imported, ErrorCode::ImportFinalized);
    require!(params.external_user_id.len() <= MAX_EXTERNAL_ID_LEN, ErrorCode::ExternalUserIdTooLong);
    require!(ctx.accounts.wallet_link.user_id == 0, ErrorCode::WalletTaken);
    let plan = Plan::from_u8(params.plan).ok_or(ErrorCode::InvalidPlan)?;
    let new_id = config.user_counter.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    config.user_counter = new_id;
    ctx.accounts.uuid_index.user_id = new_id;
    ctx.accounts.wallet_link.user_id = new_id;
    ctx.accounts.user.set_inner(ProUser {
        id: new_id,
        last_payment_timestamp: params.last_payment_timestamp,
        primary_wallet: params.primary_wallet,
        active: params.flags & 1 != 0,
        is_free: params.flags & 2 != 0,
        offer_type: OfferType::None,
        plan,
        paid_cycles: 0,
        payment_token: params.payment_token,
        remaining_discounted_payments: 0,
        active_offer_id: 0,
        wallet_count: 1,
        external_user_id: params.external_user_id,
    });
    Ok(())
}

pub fn handle_pro_create_date_offer(
    ctx: Context<ProCreateDateOffer>,
    start_timestamp: i64,
    end_timestamp: i64,
    discount_percent: u64,
    discounted_payments: u64,
    description: String,
) -> Result<()> {
    require!(start_timestamp < end_timestamp, ErrorCode::InvalidTimeRange);
    require!(discount_percent > 0 && discount_percent <= MAX_PERCENT, ErrorCode::InvalidDiscountPercent);
    require!(discounted_payments > 0, ErrorCode::InvalidDiscountedPayments);
    require!(description.len() <= MAX_DESCRIPTION_LEN, ErrorCode::DescriptionTooLong);
    let config = &mut ctx.accounts.config;
    let offer_id = config.date_offer_counter.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    config.date_offer_counter = offer_id;
    ctx.accounts.offer.set_inner(ProDateOffer {
        id: offer_id,
        start_timestamp,
        end_timestamp,
        discount_percent,
        discounted_payments,
        active: true,
        description,
    });
    Ok(())
}

pub fn handle_pro_create_promo_offer(
    ctx: Context<ProCreatePromoOffer>,
    promo_code_hash: [u8; 32],
    discount_percent: u64,
    discounted_payments: u64,
    max_uses: u64,
    description: String,
) -> Result<()> {
    require!(discount_percent > 0 && discount_percent <= MAX_PERCENT, ErrorCode::InvalidDiscountPercent);
    require!(discounted_payments > 0, ErrorCode::InvalidDiscountedPayments);
    require!(max_uses > 0, ErrorCode::InvalidMaxUses);
    require!(description.len() <= MAX_DESCRIPTION_LEN, ErrorCode::DescriptionTooLong);
    require!(ctx.accounts.code_index.offer_id == 0, ErrorCode::PromoCodeExists);
    let config = &mut ctx.accounts.config;
    let offer_id = config.promo_offer_counter.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    config.promo_offer_counter = offer_id;
    ctx.accounts.code_index.offer_id = offer_id;
    ctx.accounts.offer.set_inner(ProPromoOffer {
        id: offer_id,
        code_hash: promo_code_hash,
        discount_percent,
        discounted_payments,
        max_uses,
        current_uses: 0,
        active: true,
        description,
    });
    Ok(())
}

pub fn handle_pro_set_date_offer_status(ctx: Context<ProSetDateOfferStatus>, _offer_id: u64, active: bool) -> Result<()> {
    ctx.accounts.offer.active = active;
    Ok(())
}

pub fn handle_pro_set_promo_offer_status(ctx: Context<ProSetPromoOfferStatus>, _offer_id: u64, active: bool) -> Result<()> {
    ctx.accounts.offer.active = active;
    Ok(())
}
