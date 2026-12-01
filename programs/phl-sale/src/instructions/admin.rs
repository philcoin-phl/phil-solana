use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked,
};

use crate::{constants::*, error::SaleError, state::Config};

#[derive(Accounts)]
pub struct OwnerOnly<'info> {
    pub owner: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ SaleError::Unauthorized)]
    pub config: Account<'info, Config>,
}

#[derive(Accounts)]
pub struct WithdrawPhl<'info> {
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ SaleError::Unauthorized)]
    pub config: Account<'info, Config>,
    #[account(address = config.phl_mint, mint::token_program = token_program)]
    pub phl_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        associated_token::mint = phl_mint,
        associated_token::authority = config,
        associated_token::token_program = token_program
    )]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = phl_mint, token::token_program = token_program)]
    pub destination: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[derive(Accounts)]
pub struct RecoverToken<'info> {
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner @ SaleError::Unauthorized)]
    pub config: Account<'info, Config>,
    #[account(
        mint::token_program = token_program,
        constraint = mint.key() != config.phl_mint @ SaleError::CannotRecoverInventory
    )]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = config,
        token::token_program = token_program
    )]
    pub source: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::token_program = token_program)]
    pub destination: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

fn require_set(key: &Pubkey) -> Result<()> {
    require!(*key != Pubkey::default(), SaleError::ZeroAddress);
    Ok(())
}

pub fn handle_set_owner(ctx: Context<OwnerOnly>, new_owner: Pubkey) -> Result<()> {
    require_set(&new_owner)?;
    ctx.accounts.config.owner = new_owner;
    Ok(())
}

pub fn handle_set_quote_signer(ctx: Context<OwnerOnly>, new_signer: Pubkey) -> Result<()> {
    require_set(&new_signer)?;
    ctx.accounts.config.quote_signer = new_signer;
    Ok(())
}

pub fn handle_set_treasury(ctx: Context<OwnerOnly>, new_treasury: Pubkey) -> Result<()> {
    require_set(&new_treasury)?;
    ctx.accounts.config.treasury = new_treasury;
    Ok(())
}

pub fn handle_set_min_price_e18(ctx: Context<OwnerOnly>, new_min_price_e18: u128) -> Result<()> {
    require!(new_min_price_e18 > 0, SaleError::ZeroPrice);
    ctx.accounts.config.min_price_e18 = new_min_price_e18;
    Ok(())
}

pub fn handle_set_max_usdt_per_tx(ctx: Context<OwnerOnly>, new_max_usdt_per_tx: u64) -> Result<()> {
    ctx.accounts.config.max_usdt_per_tx = new_max_usdt_per_tx;
    Ok(())
}

pub fn handle_set_paused(ctx: Context<OwnerOnly>, paused: bool) -> Result<()> {
    ctx.accounts.config.paused = paused;
    Ok(())
}

fn transfer_from_config<'info>(
    token_program: &Interface<'info, TokenInterface>,
    config: &Account<'info, Config>,
    mint: &InterfaceAccount<'info, Mint>,
    source: &InterfaceAccount<'info, TokenAccount>,
    destination: &InterfaceAccount<'info, TokenAccount>,
    amount: u64,
) -> Result<()> {
    require!(amount > 0, SaleError::ZeroAmount);
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &[config.bump]];
    transfer_checked(
        CpiContext::new_with_signer(
            token_program.key(),
            TransferChecked {
                from: source.to_account_info(),
                mint: mint.to_account_info(),
                to: destination.to_account_info(),
                authority: config.to_account_info(),
            },
            &[config_seeds],
        ),
        amount,
        mint.decimals,
    )
}

pub fn handle_withdraw_phl(ctx: Context<WithdrawPhl>, amount: u64) -> Result<()> {
    let accounts = &ctx.accounts;
    transfer_from_config(
        &accounts.token_program,
        &accounts.config,
        &accounts.phl_mint,
        &accounts.phl_vault,
        &accounts.destination,
        amount,
    )
}

pub fn handle_recover_token(ctx: Context<RecoverToken>, amount: u64) -> Result<()> {
    let accounts = &ctx.accounts;
    transfer_from_config(
        &accounts.token_program,
        &accounts.config,
        &accounts.mint,
        &accounts.source,
        &accounts.destination,
        amount,
    )
}
