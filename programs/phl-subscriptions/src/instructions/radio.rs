use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::{
    constants::*,
    error::ErrorCode,
    events::*,
    payment::*,
    state::*,
};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct RadioInitParams {
    pub owner: Pubkey,
    pub keeper: Pubkey,
    pub executive_wallet: Pubkey,
    pub development_wallet: Pubkey,
    pub executive_share_bps: u64,
}

#[derive(Accounts)]
pub struct RadioInitialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(init, payer = payer, space = 8 + RadioConfig::INIT_SPACE, seeds = [RADIO_CONFIG_SEED], bump)]
    pub config: Box<Account<'info, RadioConfig>>,
    pub payment_mint: Box<InterfaceAccount<'info, Mint>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RadioOwner<'info> {
    pub owner: Signer<'info>,
    #[account(mut, seeds = [RADIO_CONFIG_SEED], bump = config.bump, has_one = owner @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, RadioConfig>>,
}

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32])]
pub struct RadioSubscribe<'info> {
    #[account(mut)]
    pub wallet: Signer<'info>,
    #[account(mut, seeds = [RADIO_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(constraint = payment.mint.key() == config.payment_mint @ ErrorCode::WrongPaymentToken)]
    pub payment: PaymentAccounts<'info>,
    #[account(
        init_if_needed,
        payer = wallet,
        space = 8 + RadioUuidIndex::INIT_SPACE,
        seeds = [RADIO_UUID_SEED, external_user_id_hash.as_ref()],
        bump
    )]
    pub uuid_index: Account<'info, RadioUuidIndex>,
    #[account(
        init,
        payer = wallet,
        space = 8 + RadioUser::INIT_SPACE,
        seeds = [RADIO_USER_SEED, (config.user_count + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub user: Box<Account<'info, RadioUser>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32])]
pub struct RadioSubscribeFreeFor<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, seeds = [RADIO_CONFIG_SEED], bump = config.bump, has_one = owner @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(
        init_if_needed,
        payer = owner,
        space = 8 + RadioUuidIndex::INIT_SPACE,
        seeds = [RADIO_UUID_SEED, external_user_id_hash.as_ref()],
        bump
    )]
    pub uuid_index: Account<'info, RadioUuidIndex>,
    #[account(
        init,
        payer = owner,
        space = 8 + RadioUser::INIT_SPACE,
        seeds = [RADIO_USER_SEED, (config.user_count + 1).to_le_bytes().as_ref()],
        bump
    )]
    pub user: Box<Account<'info, RadioUser>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RadioUserAction<'info> {
    pub wallet: Signer<'info>,
    #[account(seeds = [RADIO_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(mut, constraint = user.primary_wallet == wallet.key() @ ErrorCode::NotPrimaryWallet)]
    pub user: Box<Account<'info, RadioUser>>,
}

#[derive(Accounts)]
pub struct RadioUserCharge<'info> {
    pub wallet: Signer<'info>,
    #[account(seeds = [RADIO_CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(mut, constraint = user.primary_wallet == wallet.key() @ ErrorCode::NotPrimaryWallet)]
    pub user: Box<Account<'info, RadioUser>>,
    #[account(constraint = payment.mint.key() == config.payment_mint @ ErrorCode::WrongPaymentToken)]
    pub payment: PaymentAccounts<'info>,
}

#[derive(Accounts)]
pub struct RadioProcessPayment<'info> {
    pub authority: Signer<'info>,
    #[account(
        seeds = [RADIO_CONFIG_SEED],
        bump = config.bump,
        constraint = authority.key() == config.keeper || authority.key() == config.owner @ ErrorCode::NotKeeper
    )]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(mut)]
    pub user: Box<Account<'info, RadioUser>>,
    #[account(constraint = payment.mint.key() == config.payment_mint @ ErrorCode::WrongPaymentToken)]
    pub payment: PaymentAccounts<'info>,
}

