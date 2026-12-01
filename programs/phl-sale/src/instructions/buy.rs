use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked,
};
use solana_instructions_sysvar::ID as INSTRUCTIONS_SYSVAR_ID;

use crate::{
    constants::*,
    error::SaleError,
    quote::{quote_message, verify_preceding_ed25519},
    state::{Config, Purchased, UsedQuote},
};

#[derive(Accounts)]
#[instruction(usdt_amount: u64, price_e18: u128, deadline: i64, nonce: [u8; 32])]
pub struct Buy<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init,
        payer = buyer,
        space = 8 + UsedQuote::INIT_SPACE,
        seeds = [USED_QUOTE_SEED, nonce.as_ref()],
        bump
    )]
    pub used_quote: Account<'info, UsedQuote>,
    #[account(address = config.usdt_mint, mint::token_program = token_program)]
    pub usdt_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(address = config.phl_mint, mint::token_program = token_program)]
    pub phl_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        token::mint = usdt_mint,
        token::authority = buyer,
        token::token_program = token_program
    )]
    pub buyer_usdt: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = usdt_mint,
        token::authority = config.treasury,
        token::token_program = token_program
    )]
    pub treasury_usdt: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        associated_token::mint = phl_mint,
        associated_token::authority = config,
        associated_token::token_program = token_program
    )]
    pub phl_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = phl_mint,
        token::authority = buyer,
        token::token_program = token_program
    )]
    pub buyer_phl: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(address = INSTRUCTIONS_SYSVAR_ID)]
    pub instructions_sysvar: UncheckedAccount<'info>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_buy(
    ctx: Context<Buy>,
    usdt_amount: u64,
    price_e18: u128,
    deadline: i64,
    nonce: [u8; 32],
) -> Result<()> {
    let config = &ctx.accounts.config;
    require!(!config.paused, SaleError::Paused);
    require!(usdt_amount > 0, SaleError::ZeroAmount);
    require!(price_e18 > 0, SaleError::ZeroPrice);
    require!(price_e18 >= config.min_price_e18, SaleError::PriceBelowFloor);
    require!(
        config.max_usdt_per_tx == 0 || usdt_amount <= config.max_usdt_per_tx,
        SaleError::ExceedsMaxPerTx
    );
    require!(
        Clock::get()?.unix_timestamp <= deadline,
        SaleError::QuoteExpired
    );

    let buyer = ctx.accounts.buyer.key();
    let expected_message = quote_message(&buyer, usdt_amount, price_e18, deadline, &nonce);
    verify_preceding_ed25519(
        &ctx.accounts.instructions_sysvar.to_account_info(),
        &config.quote_signer,
        &expected_message,
    )?;

    let phl_out = (usdt_amount as u128)
        .checked_mul(config.scale)
        .ok_or(SaleError::MathOverflow)?
        .checked_div(price_e18)
        .ok_or(SaleError::MathOverflow)?;
    let phl_out = u64::try_from(phl_out).map_err(|_| SaleError::MathOverflow)?;
    require!(phl_out > 0, SaleError::PhlOutZero);
    require!(
        ctx.accounts.phl_vault.amount >= phl_out,
        SaleError::InsufficientInventory
    );

    ctx.accounts.used_quote.buyer = buyer;

    let token_program = ctx.accounts.token_program.key();
    transfer_checked(
        CpiContext::new(
            token_program,
            TransferChecked {
                from: ctx.accounts.buyer_usdt.to_account_info(),
                mint: ctx.accounts.usdt_mint.to_account_info(),
                to: ctx.accounts.treasury_usdt.to_account_info(),
                authority: ctx.accounts.buyer.to_account_info(),
            },
        ),
        usdt_amount,
        ctx.accounts.usdt_mint.decimals,
    )?;

    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &[config.bump]];
    transfer_checked(
        CpiContext::new_with_signer(
            token_program,
            TransferChecked {
                from: ctx.accounts.phl_vault.to_account_info(),
                mint: ctx.accounts.phl_mint.to_account_info(),
                to: ctx.accounts.buyer_phl.to_account_info(),
                authority: ctx.accounts.config.to_account_info(),
            },
            &[config_seeds],
        ),
        phl_out,
        ctx.accounts.phl_mint.decimals,
    )?;

    emit!(Purchased {
        buyer,
        usdt_amount,
        price_e18,
        phl_out,
        nonce,
    });
    Ok(())
}
