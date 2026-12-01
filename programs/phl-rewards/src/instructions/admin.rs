use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    constants::{CONFIG_SEED, VAULT_SEED},
    error::RewardsError,
    instructions::VaultTransfer,
    state::{Config, UpdateConfigParams},
};

#[derive(Accounts)]
pub struct ManagerOnly<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = manager @ RewardsError::UnauthorizedSender)]
    pub config: Box<Account<'info, Config>>,
    pub manager: Signer<'info>,
}

pub fn handle_update_config(ctx: Context<ManagerOnly>, params: UpdateConfigParams) -> Result<()> {
    let config = &mut ctx.accounts.config;
    if let Some(manager) = params.manager {
        require_keys_neq!(manager, Pubkey::default(), RewardsError::InvalidManager);
        config.manager = manager;
    }
    if let Some(fee_receiver) = params.fee_receiver {
        require_keys_neq!(fee_receiver, Pubkey::default(), RewardsError::InvalidFeeReceiver);
        config.fee_receiver = fee_receiver;
    }
    if let Some(claim_delay) = params.claim_delay {
        require!(claim_delay >= 0, RewardsError::InvalidClaimDelay);
        config.claim_delay = claim_delay;
    }
    config.user_share_bps = params.user_share_bps.unwrap_or(config.user_share_bps);
    config.charity_share_bps = params.charity_share_bps.unwrap_or(config.charity_share_bps);
    config.development_share_bps = params.development_share_bps.unwrap_or(config.development_share_bps);
    config.validate_shares()
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = manager @ RewardsError::UnauthorizedSender)]
    pub config: Box<Account<'info, Config>>,
    pub manager: Signer<'info>,
    #[account(address = config.mint)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, seeds = [VAULT_SEED], bump = config.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::token_program = token_program)]
    pub destination: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
    require!(amount > 0, RewardsError::InvalidAmount);
    VaultTransfer {
        config: &ctx.accounts.config,
        mint: &ctx.accounts.mint,
        vault: &ctx.accounts.vault,
        token_program: &ctx.accounts.token_program,
    }
    .send(ctx.accounts.destination.to_account_info(), amount)
}
