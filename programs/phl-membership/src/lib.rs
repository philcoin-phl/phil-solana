pub mod certificate;
pub mod constants;
pub mod error;
pub mod instructions;
pub mod kyc;
pub mod payments;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use payments::{PayoutAccounts, ReferralAccounts};
pub use state::*;

declare_id!("E3QrV3ECT3gHWWPcc6i53Zy9NXBqTYB68uZd3RDgdB4p");

#[program]
pub mod phl_membership {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        treasury: Pubkey,
        kyc_signer: Pubkey,
        transfer_lock_duration: i64,
    ) -> Result<()> {
        admin::handle_initialize(ctx, treasury, kyc_signer, transfer_lock_duration)
    }

    pub fn transfer_ownership(ctx: Context<OwnerConfig>, new_owner: Pubkey) -> Result<()> {
        admin::handle_transfer_ownership(ctx, new_owner)
    }

    pub fn set_kyc_signer(ctx: Context<OwnerConfig>, kyc_signer: Pubkey) -> Result<()> {
        admin::handle_set_kyc_signer(ctx, kyc_signer)
    }

    pub fn set_treasury(ctx: Context<OwnerConfig>, treasury: Pubkey) -> Result<()> {
        admin::handle_set_treasury(ctx, treasury)
    }

    pub fn set_fee_recipient(ctx: Context<OwnerConfig>, fee_recipient: Pubkey) -> Result<()> {
        admin::handle_set_fee_recipient(ctx, fee_recipient)
    }

    pub fn set_process_fee_usd(ctx: Context<OwnerConfig>, process_fee_usd: u64) -> Result<()> {
        admin::handle_set_process_fee_usd(ctx, process_fee_usd)
    }

    pub fn set_tier_duration(
        ctx: Context<OwnerConfig>,
        tier: u8,
        duration_seconds: i64,
    ) -> Result<()> {
        admin::handle_set_tier_duration(ctx, tier, duration_seconds)
    }

    pub fn set_transfer_lock_duration(ctx: Context<OwnerConfig>, duration: i64) -> Result<()> {
        admin::handle_set_transfer_lock_duration(ctx, duration)
    }

    pub fn pause(ctx: Context<OwnerConfig>) -> Result<()> {
        admin::handle_set_paused(ctx, true)
    }

    pub fn unpause(ctx: Context<OwnerConfig>) -> Result<()> {
        admin::handle_set_paused(ctx, false)
    }

    pub fn add_payment_token(ctx: Context<AddPaymentToken>, price_usd_e8: u64) -> Result<()> {
        admin::handle_add_payment_token(ctx, price_usd_e8)
    }

    pub fn set_payment_token_price(
        ctx: Context<UpdatePaymentToken>,
        price_usd_e8: u64,
    ) -> Result<()> {
        admin::handle_set_payment_token_price(ctx, price_usd_e8)
    }

    pub fn remove_payment_token(ctx: Context<UpdatePaymentToken>) -> Result<()> {
        admin::handle_remove_payment_token(ctx)
    }

    pub fn set_kyc_approved(
        ctx: Context<SetKycApproved>,
        wallet: Pubkey,
        approved: bool,
    ) -> Result<()> {
        admin::handle_set_kyc_approved(ctx, wallet, approved)
    }

    pub fn increment_kyc_rejection(
        ctx: Context<IncrementKycRejection>,
        wallet: Pubkey,
    ) -> Result<()> {
        admin::handle_increment_kyc_rejection(ctx, wallet)
    }

    pub fn emergency_withdraw_token(
        ctx: Context<EmergencyWithdrawToken>,
        amount: u64,
    ) -> Result<()> {
        admin::handle_emergency_withdraw_token(ctx, amount)
    }

    pub fn purchase_membership(
        ctx: Context<PurchaseMembership>,
        tier: u8,
        max_payment: u64,
        referrer: Option<Pubkey>,
    ) -> Result<()> {
        purchase::handle_purchase_membership(ctx, tier, max_payment, referrer)
    }

    pub fn purchase_membership_with_kyc(
        ctx: Context<PurchaseMembershipWithKyc>,
        tier: u8,
        max_payment: u64,
        referrer: Option<Pubkey>,
        kyc_expires_at: Option<i64>,
    ) -> Result<()> {
        purchase::handle_purchase_membership_with_kyc(
            ctx,
            tier,
            max_payment,
            referrer,
            kyc_expires_at,
        )
    }

    pub fn upgrade_membership(
        ctx: Context<UpgradeMembership>,
        new_tier: u8,
        max_payment: u64,
    ) -> Result<()> {
        upgrade::handle_upgrade_membership(ctx, new_tier, max_payment)
    }

    pub fn approve_kyc(ctx: Context<ApproveKyc>) -> Result<()> {
        review::handle_approve_kyc(ctx)
    }

    pub fn approve_and_mint(ctx: Context<ApproveAndMint>) -> Result<()> {
        review::handle_approve_and_mint(ctx)
    }

    pub fn reject_kyc(ctx: Context<ReviewMembership>) -> Result<()> {
        review::handle_reject_kyc(ctx)
    }

    pub fn mint_certificate(ctx: Context<IssueCertificate>) -> Result<()> {
        review::handle_mint_certificate(ctx)
    }

    pub fn refund(ctx: Context<RefundMembership>) -> Result<()> {
        review::handle_refund(ctx)
    }

    pub fn self_refund(ctx: Context<RefundMembership>) -> Result<()> {
        review::handle_self_refund(ctx)
    }

    pub fn transfer_certificate(ctx: Context<TransferCertificate>) -> Result<()> {
        transfer_certificate::handle_transfer_certificate(ctx)
    }
}