#[derive(Accounts)]
#[instruction(external_user_id_hash: [u8; 32])]
pub struct RadioSetFreeByUuid<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(seeds = [RADIO_CONFIG_SEED], bump = config.bump, has_one = owner @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(
        init_if_needed,
        payer = owner,
        space = 8 + RadioUuidIndex::INIT_SPACE,
        seeds = [RADIO_UUID_SEED, external_user_id_hash.as_ref()],
        bump
    )]
    pub uuid_index: Account<'info, RadioUuidIndex>,
    #[account(mut)]
    pub user: Option<Account<'info, RadioUser>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RadioSetUserFree<'info> {
    pub owner: Signer<'info>,
    #[account(seeds = [RADIO_CONFIG_SEED], bump = config.bump, has_one = owner @ ErrorCode::Unauthorized)]
    pub config: Box<Account<'info, RadioConfig>>,
    #[account(mut)]
    pub user: Box<Account<'info, RadioUser>>,
}

fn validate_tier(tier: u8) -> Result<Tier> {
    Tier::from_u8(tier).ok_or(error!(ErrorCode::InvalidTier))
}

fn validate_plan(plan: u8) -> Result<Plan> {
    Plan::from_u8(plan).ok_or(error!(ErrorCode::InvalidPlan))
}

fn require_not_paused(config: &RadioConfig) -> Result<()> {
    require!(!config.paused, ErrorCode::Paused);
    Ok(())
}

fn set_prices_checked(config: &mut RadioConfig, tier: Tier, monthly: u64, annual: u64) -> Result<()> {
    require!(monthly > 0 && annual > 0, ErrorCode::InvalidPrice);
    config.prices[tier as usize] = [monthly, annual];
    Ok(())
}

fn set_receivers_checked(
    config: &mut RadioConfig,
    executive_wallet: Pubkey,
    development_wallet: Pubkey,
    executive_share_bps: u64,
) -> Result<()> {
    require!(
        executive_wallet != Pubkey::default() && development_wallet != Pubkey::default(),
        ErrorCode::InvalidAddress
    );
    require!(executive_share_bps <= BPS_DENOMINATOR, ErrorCode::InvalidShare);
    config.executive_wallet = executive_wallet;
    config.development_wallet = development_wallet;
    config.executive_share_bps = executive_share_bps;
    Ok(())
}

fn radio_payment_due(config: &RadioConfig, user: &RadioUser, timestamp: i64) -> Result<(bool, i64)> {
    let next_due_at = user
        .last_payment_timestamp
        .checked_add(config.period(user.plan))
        .ok_or(ErrorCode::MathOverflow)?;
    Ok((timestamp >= next_due_at, next_due_at))
}

fn pending_amount(config: &RadioConfig, user: &RadioUser) -> u64 {
    if user.has_pending_change {
        config.price(user.pending_tier, user.pending_plan)
    } else {
        config.price(user.tier, user.plan)
    }
}

fn apply_pending_change(user: &mut RadioUser) {
    if !user.has_pending_change {
        return;
    }
    user.tier = user.pending_tier;
    user.plan = user.pending_plan;
    user.has_pending_change = false;
}

fn collect(
    config: &RadioConfig,
    user: &RadioUser,
    payment: &PaymentAccounts,
    delegate_bump: u8,
    amount: u64,
    timestamp: i64,
) -> Result<()> {
    payment.require_parties(user.primary_wallet, config.executive_wallet, config.development_wallet)?;
    let executive_amount = mul_div(amount, config.executive_share_bps, BPS_DENOMINATOR)?;
    let development_amount = amount.checked_sub(executive_amount).ok_or(ErrorCode::MathOverflow)?;
    payment.pull(delegate_bump, executive_amount, development_amount)?;
    emit!(RadioPaymentTaken {
        user_id: user.id,
        wallet: user.primary_wallet,
        token: config.payment_mint,
        amount,
        timestamp,
    });
    Ok(())
}

