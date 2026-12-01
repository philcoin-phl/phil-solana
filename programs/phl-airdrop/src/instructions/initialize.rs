use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::{constants::CONFIG_SEED, error::AirdropError, state::Config};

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
    pub config: Account<'info, Config>,
    pub mint: InterfaceAccount<'info, Mint>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize(ctx: Context<Initialize>, admin: Pubkey) -> Result<()> {
    require_keys_neq!(admin, Pubkey::default(), AirdropError::InvalidAdmin);
    let config = &mut ctx.accounts.config;
    config.admin = admin;
    config.mint = ctx.accounts.mint.key();
    config.campaign_count = 0;
    config.bump = ctx.bumps.config;
    Ok(())
}
