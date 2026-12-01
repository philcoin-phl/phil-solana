use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{constants::*, error::SaleError, state::Config};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitializeParams {
    pub owner: Pubkey,
    pub quote_signer: Pubkey,
    pub treasury: Pubkey,
    pub min_price_e18: u128,
    pub max_usdt_per_tx: u64,
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(init, payer = payer, space = 8 + Config::INIT_SPACE, seeds = [CONFIG_SEED], bump)]
    pub config: Account<'info, Config>,
    #[account(mint::token_program = token_program)]
    pub usdt_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mint::token_program = token_program)]
    pub phl_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        init,
        payer = payer,
        associated_token::mint = phl_mint,
        associated_token::authority = config,
        associated_token::token_program = token_program
    )]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize(ctx: Context<Initialize>, params: InitializeParams) -> Result<()> {
    let unset = Pubkey::default();
    require!(
        params.owner != unset && params.quote_signer != unset && params.treasury != unset,
        SaleError::ZeroAddress
    );
    require!(params.min_price_e18 > 0, SaleError::ZeroPrice);

    let scale_exponent = (ctx.accounts.phl_mint.decimals as u32 + PRICE_DECIMALS as u32)
        .checked_sub(ctx.accounts.usdt_mint.decimals as u32)
        .ok_or(SaleError::UnsupportedDecimals)?;
    let scale = 10u128
        .checked_pow(scale_exponent)
        .ok_or(SaleError::UnsupportedDecimals)?;

    ctx.accounts.config.set_inner(Config {
        owner: params.owner,
        quote_signer: params.quote_signer,
        treasury: params.treasury,
        usdt_mint: ctx.accounts.usdt_mint.key(),
        phl_mint: ctx.accounts.phl_mint.key(),
        min_price_e18: params.min_price_e18,
        max_usdt_per_tx: params.max_usdt_per_tx,
        scale,
        paused: false,
        bump: ctx.bumps.config,
    });
    Ok(())
}
