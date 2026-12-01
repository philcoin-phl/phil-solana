use anchor_lang::prelude::*;
use anchor_lang::solana_program::program_option::COption;
use anchor_spl::token_interface::{self, Mint, TokenAccount, TokenInterface, TransferChecked};

use crate::{constants::DELEGATE_SEED, error::ErrorCode};

#[derive(Accounts)]
pub struct PaymentAccounts<'info> {
    #[account(mint::token_program = token_program)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = mint, token::token_program = token_program)]
    pub source: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::token_program = token_program)]
    pub executive_destination: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::token_program = token_program)]
    pub development_destination: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(seeds = [DELEGATE_SEED], bump)]
    pub delegate: SystemAccount<'info>,
    pub token_program: Interface<'info, TokenInterface>,
}

impl<'info> PaymentAccounts<'info> {
    pub fn require_parties(
        &self,
        payer_wallet: Pubkey,
        executive_wallet: Pubkey,
        development_wallet: Pubkey,
    ) -> Result<()> {
        require_keys_eq!(self.source.owner, payer_wallet, ErrorCode::InvalidWallet);
        require_keys_eq!(
            self.executive_destination.owner,
            executive_wallet,
            ErrorCode::WrongReceiver
        );
        require_keys_eq!(
            self.development_destination.owner,
            development_wallet,
            ErrorCode::WrongReceiver
        );
        Ok(())
    }

    pub fn allowance(&self) -> u64 {
        if self.source.delegate == COption::Some(self.delegate.key()) {
            self.source.delegated_amount
        } else {
            0
        }
    }

    pub fn balance(&self) -> u64 {
        self.source.amount
    }

    pub fn pull(&self, delegate_bump: u8, executive_amount: u64, development_amount: u64) -> Result<()> {
        self.pull_to(&self.executive_destination, executive_amount, delegate_bump)?;
        self.pull_to(&self.development_destination, development_amount, delegate_bump)
    }

    fn pull_to(
        &self,
        destination: &InterfaceAccount<'info, TokenAccount>,
        amount: u64,
        delegate_bump: u8,
    ) -> Result<()> {
        if amount == 0 {
            return Ok(());
        }
        let bump_seed = [delegate_bump];
        let signer_seeds: &[&[&[u8]]] = &[&[DELEGATE_SEED, &bump_seed]];
        token_interface::transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.key(),
                TransferChecked {
                    from: self.source.to_account_info(),
                    mint: self.mint.to_account_info(),
                    to: destination.to_account_info(),
                    authority: self.delegate.to_account_info(),
                },
                signer_seeds,
            ),
            amount,
            self.mint.decimals,
        )
    }
}

pub fn mul_div(value: u64, numerator: u64, denominator: u64) -> Result<u64> {
    require!(denominator > 0, ErrorCode::MathOverflow);
    let result = (value as u128)
        .checked_mul(numerator as u128)
        .ok_or(ErrorCode::MathOverflow)?
        / denominator as u128;
    u64::try_from(result).map_err(|_| error!(ErrorCode::MathOverflow))
}

pub fn now() -> Result<i64> {
    Ok(Clock::get()?.unix_timestamp)
}