fn charge_cycle(config: &RadioConfig, user: &mut RadioUser, payment: &PaymentAccounts, delegate_bump: u8) -> Result<()> {
    let timestamp = now()?;
    let amount = config.price(user.tier, user.plan);
    user.paid_cycles = user.paid_cycles.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    user.last_payment_timestamp = timestamp;
    collect(config, user, payment, delegate_bump, amount, timestamp)
}

#[allow(clippy::too_many_arguments)]
fn register_user(
    config: &mut RadioConfig,
    uuid_index: &mut RadioUuidIndex,
    user: &mut RadioUser,
    external_user_id: String,
    wallet: Pubkey,
    tier: u8,
    plan: u8,
    granted_free: bool,
) -> Result<()> {
    require_not_paused(config)?;
    let tier = validate_tier(tier)?;
    let plan = validate_plan(plan)?;
    require!(!external_user_id.is_empty(), ErrorCode::EmptyExternalUserId);
    require!(external_user_id.len() <= MAX_EXTERNAL_ID_LEN, ErrorCode::ExternalUserIdTooLong);
    require!(uuid_index.user_id == 0, ErrorCode::AlreadyRegistered);
    let user_id = config.user_count.checked_add(1).ok_or(ErrorCode::MathOverflow)?;
    config.user_count = user_id;
    *user = RadioUser {
        id: user_id,
        last_payment_timestamp: now()?,
        primary_wallet: wallet,
        active: true,
        is_free: granted_free || uuid_index.free_preapproved,
        plan,
        paid_cycles: 0,
        payment_token: config.payment_mint,
        tier,
        has_pending_change: false,
        pending_tier: Tier::Starter,
        pending_plan: Plan::Monthly,
        external_user_id,
    };
    uuid_index.user_id = user_id;
    uuid_index.free_preapproved = false;
    Ok(())
}

pub fn handle_radio_initialize(ctx: Context<RadioInitialize>, params: RadioInitParams) -> Result<()> {
    require!(
        params.keeper != Pubkey::default() && params.owner != Pubkey::default(),
        ErrorCode::InvalidAddress
    );
    let config = &mut ctx.accounts.config;
    config.owner = params.owner;
    config.keeper = params.keeper;
    config.payment_mint = ctx.accounts.payment_mint.key();
    set_receivers_checked(
        config,
        params.executive_wallet,
        params.development_wallet,
        params.executive_share_bps,
    )?;
    config.monthly_period = RADIO_DEFAULT_MONTHLY_PERIOD;
    config.annual_period = RADIO_DEFAULT_ANNUAL_PERIOD;
    config.user_count = 0;
    set_prices_checked(config, Tier::Starter, RADIO_DEFAULT_STARTER_MONTHLY, RADIO_DEFAULT_STARTER_ANNUAL)?;
    set_prices_checked(config, Tier::Pro, RADIO_DEFAULT_PRO_MONTHLY, RADIO_DEFAULT_PRO_ANNUAL)?;
    config.paused = false;
    config.bump = ctx.bumps.config;
    Ok(())
}

pub fn handle_radio_subscribe(
    ctx: Context<RadioSubscribe>,
    external_user_id_hash: [u8; 32],
    external_user_id: String,
    tier: u8,
    plan: u8,
) -> Result<()> {
    require_uuid_hash(&external_user_id, &external_user_id_hash)?;
    let accounts = ctx.accounts;
    let wallet = accounts.wallet.key();
    register_user(
        &mut accounts.config,
        &mut accounts.uuid_index,
        &mut accounts.user,
        external_user_id.clone(),
        wallet,
        tier,
        plan,
        false,
    )?;
    let user = &mut accounts.user;
    let mut amount = 0;
    if !user.is_free {
        amount = accounts.config.price(user.tier, user.plan);
        user.paid_cycles = 1;
        collect(&accounts.config, user, &accounts.payment, ctx.bumps.payment.delegate, amount, user.last_payment_timestamp)?;
    }
    emit!(RadioUserRegistered {
        user_id: user.id,
        wallet,
        external_user_id,
        amount,
        timestamp: user.last_payment_timestamp,
    });
    Ok(())
}

