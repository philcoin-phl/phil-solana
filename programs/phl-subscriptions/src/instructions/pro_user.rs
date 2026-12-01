use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::ErrorCode,
    events::*,
    payment::*,
    state::*,
};

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32])]
pub struct ProRegister<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(mut, seeds = [PRO_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, ProConfig>>,
    pub payment: PaymentAccounts<'info>,
    #[account(seeds = [PRO_TOKEN_SEED, payment.mint.key().as_ref()], bump)]
    pub payment_token: Box<Account<'info, ProPaymentToken>>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProUuidIndex::INIT_SPACE,
        seeds = [PRO_UUID_SEED, external_user_id_hash.as_ref()],
        bump
    )]
    pub uuid_index: Account<'info, ProUuidIndex>,
    #[account(
        init,
        payer = wallet,
        space = 8 + ProUser::INIT_SPACE,
        seeds = [PRO_USER_SEED, (config.user_counter + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub user: Box<Account<'info, ProUser>>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProWalletLink::INIT_SPACE,
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(seeds = [PRO_FREE_UUID_SEED, external_user_id_hash.as_ref()], bump)]
    pub free_uuid: Option<Account<'info, ProFreeFlag>>,
    #[account(mut, seeds = [PRO_FREE_WALLET_SEED, wallet.key().as_ref()], bump)]
    pub free_wallet: Option<Account<'info, ProFreeFlag>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ProUserAction<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(mut, seeds = [PRO_USER_SEED, wallet_link.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
}

#[derive(Accounts)]
#[instruction(new_token: Pubkey)]
pub struct ProSetPaymentToken<'info> {
    pub wallet: Signer<'info>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(mut, seeds = [PRO_USER_SEED, wallet_link.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
    #[account(seeds = [PRO_TOKEN_SEED, new_token.as_ref()], bump)]
    pub payment_token: Box<Account<'info, ProPaymentToken>>,
}

#[derive(Accounts)]
pub struct ProCharge<'info> {
    pub wallet: Signer<'info>,
    #[account(seeds = [PRO_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, ProConfig>>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(mut, seeds = [PRO_USER_SEED, wallet_link.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
    pub payment: PaymentAccounts<'info>,
    #[account(seeds = [PRO_TOKEN_SEED, payment.mint.key().as_ref()], bump)]
    pub payment_token: Box<Account<'info, ProPaymentToken>>,
    pub date_offer: Option<Account<'info, ProDateOffer>>,
    pub promo_offer: Option<Account<'info, ProPromoOffer>>,
}

#[derive(Accounts)]
pub struct ProProcessPayment<'info> {
    pub authority: Signer<'info>,
    #[account(
        seeds = [PRO_CONFIG_SEED],
        bump = config.bump,
        constraint = authority.key() == config.keeper || authority.key() == config.admin @ ErrorCode::Unauthorized
    )]
    pub config: Box<Account<'info, ProConfig>>,
    pub payment: PaymentAccounts<'info>,
    #[account(mut, seeds = [PRO_TOKEN_SEED, payment.mint.key().as_ref()], bump)]
    pub payment_token: Box<Account<'info, ProPaymentToken>>,
    #[account(
        seeds = [PRO_WALLET_SEED, payment.source.owner.as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(mut, seeds = [PRO_USER_SEED, wallet_link.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
    pub date_offer: Option<Account<'info, ProDateOffer>>,
    pub promo_offer: Option<Account<'info, ProPromoOffer>>,
}

#[derive(Accounts)]
#[instruction(new_wallet: Pubkey)]
pub struct ProApproveWalletLink<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProWalletLink::INIT_SPACE,
        seeds = [PRO_WALLET_SEED, new_wallet.as_ref()],
        bump
    )]
    pub new_wallet_link: Account<'info, ProWalletLink>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProPendingLink::INIT_SPACE,
        seeds = [PRO_PENDING_LINK_SEED, wallet_link.user_id.to_le_bytes().as_ref(), new_wallet.as_ref()],
        bump
    )]
    pub pending_link: Account<'info, ProPendingLink>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(pending_wallet: Pubkey)]
