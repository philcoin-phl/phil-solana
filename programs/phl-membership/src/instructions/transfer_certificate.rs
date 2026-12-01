use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_2022::{self, Burn, MintTo, Token2022},
    token_interface::{Mint, TokenAccount},
};

use crate::{constants::*, error::MembershipError, state::*};

#[derive(Accounts)]
pub struct TransferCertificate<'info> {
    #[account(mut)]
    pub holder: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,
    #[account(
        mut,
        has_one = holder @ MembershipError::Unauthorized,
        seeds = [CERTIFICATE_SEED, &certificate.membership_id.to_le_bytes()],
        bump = certificate.bump
    )]
    pub certificate: Account<'info, Certificate>,
    #[account(mut, address = certificate.mint @ MembershipError::AccountMismatch)]
    pub certificate_mint: InterfaceAccount<'info, Mint>,
    #[account(
        mut,
        associated_token::mint = certificate_mint,
        associated_token::authority = holder,
        associated_token::token_program = certificate_token_program
    )]
    pub holder_token: InterfaceAccount<'info, TokenAccount>,
    pub recipient: SystemAccount<'info>,
    #[account(
        init_if_needed,
        payer = holder,
        associated_token::mint = certificate_mint,
        associated_token::authority = recipient,
        associated_token::token_program = certificate_token_program
    )]
    pub recipient_token: InterfaceAccount<'info, TokenAccount>,
    pub certificate_token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_transfer_certificate(ctx: Context<TransferCertificate>) -> Result<()> {
    let accounts = ctx.accounts;
    require!(
        Clock::get()?.unix_timestamp >= accounts.certificate.transfer_unlock_time,
        MembershipError::TransferLocked
    );
    require_keys_neq!(
        accounts.recipient.key(),
        accounts.holder.key(),
        MembershipError::AccountMismatch
    );
    token_2022::burn(
        CpiContext::new(
            token_2022::ID,
            Burn {
                mint: accounts.certificate_mint.to_account_info(),
                from: accounts.holder_token.to_account_info(),
                authority: accounts.holder.to_account_info(),
            },
        ),
        1,
    )?;
    let config_bump = [accounts.config.bump];
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &config_bump];
    token_2022::mint_to(
        CpiContext::new_with_signer(
            token_2022::ID,
            MintTo {
                mint: accounts.certificate_mint.to_account_info(),
                to: accounts.recipient_token.to_account_info(),
                authority: accounts.config.to_account_info(),
            },
            &[config_seeds],
        ),
        1,
    )?;
    accounts.certificate.holder = accounts.recipient.key();
    Ok(())
}
