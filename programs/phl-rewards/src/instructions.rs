pub mod admin;
pub mod initialize;
pub mod payout;
pub mod request;

pub use admin::*;
pub use initialize::*;
pub use payout::*;
pub use request::*;

use anchor_lang::prelude::*;
use anchor_spl::token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked};

use crate::{
    constants::{BASIS_POINTS_TOTAL, CONFIG_SEED},
    error::RewardsError,
    state::{CharityShare, ClaimExecuted, Config},
};

pub struct VaultTransfer<'a, 'info> {
    pub config: &'a Account<'info, Config>,
    pub mint: &'a InterfaceAccount<'info, Mint>,
    pub vault: &'a InterfaceAccount<'info, TokenAccount>,
    pub token_program: &'a Interface<'info, TokenInterface>,
}

impl<'a, 'info> VaultTransfer<'a, 'info> {
    pub fn send(&self, destination: AccountInfo<'info>, amount: u64) -> Result<()> {
        let signer_seeds: &[&[&[u8]]] = &[&[CONFIG_SEED, &[self.config.bump]]];
        let accounts = TransferChecked {
            from: self.vault.to_account_info(),
            mint: self.mint.to_account_info(),
            to: destination,
            authority: self.config.to_account_info(),
        };
        transfer_checked(
            CpiContext::new_with_signer(self.token_program.key(), accounts, signer_seeds),
            amount,
            self.mint.decimals,
        )
    }
}

pub struct ClaimPayout<'a, 'info> {
    pub vault_transfer: VaultTransfer<'a, 'info>,
    pub user_token_account: AccountInfo<'info>,
    pub fee_receiver_token_account: AccountInfo<'info>,
    pub charity_token_accounts: &'a [AccountInfo<'info>],
}

fn share_of(amount: u64, share_bps: u16, total_bps: u16) -> Result<u64> {
    let scaled = u128::from(amount)
        .checked_mul(u128::from(share_bps))
        .ok_or(RewardsError::MathOverflow)?
        / u128::from(total_bps);
    u64::try_from(scaled).map_err(|_| RewardsError::MathOverflow.into())
}

fn require_charity_token_account(
    candidate: &AccountInfo,
    charity: &CharityShare,
    mint: Pubkey,
    token_program: Pubkey,
) -> Result<()> {
    require_keys_eq!(*candidate.owner, token_program, RewardsError::InvalidCharityAccount);
    let token_account = TokenAccount::try_deserialize(&mut &candidate.try_borrow_data()?[..])?;
    require_keys_eq!(token_account.mint, mint, RewardsError::InvalidCharityAccount);
    require_keys_eq!(token_account.owner, charity.receiver, RewardsError::InvalidCharityAccount);
    Ok(())
}

pub fn execute_payout(
    payout: ClaimPayout,
    claim_id: u64,
    user: Pubkey,
    amount: u64,
    charities: &[CharityShare],
) -> Result<()> {
    require!(
        payout.charity_token_accounts.len() >= charities.len(),
        RewardsError::MissingCharityAccount
    );
    let config = payout.vault_transfer.config;
    let user_amount = share_of(amount, config.user_share_bps, BASIS_POINTS_TOTAL)?;
    let development_amount = share_of(amount, config.development_share_bps, BASIS_POINTS_TOTAL)?;
    let charity_budget = share_of(amount, config.charity_share_bps, BASIS_POINTS_TOTAL)?;

    payout.vault_transfer.send(payout.user_token_account.clone(), user_amount)?;
    payout
        .vault_transfer
        .send(payout.fee_receiver_token_account.clone(), development_amount)?;

    let mut charity_amounts = Vec::with_capacity(charities.len());
    for (charity, token_account) in charities.iter().zip(payout.charity_token_accounts) {
        require_charity_token_account(
            token_account,
            charity,
            config.mint,
            payout.vault_transfer.token_program.key(),
        )?;
        let charity_amount = share_of(charity_budget, charity.share_bps, config.charity_share_bps)?;
        payout.vault_transfer.send(token_account.clone(), charity_amount)?;
        charity_amounts.push(charity_amount);
    }

    emit!(ClaimExecuted {
        id: claim_id,
        user,
        amount,
        user_amount,
        development_amount,
        charities: charities.iter().map(|charity| charity.receiver).collect(),
        charity_amounts,
    });
    Ok(())
}