pub struct ProRevokeWalletLink<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProPendingLink::INIT_SPACE,
        seeds = [PRO_PENDING_LINK_SEED, wallet_link.user_id.to_le_bytes().as_ref(), pending_wallet.as_ref()],
        bump
    )]
    pub pending_link: Account<'info, ProPendingLink>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32])]
pub struct ProLinkWallet<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProWalletLink::INIT_SPACE,
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(seeds = [PRO_UUID_SEED, external_user_id_hash.as_ref()], bump)]
    pub uuid_index: Account<'info, ProUuidIndex>,
    #[account(mut, seeds = [PRO_USER_SEED, uuid_index.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
    #[account(
        mut,
        seeds = [PRO_PENDING_LINK_SEED, uuid_index.user_id.to_le_bytes().as_ref(), wallet.key().as_ref()],
        bump
    )]
    pub pending_link: Account<'info, ProPendingLink>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(target_wallet: Pubkey)]
pub struct ProManageWallet<'info> {
    pub wallet: Signer<'info>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(mut, seeds = [PRO_USER_SEED, wallet_link.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
    #[account(mut, seeds = [PRO_WALLET_SEED, target_wallet.as_ref()], bump)]
    pub target_link: Account<'info, ProWalletLink>,
}

#[derive(Accounts)]
#[instruction(promo_code_hash: [u8; 32])]
pub struct ProUsePromoCode<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(
        seeds = [PRO_WALLET_SEED, wallet.key().as_ref()],
        bump,
        constraint = wallet_link.user_id != 0 @ ErrorCode::UserNotFound
    )]
    pub wallet_link: Account<'info, ProWalletLink>,
    #[account(mut, seeds = [PRO_USER_SEED, wallet_link.user_id.to_le_bytes().as_ref()], bump)]
    pub user: Box<Account<'info, ProUser>>,
    #[account(seeds = [PRO_PROMO_CODE_SEED, promo_code_hash.as_ref()], bump)]
    pub code_index: Account<'info, ProPromoCodeIndex>,
    #[account(mut, seeds = [PRO_PROMO_OFFER_SEED, code_index.offer_id.to_le_bytes().as_ref()], bump)]
    pub offer: Box<Account<'info, ProPromoOffer>>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + ProPromoUsage::INIT_SPACE,
        seeds = [PRO_PROMO_USAGE_SEED, wallet_link.user_id.to_le_bytes().as_ref(), promo_code_hash.as_ref()],
        bump
    )]
    pub usage: Account<'info, ProPromoUsage>,
    pub system_program: Program<'info, System>,
}

fn effective_token(config: &ProConfig, user: &ProUser) -> Pubkey {
    if user.payment_token == Pubkey::default() {
        config.base_token
    } else {
        user.payment_token
    }
}

fn plan_period(config: &ProConfig, plan: Plan) -> i64 {
    match plan {
        Plan::Monthly => config.period,
        Plan::Annual => config.annual_period,
    }
}

pub fn payment_due(config: &ProConfig, user: &ProUser, timestamp: i64) -> Result<(bool, i64)> {
    let next_due_at = user
        .last_payment_timestamp
        .checked_add(plan_period(config, user.plan))
        .ok_or(ErrorCode::MathOverflow)?;
    Ok((!user.is_free && timestamp >= next_due_at, next_due_at))
}

fn offer_discount_percent(
    user: &ProUser,
    date_offer: Option<&ProDateOffer>,
    promo_offer: Option<&ProPromoOffer>,
) -> Result<u64> {
    if user.remaining_discounted_payments == 0 {
        return Ok(0);
    }
    match user.offer_type {
        OfferType::None => Ok(0),
        OfferType::Date => {
            let offer = date_offer.ok_or(ErrorCode::ActiveOfferAccountMissing)?;
            require!(offer.id == user.active_offer_id, ErrorCode::ActiveOfferAccountMissing);
            Ok(if offer.active { offer.discount_percent } else { 0 })
        }
        OfferType::Promo => {
            let offer = promo_offer.ok_or(ErrorCode::ActiveOfferAccountMissing)?;
            require!(offer.id == user.active_offer_id, ErrorCode::ActiveOfferAccountMissing);
            Ok(if offer.active { offer.discount_percent } else { 0 })
        }
    }
}

