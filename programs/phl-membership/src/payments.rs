use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked,
};

use crate::{constants::*, error::MembershipError, state::*};

pub struct Quote {
    pub payment_amount: u64,
    pub fee_amount: u64,
    pub total: u64,
}

#[derive(Default)]
pub struct Referral {
    pub referrer_l1: Pubkey,
    pub referrer_l2: Pubkey,
    pub l1_amount: u64,
    pub l2_amount: u64,
}

#[derive(Accounts)]
pub struct ReferralAccounts<'info> {
    pub referrer_l1_member: Option<Box<Account<'info, Member>>>,
    pub referrer_l1_membership: Option<Box<Account<'info, Membership>>>,
    pub referrer_l2_member: Option<Box<Account<'info, Member>>>,
    pub referrer_l2_membership: Option<Box<Account<'info, Membership>>>,
}

#[derive(Accounts)]
pub struct PayoutAccounts<'info> {
    #[account(mut)]
    pub treasury_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut)]
    pub referrer_l1_token: Option<Box<InterfaceAccount<'info, TokenAccount>>>,
    #[account(mut)]
    pub referrer_l2_token: Option<Box<InterfaceAccount<'info, TokenAccount>>>,
    #[account(mut)]
    pub fee_token: Option<Box<InterfaceAccount<'info, TokenAccount>>>,
}

pub fn token_amount_for_usd(usd_value: u64, token: &PaymentToken, now: i64) -> Result<u64> {
    let mut amount = u128::from(usd_value);
    if token.price_usd_e8 != 0 {
        require!(
            now.saturating_sub(token.price_updated_at) <= MAX_PRICE_AGE_SECONDS,
            MembershipError::StalePrice
        );
        amount = amount
            .checked_mul(10u128.pow(PRICE_DECIMALS))
            .ok_or(MembershipError::MathOverflow)?
            / u128::from(token.price_usd_e8);
    }
    let decimals = u32::from(token.decimals);
    let scaled = if decimals >= USD_DECIMALS {
        10u128
            .checked_pow(decimals - USD_DECIMALS)
            .and_then(|factor| amount.checked_mul(factor))
            .ok_or(MembershipError::MathOverflow)?
    } else {
        amount / 10u128.pow(USD_DECIMALS - decimals)
    };
    u64::try_from(scaled).map_err(|_| MembershipError::MathOverflow.into())
}

pub fn quote(
    config: &Config,
    token: &PaymentToken,
    usd_value: u64,
    max_payment: u64,
    now: i64,
) -> Result<Quote> {
    require!(token.is_active, MembershipError::InactivePaymentToken);
    let payment_amount = token_amount_for_usd(usd_value, token, now)?;
    let fee_amount = if config.process_fee_usd == 0 || config.fee_recipient == Pubkey::default() {
        0
    } else {
        token_amount_for_usd(config.process_fee_usd, token, now)?
    };
    let total = payment_amount
        .checked_add(fee_amount)
        .ok_or(MembershipError::MathOverflow)?;
    require!(total <= max_payment, MembershipError::PaymentExceedsMax);
    Ok(Quote {
        payment_amount,
        fee_amount,
        total,
    })
}

fn basis_points(amount: u64, bps: u128) -> Result<u64> {
    let share = u128::from(amount)
        .checked_mul(bps)
        .ok_or(MembershipError::MathOverflow)?
        / BPS_DENOMINATOR;
    u64::try_from(share).map_err(|_| MembershipError::MathOverflow.into())
}

fn is_eligible_referrer(
    config: &Config,
    wallet: &Pubkey,
    member: &Member,
    membership: Option<&Account<Membership>>,
    now: i64,
) -> Result<bool> {
    require_keys_eq!(member.wallet, *wallet, MembershipError::InvalidReferrerAccounts);
    if member.active_membership == 0 {
        return Ok(false);
    }
    let membership = membership.ok_or(MembershipError::InvalidReferrerAccounts)?;
    require!(
        membership.id == member.active_membership,
        MembershipError::InvalidReferrerAccounts
    );
    Ok(membership.tier >= MIN_REFERRER_TIER
        && membership.status == MembershipStatus::Minted
        && !config.is_expired(membership, now)?)
}

pub fn resolve_referral(
    config: &Config,
    buyer: &Pubkey,
    buyer_member: &mut Member,
    proposed_referrer: Option<Pubkey>,
    accounts: &ReferralAccounts,
    payment_amount: u64,
    now: i64,
) -> Result<Referral> {
    let l1_member = accounts.referrer_l1_member.as_deref();
    let l1_membership = accounts.referrer_l1_membership.as_deref();

    if let (Some(proposed), Some(candidate)) = (proposed_referrer, l1_member) {
        let can_assign = buyer_member.referrer == Pubkey::default()
            && proposed != Pubkey::default()
            && proposed != *buyer;
        if can_assign && is_eligible_referrer(config, &proposed, candidate, l1_membership, now)? {
            buyer_member.referrer = proposed;
        }
    }

    let mut referral = Referral {
        referrer_l1: buyer_member.referrer,
        ..Referral::default()
    };
    if referral.referrer_l1 == Pubkey::default() {
        return Ok(referral);
    }
    let l1_member = l1_member.ok_or(MembershipError::InvalidReferrerAccounts)?;
    if !is_eligible_referrer(config, &referral.referrer_l1, l1_member, l1_membership, now)? {
        return Ok(referral);
    }
    referral.l1_amount = basis_points(payment_amount, REFERRAL_L1_BPS)?;
    referral.referrer_l2 = l1_member.referrer;
    if referral.referrer_l2 == Pubkey::default() || referral.referrer_l2 == *buyer {
        return Ok(referral);
    }
    let l2_member = accounts
        .referrer_l2_member
        .as_deref()
        .ok_or(MembershipError::InvalidReferrerAccounts)?;
    let l2_membership = accounts.referrer_l2_membership.as_deref();
    if is_eligible_referrer(config, &referral.referrer_l2, l2_member, l2_membership, now)? {
        referral.l2_amount = basis_points(payment_amount, REFERRAL_L2_BPS)?;
    }
    Ok(referral)
}

