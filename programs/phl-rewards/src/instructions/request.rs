use anchor_lang::prelude::*;

use crate::{
    constants::{CLAIM_SEED, CONFIG_SEED},
    error::RewardsError,
    state::{CharityShare, ClaimCanceled, ClaimRequest, ClaimRequested, ClaimStatus, Config},
};

#[derive(Accounts)]
#[instruction(claim_id: u64)]
pub struct RequestClaim<'info> {
    #[account(mut)]
    pub manager: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = manager @ RewardsError::UnauthorizedSender)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init,
        payer = manager,
        space = 8 + ClaimRequest::INIT_SPACE,
        seeds = [CLAIM_SEED, &claim_id.to_le_bytes()],
        bump
    )]
    pub claim_request: Box<Account<'info, ClaimRequest>>,
    pub system_program: Program<'info, System>,
}

pub fn handle_request_claim(
    ctx: Context<RequestClaim>,
    claim_id: u64,
    user: Pubkey,
    amount: u64,
    charities: Vec<CharityShare>,
    custom_delay: Option<i64>,
) -> Result<()> {
    let config = &mut ctx.accounts.config;
    config.validate_request(amount, &charities)?;
    require!(claim_id == config.next_claim_id()?, RewardsError::InvalidClaimId);

    let delay = custom_delay.unwrap_or(config.claim_delay);
    require!(delay >= 0, RewardsError::InvalidClaimDelay);
    let claim_time = Clock::get()?
        .unix_timestamp
        .checked_add(delay)
        .ok_or(RewardsError::MathOverflow)?;

    let claim_request = &mut ctx.accounts.claim_request;
    claim_request.user = user;
    claim_request.id = claim_id;
    claim_request.amount = amount;
    claim_request.claim_time = claim_time;
    claim_request.status = ClaimStatus::Pending;
    claim_request.bump = ctx.bumps.claim_request;
    claim_request.charities = charities;

    emit!(ClaimRequested { user, id: claim_id, amount, claim_time });
    Ok(())
}

#[derive(Accounts)]
pub struct CancelClaim<'info> {
    pub manager: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = manager @ RewardsError::UnauthorizedSender)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [CLAIM_SEED, &claim_request.id.to_le_bytes()], bump = claim_request.bump)]
    pub claim_request: Box<Account<'info, ClaimRequest>>,
}

pub fn handle_cancel_claim(ctx: Context<CancelClaim>) -> Result<()> {
    let claim_request = &mut ctx.accounts.claim_request;
    require!(claim_request.status == ClaimStatus::Pending, RewardsError::RequestShouldBePending);
    claim_request.status = ClaimStatus::Rejected;
    emit!(ClaimCanceled { id: claim_request.id });
    Ok(())
}