fn discounted_amount(amount: u64, discount_percent: u64) -> Result<u64> {
    let discount = mul_div(amount, discount_percent, MAX_PERCENT)?;
    amount.checked_sub(discount).ok_or(error!(ErrorCode::MathOverflow))
}

fn consume_discount(user: &mut ProUser, discount_percent: u64) -> Result<()> {
    if discount_percent == 0 {
        return Ok(());
    }
    user.remaining_discounted_payments = user
        .remaining_discounted_payments
        .checked_sub(1)
        .ok_or(ErrorCode::MathOverflow)?;
    if user.remaining_discounted_payments == 0 {
        user.active_offer_id = 0;
        user.offer_type = OfferType::None;
    }
    Ok(())
}

fn pull_split(config: &ProConfig, payment: &PaymentAccounts, delegate_bump: u8, amount: u64) -> Result<()> {
    let executive_amount = mul_div(amount, config.receiver1_share, config.monthly_payment)?;
    let development_amount = amount.checked_sub(executive_amount).ok_or(ErrorCode::MathOverflow)?;
    payment.pull(delegate_bump, executive_amount, development_amount)
}

fn apply_date_offer_if_eligible(user: &mut ProUser, candidates: &[AccountInfo], timestamp: i64) -> Result<u64> {
    if user.offer_type != OfferType::None {
        return Ok(0);
    }
    for candidate in candidates {
        require_keys_eq!(*candidate.owner, crate::ID, ErrorCode::OfferNotFound);
        let offer = ProDateOffer::try_deserialize(&mut &candidate.try_borrow_data()?[..])?;
        if offer.active && timestamp >= offer.start_timestamp && timestamp <= offer.end_timestamp {
            user.active_offer_id = offer.id;
            user.offer_type = OfferType::Date;
            user.remaining_discounted_payments = offer.discounted_payments;
            return Ok(offer.discount_percent);
        }
    }
    Ok(0)
}

#[allow(clippy::too_many_arguments)]
fn charge_annual_immediate(
    config: &ProConfig,
    payment_token: &ProPaymentToken,
    user: &mut ProUser,
    payment: &PaymentAccounts,
    delegate_bump: u8,
    discount_percent: u64,
    give_bonus_month: bool,
    timestamp: i64,
) -> Result<u64> {
    let full_amount = if payment_token.is_base {
        config.annual_payment
    } else {
        require!(payment_token.last_alt_amount > 0, ErrorCode::VolatilePriceUnavailable);
        let scaled = mul_div(payment_token.last_alt_amount, config.annual_payment, config.monthly_payment)?;
        require!(scaled > 0, ErrorCode::VolatilePriceUnavailable);
        scaled
    };
    let amount = discounted_amount(full_amount, discount_percent)?;
    consume_discount(user, discount_percent)?;
    user.last_payment_timestamp = if give_bonus_month {
        timestamp.checked_add(config.period).ok_or(ErrorCode::MathOverflow)?
    } else {
        timestamp
    };
    user.paid_cycles = user.paid_cycles.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    pull_split(config, payment, delegate_bump, amount)?;
    emit!(ProPaymentTaken {
        user_id: user.id,
        wallet: payment.source.owner,
        token: payment.mint.key(),
        amount,
        timestamp,
    });
    Ok(amount)
}

