use anchor_lang::prelude::*;
use solana_instructions_sysvar::{load_current_index_checked, load_instruction_at_checked};

use crate::{constants::*, error::MembershipError};

const SAME_INSTRUCTION: u16 = u16::MAX;
const OFFSETS_START: usize = 2;
const OFFSETS_LEN: usize = 14;
const PUBLIC_KEY_LEN: usize = 32;

pub fn kyc_message(wallet: &Pubkey, expires_at: i64) -> [u8; KYC_MESSAGE_LEN] {
    let domain_end = KYC_DOMAIN.len();
    let program_end = domain_end + 32;
    let wallet_end = program_end + 32;
    let mut message = [0u8; KYC_MESSAGE_LEN];
    message[..domain_end].copy_from_slice(KYC_DOMAIN);
    message[domain_end..program_end].copy_from_slice(crate::ID.as_ref());
    message[program_end..wallet_end].copy_from_slice(wallet.as_ref());
    message[wallet_end..].copy_from_slice(&expires_at.to_le_bytes());
    message
}

pub fn verify_kyc_attestation(
    instructions_sysvar: &AccountInfo,
    kyc_signer: &Pubkey,
    wallet: &Pubkey,
    expires_at: i64,
    now: i64,
) -> Result<()> {
    require!(now < expires_at, MembershipError::KycAttestationExpired);

    let current_index = load_current_index_checked(instructions_sysvar)?;
    let previous_index = current_index
        .checked_sub(1)
        .ok_or(MembershipError::MissingEd25519Instruction)?;
    let ed25519_instruction =
        load_instruction_at_checked(usize::from(previous_index), instructions_sysvar)?;
    require_keys_eq!(
        ed25519_instruction.program_id,
        solana_sdk_ids::ed25519_program::ID,
        MembershipError::MissingEd25519Instruction
    );

    let data = ed25519_instruction.data.as_slice();
    require!(
        data.len() >= OFFSETS_START + OFFSETS_LEN && data[0] == 1,
        MembershipError::InvalidKycSignature
    );
    let read_u16 = |at: usize| usize::from(u16::from_le_bytes([data[at], data[at + 1]]));
    let all_in_same_instruction = [OFFSETS_START + 2, OFFSETS_START + 6, OFFSETS_START + 12]
        .iter()
        .all(|&at| read_u16(at) == usize::from(SAME_INSTRUCTION));
    require!(all_in_same_instruction, MembershipError::InvalidKycSignature);

    let public_key_offset = read_u16(OFFSETS_START + 4);
    let message_offset = read_u16(OFFSETS_START + 8);
    let message_size = read_u16(OFFSETS_START + 10);
    let signed_public_key = data
        .get(public_key_offset..public_key_offset + PUBLIC_KEY_LEN)
        .ok_or(MembershipError::InvalidKycSignature)?;
    let signed_message = data
        .get(message_offset..message_offset + message_size)
        .ok_or(MembershipError::InvalidKycSignature)?;
    require!(
        signed_public_key == kyc_signer.as_ref(),
        MembershipError::InvalidKycSignature
    );
    require!(
        signed_message == kyc_message(wallet, expires_at).as_slice(),
        MembershipError::InvalidKycSignature
    );
    Ok(())
}
