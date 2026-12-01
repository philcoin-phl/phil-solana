pub mod constants;
pub mod error;
pub mod events;
pub mod instructions;
pub mod payment;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use payment::*;
pub use state::*;

declare_id!("9iEcAeYpenj7pBCWpetaTG3rBDWk5zro4zYRcicLgNKd");

#[program]
pub mod phl_subscriptions {
    use super::*;

    pub fn pro_initialize(ctx: Context<ProInitialize>, params: ProConfigParams) -> Result<()> {
        instructions::pro_admin::handle_pro_initialize(ctx, params)
    }

    pub fn pro_update_config(ctx: Context<ProAdmin>, params: ProConfigParams) -> Result<()> {
        instructions::pro_admin::handle_pro_update_config(ctx, params)
    }

    pub fn pro_set_circuit_breaker(ctx: Context<ProAdmin>, enabled: bool) -> Result<()> {
        instructions::pro_admin::handle_pro_set_circuit_breaker(ctx, enabled)
    }

    pub fn pro_set_annual_plan(ctx: Context<ProAdmin>, annual_payment: u64, annual_period: i64) -> Result<()> {
        instructions::pro_admin::handle_pro_set_annual_plan(ctx, annual_payment, annual_period)
    }

    pub fn pro_finalize_import(ctx: Context<ProAdmin>) -> Result<()> {
        instructions::pro_admin::handle_pro_finalize_import(ctx)
    }

    pub fn pro_add_payment_token(ctx: Context<ProAddPaymentToken>, is_base: bool) -> Result<()> {
        instructions::pro_admin::handle_pro_add_payment_token(ctx, is_base)
    }

    pub fn pro_set_payment_token_status(
        ctx: Context<ProSetPaymentTokenStatus>,
        mint: Pubkey,
        status: u8,
    ) -> Result<()> {
        instructions::pro_admin::handle_pro_set_payment_token_status(ctx, mint, status)
    }

    pub fn pro_set_free_uuid(
        ctx: Context<ProSetFreeUuid>,
        external_user_id_hash: [u8; 32],
        enabled: bool,
    ) -> Result<()> {
        instructions::pro_admin::handle_pro_set_free_uuid(ctx, external_user_id_hash, enabled)
    }

    pub fn pro_set_free_wallet(ctx: Context<ProSetFreeWallet>, wallet: Pubkey, enabled: bool) -> Result<()> {
        instructions::pro_admin::handle_pro_set_free_wallet(ctx, wallet, enabled)
    }

    pub fn pro_set_user_free(ctx: Context<ProSetUserFree>, user_id: u64, enabled: bool) -> Result<()> {
        instructions::pro_admin::handle_pro_set_user_free(ctx, user_id, enabled)
    }

    pub fn pro_import_user(
        ctx: Context<ProImportUser>,
        external_user_id_hash: [u8; 32],
        params: ProImportParams,
    ) -> Result<()> {
        instructions::pro_admin::handle_pro_import_user(ctx, external_user_id_hash, params)
    }

    pub fn pro_create_date_offer(
        ctx: Context<ProCreateDateOffer>,
        start_timestamp: i64,
        end_timestamp: i64,
        discount_percent: u64,
        discounted_payments: u64,
        description: String,
    ) -> Result<()> {
        instructions::pro_admin::handle_pro_create_date_offer(
            ctx,
            start_timestamp,
            end_timestamp,
            discount_percent,
            discounted_payments,
            description,
        )
    }

    pub fn pro_create_promo_offer(
        ctx: Context<ProCreatePromoOffer>,
        promo_code_hash: [u8; 32],
        discount_percent: u64,
        discounted_payments: u64,
        max_uses: u64,
        description: String,
    ) -> Result<()> {
        instructions::pro_admin::handle_pro_create_promo_offer(
            ctx,
            promo_code_hash,
            discount_percent,
            discounted_payments,
            max_uses,
            description,
        )
    }

    pub fn pro_set_date_offer_status(ctx: Context<ProSetDateOfferStatus>, offer_id: u64, active: bool) -> Result<()> {
        instructions::pro_admin::handle_pro_set_date_offer_status(ctx, offer_id, active)
    }

    pub fn pro_set_promo_offer_status(
        ctx: Context<ProSetPromoOfferStatus>,
        offer_id: u64,
        active: bool,
    ) -> Result<()> {
        instructions::pro_admin::handle_pro_set_promo_offer_status(ctx, offer_id, active)
    }