#[allow(clippy::too_many_arguments)]
fn process_one(
    config: &ProConfig,
    payment_token: &ProPaymentToken,
    user: &mut ProUser,
    payment: &PaymentAccounts,
    delegate_bump: u8,
    date_offer: Option<&ProDateOffer>,
    promo_offer: Option<&ProPromoOffer>,
    volatile_token: Pubkey,
    per_user_amount: u64,
) -> Result<()> {
    let timestamp = now()?;
    let wallet = payment.source.owner;
    let chosen_token = effective_token(config, user);
    require_keys_eq!(payment.mint.key(), chosen_token, ErrorCode::WrongPaymentToken);
    payment.require_parties(wallet, config.executive_wallet, config.development_wallet)?;
    let user_id = user.id;
    let skip = |reason: SkipReason| {
        emit!(ProPaymentSkipped { user_id, wallet, reason: reason as u8, timestamp });
        Ok(())
    };
    if !user.active {
        return skip(SkipReason::Inactive);
    }
    if user.is_free {
        return skip(SkipReason::FreeTier);
    }
    if !payment_due(config, user, timestamp)?.0 {
        return skip(SkipReason::NotDue);
    }
    if payment_token.status != TOKEN_STATUS_ACTIVE {
        return skip(SkipReason::CircuitBreaker);
    }
    let full_amount = if payment_token.is_base {
        match user.plan {
            Plan::Annual => config.annual_payment,
            Plan::Monthly => config.monthly_payment,
        }
    } else {
        if config.circuit_breaker {
            return skip(SkipReason::CircuitBreaker);
        }
        if chosen_token != volatile_token || per_user_amount == 0 {
            return skip(SkipReason::AltAmountZero);
        }
        per_user_amount
    };
    let discount_percent = offer_discount_percent(user, date_offer, promo_offer)?;
    let amount = discounted_amount(full_amount, discount_percent)?;
    if payment.allowance() < amount {
        return skip(SkipReason::LowAllowance);
    }
    if payment.balance() < amount {
        return skip(SkipReason::LowBalance);
    }
    consume_discount(user, discount_percent)?;
    user.paid_cycles = user.paid_cycles.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    user.last_payment_timestamp = timestamp;
    pull_split(config, payment, delegate_bump, amount)?;
    emit!(ProPaymentTaken { user_id, wallet, token: chosen_token, amount, timestamp });
    Ok(())
}

pub fn handle_pro_register<'info>(
    ctx: Context<'info, ProRegister<'info>>,
    external_user_id_hash: [u8; 32],
    external_user_id: String,
    plan: u8,
) -> Result<()> {
    require_uuid_hash(&external_user_id, &external_user_id_hash)?;
    let plan = Plan::from_u8(plan).ok_or(ErrorCode::InvalidPlan)?;
    require!(external_user_id.len() <= MAX_EXTERNAL_ID_LEN, ErrorCode::ExternalUserIdTooLong);
    let accounts = ctx.accounts;
    let config = &mut accounts.config;
    let payment_token = &accounts.payment_token;
    require!(payment_token.status == TOKEN_STATUS_ACTIVE, ErrorCode::UnsupportedToken);
    require!(plan != Plan::Annual || config.annual_payment > 0, ErrorCode::AnnualDisabled);
    require!(payment_token.is_base || !config.circuit_breaker, ErrorCode::CircuitBreaker);
    require!(accounts.uuid_index.user_id == 0, ErrorCode::UuidAlreadyRegistered);
    require!(accounts.wallet_link.user_id == 0, ErrorCode::WalletAlreadyLinked);

    let wallet = accounts.wallet.key();
    let timestamp = now()?;
    let wallet_preapproved = accounts.free_wallet.as_ref().is_some_and(|flag| flag.enabled);
    let uuid_preapproved = accounts.free_uuid.as_ref().is_some_and(|flag| flag.enabled);
    let free = uuid_preapproved || wallet_preapproved;

    let new_id = config.user_counter.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    config.user_counter = new_id;
    accounts.uuid_index.user_id = new_id;
    accounts.wallet_link.user_id = new_id;
    let user = &mut accounts.user;
    user.set_inner(ProUser {
        id: new_id,
        last_payment_timestamp: timestamp,
        primary_wallet: wallet,
        active: true,
        is_free: free,
        offer_type: OfferType::None,
        plan,
        paid_cycles: 0,
        payment_token: if free { config.base_token } else { accounts.payment.mint.key() },
        remaining_discounted_payments: 0,
        active_offer_id: 0,
        wallet_count: 1,
        external_user_id: external_user_id.clone(),
    });
    let discount_percent = apply_date_offer_if_eligible(user, ctx.remaining_accounts, timestamp)?;

    if wallet_preapproved {
        if let Some(flag) = accounts.free_wallet.as_mut() {
            flag.enabled = false;
        }
    }

    let mut amount = 0;
    if plan == Plan::Annual && !free {
        accounts
            .payment
            .require_parties(wallet, config.executive_wallet, config.development_wallet)?;
        amount = charge_annual_immediate(
            config,
            payment_token,
            user,
            &accounts.payment,
            ctx.bumps.payment.delegate,
            discount_percent,
            true,
            timestamp,
        )?;
    }

    emit!(ProUserRegistered { user_id: new_id, wallet, external_user_id, amount, timestamp });
    Ok(())
}

