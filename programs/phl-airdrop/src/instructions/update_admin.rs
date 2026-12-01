use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::AirdropError, state::Config};

#[derive(Accounts)]
pub struct UpdateAdmin<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ AirdropError::Unauthorized)]
    pub config: Account<'info, Config>,
    pub admin: Signer<'info>,
}

pub fn handle_update_admin(ctx: Context<UpdateAdmin>, new_admin: Pubkey) -> Result<()> {
    require_keys_neq!(new_admin, Pubkey::default(), AirdropError::InvalidNewAdmin);
    ctx.accounts.config.admin = new_admin;
    Ok(())
}