    pub fn pro_register<'info>(
        ctx: Context<'info, ProRegister<'info>>,
        external_user_id_hash: [u8; 32],
        external_user_id: String,
        plan: u8,
    ) -> Result<()> {
        instructions::pro_user::handle_pro_register(ctx, external_user_id_hash, external_user_id, plan)
    }

    pub fn pro_set_payment_token(ctx: Context<ProSetPaymentToken>, new_token: Pubkey) -> Result<()> {
        instructions::pro_user::handle_pro_set_payment_token(ctx, new_token)
    }

    pub fn pro_change_subscription(ctx: Context<ProCharge>, new_plan: u8) -> Result<()> {
        instructions::pro_user::handle_pro_change_subscription(ctx, new_plan)
    }

    pub fn pro_pay_self(ctx: Context<ProCharge>, per_user_amount: u64) -> Result<()> {
        instructions::pro_user::handle_pro_pay_self(ctx, per_user_amount)
    }

    pub fn pro_process_payment(
        ctx: Context<ProProcessPayment>,
        volatile_token: Pubkey,
        per_user_amount: u64,
    ) -> Result<()> {
        instructions::pro_user::handle_pro_process_payment(ctx, volatile_token, per_user_amount)
    }

    pub fn pro_approve_wallet_link(ctx: Context<ProApproveWalletLink>, new_wallet: Pubkey) -> Result<()> {
        instructions::pro_user::handle_pro_approve_wallet_link(ctx, new_wallet)
    }

    pub fn pro_revoke_wallet_link(ctx: Context<ProRevokeWalletLink>, pending_wallet: Pubkey) -> Result<()> {
        instructions::pro_user::handle_pro_revoke_wallet_link(ctx, pending_wallet)
    }

    pub fn pro_link_wallet(ctx: Context<ProLinkWallet>, external_user_id_hash: [u8; 32]) -> Result<()> {
        instructions::pro_user::handle_pro_link_wallet(ctx, external_user_id_hash)
    }

    pub fn pro_set_primary_wallet(ctx: Context<ProManageWallet>, target_wallet: Pubkey) -> Result<()> {
        instructions::pro_user::handle_pro_set_primary_wallet(ctx, target_wallet)
    }

    pub fn pro_unlink_wallet(ctx: Context<ProManageWallet>, target_wallet: Pubkey) -> Result<()> {
        instructions::pro_user::handle_pro_unlink_wallet(ctx, target_wallet)
    }

    pub fn pro_cancel(ctx: Context<ProUserAction>) -> Result<()> {
        instructions::pro_user::handle_pro_cancel(ctx)
    }

    pub fn pro_resume(ctx: Context<ProUserAction>) -> Result<()> {
        instructions::pro_user::handle_pro_resume(ctx)
    }

    pub fn pro_use_promo_code(ctx: Context<ProUsePromoCode>, promo_code_hash: [u8; 32]) -> Result<()> {
        instructions::pro_user::handle_pro_use_promo_code(ctx, promo_code_hash)
    }

    pub fn radio_initialize(ctx: Context<RadioInitialize>, params: RadioInitParams) -> Result<()> {
        instructions::radio::handle_radio_initialize(ctx, params)
    }

    pub fn radio_subscribe(
        ctx: Context<RadioSubscribe>,
        external_user_id_hash: [u8; 32],
        external_user_id: String,
        tier: u8,
        plan: u8,
    ) -> Result<()> {
        instructions::radio::handle_radio_subscribe(ctx, external_user_id_hash, external_user_id, tier, plan)
    }

    pub fn radio_subscribe_free_for(
        ctx: Context<RadioSubscribeFreeFor>,
        external_user_id_hash: [u8; 32],
        external_user_id: String,
        wallet: Pubkey,
        tier: u8,
        plan: u8,
    ) -> Result<()> {
        instructions::radio::handle_radio_subscribe_free_for(
            ctx,
            external_user_id_hash,
            external_user_id,
            wallet,
            tier,
            plan,
        )
    }

    pub fn radio_change_subscription(ctx: Context<RadioUserCharge>, tier: u8, plan: u8) -> Result<()> {
        instructions::radio::handle_radio_change_subscription(ctx, tier, plan)
    }

    pub fn radio_cancel(ctx: Context<RadioUserAction>) -> Result<()> {
        instructions::radio::handle_radio_cancel(ctx)
    }

    pub fn radio_resume(ctx: Context<RadioUserAction>) -> Result<()> {
        instructions::radio::handle_radio_resume(ctx)
    }

    pub fn radio_pay_self(ctx: Context<RadioUserCharge>) -> Result<()> {
        instructions::radio::handle_radio_pay_self(ctx)
    }

    pub fn radio_process_payment(ctx: Context<RadioProcessPayment>) -> Result<()> {
        instructions::radio::handle_radio_process_payment(ctx)
    }

    pub fn radio_set_prices(ctx: Context<RadioOwner>, tier: u8, monthly: u64, annual: u64) -> Result<()> {
        instructions::radio::handle_radio_set_prices(ctx, tier, monthly, annual)
    }

    pub fn radio_set_periods(ctx: Context<RadioOwner>, monthly_period: i64, annual_period: i64) -> Result<()> {
        instructions::radio::handle_radio_set_periods(ctx, monthly_period, annual_period)
    }

    pub fn radio_set_receivers(
        ctx: Context<RadioOwner>,
        executive_wallet: Pubkey,
        development_wallet: Pubkey,
        executive_share_bps: u64,
    ) -> Result<()> {
        instructions::radio::handle_radio_set_receivers(ctx, executive_wallet, development_wallet, executive_share_bps)
    }

    pub fn radio_set_keeper(ctx: Context<RadioOwner>, keeper: Pubkey) -> Result<()> {
        instructions::radio::handle_radio_set_keeper(ctx, keeper)
    }

    pub fn radio_transfer_ownership(ctx: Context<RadioOwner>, new_owner: Pubkey) -> Result<()> {
        instructions::radio::handle_radio_transfer_ownership(ctx, new_owner)
    }

    pub fn radio_pause(ctx: Context<RadioOwner>) -> Result<()> {
        instructions::radio::handle_radio_pause(ctx)
    }

    pub fn radio_unpause(ctx: Context<RadioOwner>) -> Result<()> {
        instructions::radio::handle_radio_unpause(ctx)
    }

    pub fn radio_set_free_by_uuid(
        ctx: Context<RadioSetFreeByUuid>,
        external_user_id_hash: [u8; 32],
        enabled: bool,
    ) -> Result<()> {
        instructions::radio::handle_radio_set_free_by_uuid(ctx, external_user_id_hash, enabled)
    }

    pub fn radio_set_user_free(ctx: Context<RadioSetUserFree>, enabled: bool) -> Result<()> {
        instructions::radio::handle_radio_set_user_free(ctx, enabled)
    }
}