pub struct PaymentSource<'a, 'info> {
    pub token_program: &'a Interface<'info, TokenInterface>,
    pub mint: &'a InterfaceAccount<'info, Mint>,
    pub from: AccountInfo<'info>,
    pub authority: AccountInfo<'info>,
    pub signer_seeds: &'a [&'a [&'a [u8]]],
}

impl<'info> PaymentSource<'_, 'info> {
    pub fn send(&self, to: &InterfaceAccount<'info, TokenAccount>, amount: u64) -> Result<()> {
        if amount == 0 {
            return Ok(());
        }
        transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.key(),
                TransferChecked {
                    from: self.from.clone(),
                    mint: self.mint.to_account_info(),
                    to: to.to_account_info(),
                    authority: self.authority.clone(),
                },
                self.signer_seeds,
            ),
            amount,
            self.mint.decimals,
        )
    }
}

fn payout_account<'a, 'info>(
    account: Option<&'a InterfaceAccount<'info, TokenAccount>>,
    mint: &Pubkey,
    owner: &Pubkey,
) -> Result<&'a InterfaceAccount<'info, TokenAccount>> {
    let account = account.ok_or(MembershipError::InvalidPayoutAccount)?;
    require!(
        account.mint == *mint && account.owner == *owner,
        MembershipError::InvalidPayoutAccount
    );
    Ok(account)
}

pub fn distribute<'info>(
    source: &PaymentSource<'_, 'info>,
    config: &Config,
    payouts: &PayoutAccounts<'info>,
    referral: &Referral,
    payment_amount: u64,
    fee_amount: u64,
) -> Result<()> {
    let mint = source.mint.key();
    let treasury_amount = payment_amount
        .checked_sub(referral.l1_amount)
        .and_then(|rest| rest.checked_sub(referral.l2_amount))
        .ok_or(MembershipError::MathOverflow)?;
    source.send(
        payout_account(Some(&payouts.treasury_token), &mint, &config.treasury)?,
        treasury_amount,
    )?;
    if referral.l1_amount > 0 {
        let to = payout_account(payouts.referrer_l1_token.as_deref(), &mint, &referral.referrer_l1)?;
        source.send(to, referral.l1_amount)?;
    }
    if referral.l2_amount > 0 {
        let to = payout_account(payouts.referrer_l2_token.as_deref(), &mint, &referral.referrer_l2)?;
        source.send(to, referral.l2_amount)?;
    }
    if fee_amount > 0 && config.fee_recipient != Pubkey::default() {
        let to = payout_account(payouts.fee_token.as_deref(), &mint, &config.fee_recipient)?;
        source.send(to, fee_amount)?;
    }
    Ok(())
}

pub fn open_membership(
    config: &mut Config,
    membership: &mut Membership,
    membership_bump: u8,
    buyer: Pubkey,
    payment_mint: Pubkey,
    tier: u8,
    usd_value: u64,
    quote: &Quote,
    referral: &Referral,
    escrowed: bool,
    now: i64,
) -> Result<u64> {
    let id = config.next_membership_id;
    config.next_membership_id = id.checked_add(1).ok_or(MembershipError::MathOverflow)?;
    *membership = Membership {
        id,
        buyer,
        payment_mint,
        referrer_l1: referral.referrer_l1,
        referrer_l2: referral.referrer_l2,
        amount_paid: quote.total,
        usd_value,
        referral_l1_paid: referral.l1_amount,
        referral_l2_paid: referral.l2_amount,
        escrowed_amount: if escrowed { quote.total } else { 0 },
        fee_amount: quote.fee_amount,
        certificate_mint: Pubkey::default(),
        timestamp: now,
        tier,
        status: if escrowed {
            MembershipStatus::Pending
        } else {
            MembershipStatus::Minted
        },
        bump: membership_bump,
    };
    Ok(id)
}

pub fn release_escrow<'info>(
    source: &PaymentSource<'_, 'info>,
    config: &Config,
    payouts: &PayoutAccounts<'info>,
    membership: &mut Membership,
    payment_token: &mut PaymentToken,
) -> Result<()> {
    let escrowed = membership.escrowed_amount;
    if escrowed == 0 {
        return Ok(());
    }
    payment_token.total_escrowed = payment_token
        .total_escrowed
        .checked_sub(escrowed)
        .ok_or(MembershipError::MathOverflow)?;
    membership.escrowed_amount = 0;
    let payment_amount = escrowed
        .checked_sub(membership.fee_amount)
        .ok_or(MembershipError::MathOverflow)?;
    let referral = Referral {
        referrer_l1: membership.referrer_l1,
        referrer_l2: membership.referrer_l2,
        l1_amount: membership.referral_l1_paid,
        l2_amount: membership.referral_l2_paid,
    };
    distribute(source, config, payouts, &referral, payment_amount, membership.fee_amount)
}