pub fn handle_radio_subscribe_free_for(
    ctx: Context<RadioSubscribeFreeFor>,
    external_user_id_hash: [u8; 32],
    external_user_id: String,
    wallet: Pubkey,
    tier: u8,
    plan: u8,
) -> Result<()> {
    require_uuid_hash(&external_user_id, &external_user_id_hash)?;
    require_keys_neq!(wallet, Pubkey::default(), ErrorCode::InvalidAddress);
    let accounts = ctx.accounts;
    register_user(
        &mut accounts.config,
        &mut accounts.uuid_index,
        &mut accounts.user,
        external_user_id.clone(),
        wallet,
        tier,
        plan,
        true,
    )?;
    emit!(RadioUserRegistered {
        user_id: accounts.user.id,
        wallet,
        external_user_id,
        amount: 0,
        timestamp: accounts.user.last_payment_timestamp,
    });
    Ok(())
}

pub fn handle_radio_change_subscription(ctx: Context<RadioUserCharge>, tier: u8, plan: u8) -> Result<()> {
    let accounts = ctx.accounts;
    let config = &accounts.config;
    require_not_paused(config)?;
    let new_tier = validate_tier(tier)?;
    let new_plan = validate_plan(plan)?;
    let user = &mut accounts.user;
    require!(user.active, ErrorCode::UserInactive);
    require!(
        new_tier != user.tier || new_plan != user.plan || user.has_pending_change,
        ErrorCode::NoChange
    );
    let tier_up = new_tier > user.tier;
    let plan_up = new_tier == user.tier && new_plan == Plan::Annual && user.plan == Plan::Monthly;
    if tier_up || plan_up {
        user.tier = new_tier;
        user.plan = new_plan;
        user.has_pending_change = false;
        if user.is_free {
            user.last_payment_timestamp = now()?;
        } else {
            charge_cycle(config, user, &accounts.payment, ctx.bumps.payment.delegate)?;
        }
        emit!(RadioSubscriptionChanged { user_id: user.id, tier, plan, deferred: false });
        return Ok(());
    }
    if new_tier == user.tier && new_plan == user.plan {
        user.has_pending_change = false;
    } else {
        user.has_pending_change = true;
        user.pending_tier = new_tier;
        user.pending_plan = new_plan;
    }
    emit!(RadioSubscriptionChanged { user_id: user.id, tier, plan, deferred: true });
    Ok(())
}

pub fn handle_radio_cancel(ctx: Context<RadioUserAction>) -> Result<()> {
    require!(ctx.accounts.user.active, ErrorCode::UserInactive);
    ctx.accounts.user.active = false;
    Ok(())
}

pub fn handle_radio_resume(ctx: Context<RadioUserAction>) -> Result<()> {
    require_not_paused(&ctx.accounts.config)?;
    require!(!ctx.accounts.user.active, ErrorCode::UserAlreadyActive);
    ctx.accounts.user.active = true;
    Ok(())
}

pub fn handle_radio_pay_self(ctx: Context<RadioUserCharge>) -> Result<()> {
    let accounts = ctx.accounts;
    let config = &accounts.config;
    require_not_paused(config)?;
    let user = &mut accounts.user;
    require!(user.active && !user.is_free, ErrorCode::UserInactive);
    require!(radio_payment_due(config, user, now()?)?.0, ErrorCode::NotDue);
    apply_pending_change(user);
    charge_cycle(config, user, &accounts.payment, ctx.bumps.payment.delegate)
}

