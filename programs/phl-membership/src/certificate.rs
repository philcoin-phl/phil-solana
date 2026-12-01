use anchor_lang::{
    prelude::*,
    system_program::{create_account, CreateAccount},
};
use anchor_spl::{
    associated_token::{self, AssociatedToken, Create},
    token_2022::{
        self,
        spl_token_2022::{extension::ExtensionType, state::Mint as MintState},
        InitializeMint2, MintTo, Token2022,
    },
    token_2022_extensions::{
        non_transferable_mint_initialize, permanent_delegate_initialize,
        NonTransferableMintInitialize, PermanentDelegateInitialize,
    },
};

use crate::{constants::*, error::MembershipError, state::*};

pub struct CertificateIssue<'a, 'info> {
    pub payer: AccountInfo<'info>,
    pub config: &'a Account<'info, Config>,
    pub mint: AccountInfo<'info>,
    pub mint_bump: u8,
    pub recipient: AccountInfo<'info>,
    pub recipient_token: AccountInfo<'info>,
    pub token_program: &'a Program<'info, Token2022>,
    pub associated_token_program: &'a Program<'info, AssociatedToken>,
    pub system_program: &'a Program<'info, System>,
}

pub fn issue_certificate(
    issue: CertificateIssue,
    membership: &mut Membership,
    certificate: &mut Account<Certificate>,
    certificate_bump: u8,
) -> Result<()> {
    let config_key = issue.config.key();
    let id_bytes = membership.id.to_le_bytes();
    let mint_bump = [issue.mint_bump];
    let mint_seeds: &[&[u8]] = &[CERTIFICATE_MINT_SEED, &id_bytes, &mint_bump];
    let config_bump = [issue.config.bump];
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &config_bump];

    let space = ExtensionType::try_calculate_account_len::<MintState>(&[
        ExtensionType::NonTransferable,
        ExtensionType::PermanentDelegate,
    ])?;
    create_account(
        CpiContext::new_with_signer(
            issue.system_program.key(),
            CreateAccount {
                from: issue.payer.clone(),
                to: issue.mint.clone(),
            },
            &[mint_seeds],
        ),
        Rent::get()?.minimum_balance(space),
        u64::try_from(space).map_err(|_| MembershipError::MathOverflow)?,
        &token_2022::ID,
    )?;
    non_transferable_mint_initialize(CpiContext::new(
        token_2022::ID,
        NonTransferableMintInitialize {
            token_program_id: issue.token_program.to_account_info(),
            mint: issue.mint.clone(),
        },
    ))?;
    permanent_delegate_initialize(
        CpiContext::new(
            token_2022::ID,
            PermanentDelegateInitialize {
                token_program_id: issue.token_program.to_account_info(),
                mint: issue.mint.clone(),
            },
        ),
        &config_key,
    )?;
    token_2022::initialize_mint2(
        CpiContext::new(
            token_2022::ID,
            InitializeMint2 {
                mint: issue.mint.clone(),
            },
        ),
        0,
        &config_key,
        None,
    )?;
    associated_token::create(CpiContext::new(
        issue.associated_token_program.key(),
        Create {
            payer: issue.payer.clone(),
            associated_token: issue.recipient_token.clone(),
            authority: issue.recipient.clone(),
            mint: issue.mint.clone(),
            system_program: issue.system_program.to_account_info(),
            token_program: issue.token_program.to_account_info(),
        },
    ))?;
    token_2022::mint_to(
        CpiContext::new_with_signer(
            token_2022::ID,
            MintTo {
                mint: issue.mint.clone(),
                to: issue.recipient_token.clone(),
                authority: issue.config.to_account_info(),
            },
            &[config_seeds],
        ),
        1,
    )?;

    membership.certificate_mint = issue.mint.key();
    membership.status = MembershipStatus::Minted;
    certificate.set_inner(Certificate {
        membership_id: membership.id,
        mint: issue.mint.key(),
        holder: issue.recipient.key(),
        tier: membership.tier,
        purchase_timestamp: membership.timestamp,
        transfer_unlock_time: membership
            .timestamp
            .saturating_add(issue.config.transfer_lock_duration),
        bump: certificate_bump,
    });
    Ok(())
}
