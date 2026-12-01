use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    constants::{CONFIG_SEED, MAX_CLAIM_WHOLE_TOKENS, VAULT_SEED},
    error::RewardsError,
    state::{Config, InitializeParams},
};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        init,
        payer = payer,
        space = 8 + Config::INIT_SPACE,
        seeds = [CONFIG_SEED],
        bump
    )]
    pub config: Box<Account<'info, Config>>,
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        init,
        payer = payer,
        seeds = [VAULT_SEED],
        bump,
        token::mint = mint,
        token::authority = config,
        token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize(ctx: Context<Initialize>, params: InitializeParams) -> Result<()> {
    require_keys_neq!(params.manager, Pubkey::default(), RewardsError::InvalidManager);
    require_keys_neq!(params.fee_receiver, Pubkey::default(), RewardsError::InvalidFeeReceiver);
    require!(params.claim_delay >= 0, RewardsError::InvalidClaimDelay);

    let max_claim_amount = 10u64
        .checked_pow(u32::from(ctx.accounts.mint.decimals))
        .and_then(|unit| unit.checked_mul(MAX_CLAIM_WHOLE_TOKENS))
        .ok_or(RewardsError::MathOverflow)?;

    let config = &mut ctx.accounts.config;
    config.manager = params.manager;
    config.fee_receiver = params.fee_receiver;
    config.mint = ctx.accounts.mint.key();
    config.user_share_bps = params.user_share_bps;
    config.charity_share_bps = params.charity_share_bps;
    config.development_share_bps = params.development_share_bps;
    config.claim_delay = params.claim_delay;
    config.max_claim_amount = max_claim_amount;
    config.claim_count = 0;
    config.bump = ctx.bumps.config;
    config.vault_bump = ctx.bumps.vault;
    config.validate_shares()
}