pub fn handle_pro_set_payment_token(ctx: Context<ProSetPaymentToken>, new_token: Pubkey) -> Result<()> {
    let user = &mut ctx.accounts.user;
    require!(!user.is_free, ErrorCode::FreeUser);
    require!(ctx.accounts.payment_token.status == TOKEN_STATUS_ACTIVE, ErrorCode::UnsupportedToken);
    user.payment_token = new_token;
    Ok(())
}

pub fn handle_pro_change_subscription(ctx: Context<ProCharge>, new_plan: u8) -> Result<()> {
    let new_plan = Plan::from_u8(new_plan).ok_or(ErrorCode::InvalidPlan)?;
    let accounts = ctx.accounts;
    let config = &accounts.config;
    let user = &mut accounts.user;
    require!(!user.is_free, ErrorCode::FreeUser);
    require!(accounts.payment_token.status == TOKEN_STATUS_ACTIVE, ErrorCode::UnsupportedToken);
    let upgrading_to_annual = new_plan == Plan::Annual && user.plan != Plan::Annual;
    let downgrading_from_annual = new_plan != Plan::Annual && user.plan == Plan::Annual;
    require!(new_plan != Plan::Annual || config.annual_payment > 0, ErrorCode::AnnualDisabled);
    let new_token = accounts.payment.mint.key();
    user.plan = new_plan;
    user.payment_token = new_token;
    emit!(ProSubscriptionChanged { user_id: user.id, plan: new_plan, token: new_token });
    if upgrading_to_annual {
        let wallet = accounts.wallet.key();
        accounts
            .payment
            .require_parties(wallet, config.executive_wallet, config.development_wallet)?;
        let discount_percent = offer_discount_percent(
            user,
            accounts.date_offer.as_deref(),
            accounts.promo_offer.as_deref(),
        )?;
        charge_annual_immediate(
            config,
            &accounts.payment_token,
            user,
            &accounts.payment,
            ctx.bumps.payment.delegate,
            discount_percent,
            false,
            now()?,
        )?;
    } else if downgrading_from_annual && config.annual_period > config.period {
        user.last_payment_timestamp = user
            .last_payment_timestamp
            .checked_add(config.annual_period - config.period)
            .ok_or(ErrorCode::MathOverflow)?;
    }
    Ok(())
}

pub fn handle_pro_pay_self(ctx: Context<ProCharge>, per_user_amount: u64) -> Result<()> {
    let accounts = ctx.accounts;
    let config = &accounts.config;
    let user = &mut accounts.user;
    require!(user.active, ErrorCode::Inactive);
    require!(!user.is_free, ErrorCode::FreeTier);
    require!(payment_due(config, user, now()?)?.0, ErrorCode::NotDue);
    let chosen_token = effective_token(config, user);
    require_keys_eq!(accounts.wallet.key(), accounts.payment.source.owner, ErrorCode::InvalidWallet);
    let payment_token = &accounts.payment_token;
    if !payment_token.is_base {
        let mut floor = payment_token.last_alt_amount;
        if user.plan == Plan::Annual {
            floor = mul_div(floor, config.annual_payment, config.monthly_payment)?;
        }
        require!(per_user_amount >= floor, ErrorCode::AmountBelowAdminLast);
    }
    process_one(
        config,
        payment_token,
        user,
        &accounts.payment,
        ctx.bumps.payment.delegate,
        accounts.date_offer.as_deref(),
        accounts.promo_offer.as_deref(),
        chosen_token,
        per_user_amount,
    )
}

