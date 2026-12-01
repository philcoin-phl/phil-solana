use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    constants::{CLAIM_SEED, CONFIG_SEED, VAULT_SEED},
    error::RewardsError,
    instructions::{execute_payout, ClaimPayout, VaultTransfer},
    state::{CharityShare, ClaimRequest, ClaimRequested, ClaimStatus, Config},
};

#[derive(Accounts)]
pub struct ExecuteClaim<'info> {
    pub caller: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [CLAIM_SEED, &claim_request.id.to_le_bytes()], bump = claim_request.bump)]
    pub claim_request: Box<Account<'info, ClaimRequest>>,
    #[account(address = config.mint)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, seeds = [VAULT_SEED], bump = config.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = claim_request.user,
        token::token_program = token_program
    )]
    pub user_token_account: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = config.fee_receiver,
        token::token_program = token_program
    )]
    pub fee_receiver_token_account: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_claim<'info>(ctx: Context<'info, ExecuteClaim<'info>>, skip_delay: bool) -> Result<()> {
    let accounts = &ctx.accounts;
    if skip_delay {
        require_keys_eq!(accounts.caller.key(), accounts.config.manager, RewardsError::UnauthorizedSender);
    }
    let claim_request = &accounts.claim_request;
    require!(claim_request.status == ClaimStatus::Pending, RewardsError::RequestShouldBePending);
    require!(
        skip_delay || claim_request.claim_time <= Clock::get()?.unix_timestamp,
        RewardsError::RequestIsNotClaimableYet
    );

    execute_payout(
        ClaimPayout {
            vault_transfer: VaultTransfer {
                config: &accounts.config,
                mint: &accounts.mint,
                vault: &accounts.vault,
                token_program: &accounts.token_program,
            },
            user_token_account: accounts.user_token_account.to_account_info(),
            fee_receiver_token_account: accounts.fee_receiver_token_account.to_account_info(),
            charity_token_accounts: ctx.remaining_accounts,
        },
        claim_request.id,
        claim_request.user,
        claim_request.amount,
        &claim_request.charities,
    )?;

    ctx.accounts.claim_request.status = ClaimStatus::Claimed;
    Ok(())
}

#[derive(Accounts)]
#[instruction(user: Pubkey)]
pub struct CreateTicketAndClaim<'info> {
    pub manager: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = manager @ RewardsError::UnauthorizedSender)]
    pub config: Box<Account<'info, Config>>,
    #[account(address = config.mint)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, seeds = [VAULT_SEED], bump = config.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = user,
        token::token_program = token_program
    )]
    pub user_token_account: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = config.fee_receiver,
        token::token_program = token_program
    )]
    pub fee_receiver_token_account: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_create_ticket_and_claim<'info>(
    ctx: Context<'info, CreateTicketAndClaim<'info>>,
    user: Pubkey,
    amount: u64,
    charities: Vec<CharityShare>,
) -> Result<()> {
    ctx.accounts.config.validate_request(amount, &charities)?;
    let claim_id = ctx.accounts.config.next_claim_id()?;
    let now = Clock::get()?.unix_timestamp;
    emit!(ClaimRequested { user, id: claim_id, amount, claim_time: now });

    let accounts = &ctx.accounts;
    execute_payout(
        ClaimPayout {
            vault_transfer: VaultTransfer {
                config: &accounts.config,
                mint: &accounts.mint,
                vault: &accounts.vault,
                token_program: &accounts.token_program,
            },
            user_token_account: accounts.user_token_account.to_account_info(),
            fee_receiver_token_account: accounts.fee_receiver_token_account.to_account_info(),
            charity_token_accounts: ctx.remaining_accounts,
        },
        claim_id,
        user,
        amount,
        &charities,
    )
}
