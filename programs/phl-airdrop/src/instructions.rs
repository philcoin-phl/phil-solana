pub mod add_to_whitelist;
pub mod approve_campaign;
pub mod claim;
pub mod delete_campaign;
pub mod initialize;
pub mod propose_campaign;
pub mod set_campaign_paused;
pub mod update_admin;
pub mod update_campaign_end_date;

pub use add_to_whitelist::*;
pub use approve_campaign::*;
pub use claim::*;
pub use delete_campaign::*;
pub use initialize::*;
pub use propose_campaign::*;
pub use set_campaign_paused::*;
pub use update_admin::*;
pub use update_campaign_end_date::*;

use anchor_lang::prelude::*;
use anchor_spl::token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked};

use crate::{constants::CAMPAIGN_SEED, state::Campaign};

pub fn transfer_from_vault<'info>(
    campaign: &Account<'info, Campaign>,
    vault: &InterfaceAccount<'info, TokenAccount>,
    mint: &InterfaceAccount<'info, Mint>,
    destination: &InterfaceAccount<'info, TokenAccount>,
    token_program: &Interface<'info, TokenInterface>,
    amount: u64,
) -> Result<()> {
    let id_bytes = campaign.id.to_le_bytes();
    let signer_seeds: &[&[&[u8]]] = &[&[CAMPAIGN_SEED, &id_bytes, &[campaign.bump]]];
    let accounts = TransferChecked {
        from: vault.to_account_info(),
        mint: mint.to_account_info(),
        to: destination.to_account_info(),
        authority: campaign.to_account_info(),
    };
    transfer_checked(
        CpiContext::new_with_signer(token_program.key(), accounts, signer_seeds),
        amount,
        mint.decimals,
    )
}

pub fn require_admin_or_owner(admin: Pubkey, campaign: &Campaign, signer: Pubkey) -> Result<()> {
    require!(
        signer == admin || signer == campaign.owner,
        crate::error::AirdropError::Unauthorized
    );
    Ok(())
}