pub fn handle_pro_process_payment(
    ctx: Context<ProProcessPayment>,
    volatile_token: Pubkey,
    per_user_amount: u64,
) -> Result<()> {
    let accounts = ctx.accounts;
    let config = &accounts.config;
    if per_user_amount > 0 {
        require!(!config.circuit_breaker, ErrorCode::CircuitBreaker);
        if accounts.payment.mint.key() == volatile_token {
            accounts.payment_token.last_alt_amount = per_user_amount;
        }
    }
    process_one(
        config,
        &accounts.payment_token,
        &mut accounts.user,
        &accounts.payment,
        ctx.bumps.payment.delegate,
        accounts.date_offer.as_deref(),
        accounts.promo_offer.as_deref(),
        volatile_token,
        per_user_amount,
    )
}

pub fn handle_pro_approve_wallet_link(ctx: Context<ProApproveWalletLink>, new_wallet: Pubkey) -> Result<()> {
    require_keys_neq!(new_wallet, Pubkey::default(), ErrorCode::InvalidWallet);
    require!(ctx.accounts.new_wallet_link.user_id == 0, ErrorCode::WalletAlreadyLinked);
    ctx.accounts.pending_link.approved = true;
    Ok(())
}

pub fn handle_pro_revoke_wallet_link(ctx: Context<ProRevokeWalletLink>, _pending_wallet: Pubkey) -> Result<()> {
    ctx.accounts.pending_link.approved = false;
    Ok(())
}

pub fn handle_pro_link_wallet(ctx: Context<ProLinkWallet>, _external_user_id_hash: [u8; 32]) -> Result<()> {
    let accounts = ctx.accounts;
    require!(accounts.wallet_link.user_id == 0, ErrorCode::WalletAlreadyLinked);
    require!(accounts.pending_link.approved, ErrorCode::WalletLinkNotApproved);
    accounts.pending_link.approved = false;
    accounts.wallet_link.user_id = accounts.user.id;
    accounts.user.wallet_count = accounts.user.wallet_count.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    Ok(())
}

pub fn handle_pro_set_primary_wallet(ctx: Context<ProManageWallet>, target_wallet: Pubkey) -> Result<()> {
    require_keys_neq!(target_wallet, Pubkey::default(), ErrorCode::InvalidWallet);
    require!(ctx.accounts.target_link.user_id == ctx.accounts.user.id, ErrorCode::WalletNotLinkedToUser);
    ctx.accounts.user.primary_wallet = target_wallet;
    Ok(())
}

pub fn handle_pro_unlink_wallet(ctx: Context<ProManageWallet>, target_wallet: Pubkey) -> Result<()> {
    let user = &mut ctx.accounts.user;
    require!(ctx.accounts.target_link.user_id == user.id, ErrorCode::WalletNotLinkedToUser);
    require_keys_neq!(user.primary_wallet, target_wallet, ErrorCode::CannotRemovePrimary);
    require!(user.wallet_count > 1, ErrorCode::AtLeastOneWalletRequired);
    ctx.accounts.target_link.user_id = 0;
    user.wallet_count -= 1;
    Ok(())
}

pub fn handle_pro_cancel(ctx: Context<ProUserAction>) -> Result<()> {
    require!(ctx.accounts.user.active, ErrorCode::AlreadyInactive);
    ctx.accounts.user.active = false;
    Ok(())
}

pub fn handle_pro_resume(ctx: Context<ProUserAction>) -> Result<()> {
    require!(!ctx.accounts.user.active, ErrorCode::AlreadyActive);
    ctx.accounts.user.active = true;
    Ok(())
}

pub fn handle_pro_use_promo_code(ctx: Context<ProUsePromoCode>, _promo_code_hash: [u8; 32]) -> Result<()> {
    let accounts = ctx.accounts;
    let user = &mut accounts.user;
    require!(user.offer_type == OfferType::None, ErrorCode::UserAlreadyHasActiveOffer);
    require!(!accounts.usage.used, ErrorCode::PromoCodeAlreadyUsed);
    let offer = &mut accounts.offer;
    require!(offer.active && offer.current_uses < offer.max_uses, ErrorCode::InvalidOrExpiredPromoCode);
    offer.current_uses += 1;
    accounts.usage.used = true;
    user.active_offer_id = offer.id;
    user.offer_type = OfferType::Promo;
    user.remaining_discounted_payments = offer.discounted_payments;
    Ok(())
}