pub fn handle_radio_process_payment(ctx: Context<RadioProcessPayment>) -> Result<()> {
    let accounts = ctx.accounts;
    let config = &accounts.config;
    let user = &mut accounts.user;
    let timestamp = now()?;
    let user_id = user.id;
    let wallet = user.primary_wallet;
    accounts
        .payment
        .require_parties(wallet, config.executive_wallet, config.development_wallet)?;
    let skip = |reason: SkipReason| {
        emit!(RadioPaymentSkipped { user_id, wallet, reason: reason as u8, timestamp });
        Ok(())
    };
    if !user.active {
        return skip(SkipReason::Inactive);
    }
    if user.is_free {
        return skip(SkipReason::FreeTier);
    }
    if !radio_payment_due(config, user, timestamp)?.0 {
        return skip(SkipReason::NotDue);
    }
    if config.paused {
        return skip(SkipReason::CircuitBreaker);
    }
    let amount = pending_amount(config, user);
    if accounts.payment.allowance() < amount {
        return skip(SkipReason::LowAllowance);
    }
    if accounts.payment.balance() < amount {
        return skip(SkipReason::LowBalance);
    }
    apply_pending_change(user);
    charge_cycle(config, user, &accounts.payment, ctx.bumps.payment.delegate)
}

pub fn handle_radio_set_prices(ctx: Context<RadioOwner>, tier: u8, monthly: u64, annual: u64) -> Result<()> {
    let tier = validate_tier(tier)?;
    set_prices_checked(&mut ctx.accounts.config, tier, monthly, annual)
}

pub fn handle_radio_set_periods(ctx: Context<RadioOwner>, monthly_period: i64, annual_period: i64) -> Result<()> {
    require!(monthly_period > 0 && annual_period > 0, ErrorCode::InvalidPeriod);
    ctx.accounts.config.monthly_period = monthly_period;
    ctx.accounts.config.annual_period = annual_period;
    Ok(())
}

pub fn handle_radio_set_receivers(
    ctx: Context<RadioOwner>,
    executive_wallet: Pubkey,
    development_wallet: Pubkey,
    executive_share_bps: u64,
) -> Result<()> {
    set_receivers_checked(&mut ctx.accounts.config, executive_wallet, development_wallet, executive_share_bps)
}

pub fn handle_radio_set_keeper(ctx: Context<RadioOwner>, keeper: Pubkey) -> Result<()> {
    require_keys_neq!(keeper, Pubkey::default(), ErrorCode::InvalidAddress);
    ctx.accounts.config.keeper = keeper;
    Ok(())
}

pub fn handle_radio_transfer_ownership(ctx: Context<RadioOwner>, new_owner: Pubkey) -> Result<()> {
    require_keys_neq!(new_owner, Pubkey::default(), ErrorCode::InvalidAddress);
    ctx.accounts.config.owner = new_owner;
    Ok(())
}

pub fn handle_radio_pause(ctx: Context<RadioOwner>) -> Result<()> {
    require_not_paused(&ctx.accounts.config)?;
    ctx.accounts.config.paused = true;
    Ok(())
}

pub fn handle_radio_unpause(ctx: Context<RadioOwner>) -> Result<()> {
    require!(ctx.accounts.config.paused, ErrorCode::NotPaused);
    ctx.accounts.config.paused = false;
    Ok(())
}

pub fn handle_radio_set_free_by_uuid(
    ctx: Context<RadioSetFreeByUuid>,
    _external_user_id_hash: [u8; 32],
    enabled: bool,
) -> Result<()> {
    let accounts = ctx.accounts;
    let registered_user_id = accounts.uuid_index.user_id;
    if registered_user_id == 0 {
        accounts.uuid_index.free_preapproved = enabled;
        return Ok(());
    }
    let user = accounts.user.as_mut().ok_or(ErrorCode::UserNotFound)?;
    require!(user.id == registered_user_id, ErrorCode::UserNotFound);
    user.is_free = enabled;
    Ok(())
}

pub fn handle_radio_set_user_free(ctx: Context<RadioSetUserFree>, enabled: bool) -> Result<()> {
    ctx.accounts.user.is_free = enabled;
    Ok(())
}
