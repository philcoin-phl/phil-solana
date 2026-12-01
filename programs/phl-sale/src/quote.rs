use anchor_lang::prelude::*;
use solana_instructions_sysvar::{load_current_index_checked, load_instruction_at_checked};

use crate::{constants::*, error::SaleError};

pub fn quote_message(
    buyer: &Pubkey,
    usdt_amount: u64,
    price_e18: u128,
    deadline: i64,
    nonce: &[u8; 32],
) -> [u8; QUOTE_MESSAGE_LEN] {
    let mut message = [0u8; QUOTE_MESSAGE_LEN];
    message[0..16].copy_from_slice(QUOTE_DOMAIN);
    message[16..48].copy_from_slice(crate::ID.as_ref());
    message[48..80].copy_from_slice(buyer.as_ref());
    message[80..88].copy_from_slice(&usdt_amount.to_le_bytes());
    message[88..104].copy_from_slice(&price_e18.to_le_bytes());
    message[104..112].copy_from_slice(&deadline.to_le_bytes());
    message[112..144].copy_from_slice(nonce);
    message
}

const SAME_INSTRUCTION: u16 = u16::MAX;
const OFFSETS_START: usize = 2;
const OFFSETS_LEN: usize = 14;

pub fn verify_preceding_ed25519(
    instructions_sysvar: &AccountInfo,
    expected_signer: &Pubkey,
    expected_message: &[u8],
) -> Result<()> {
    let current_index = load_current_index_checked(instructions_sysvar)?;
    let previous_index = current_index
        .checked_sub(1)
        .ok_or(SaleError::MissingEd25519Instruction)?;
    let ed25519_ix = load_instruction_at_checked(previous_index as usize, instructions_sysvar)?;
    require_keys_eq!(
        ed25519_ix.program_id,
        solana_sdk_ids::ed25519_program::ID,
        SaleError::MissingEd25519Instruction
    );

    let data = ed25519_ix.data.as_slice();
    require!(
        data.len() >= OFFSETS_START + OFFSETS_LEN && data[0] == 1,
        SaleError::InvalidSignature
    );
    let read_u16 = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
    let public_key_offset = read_u16(OFFSETS_START + 4) as usize;
    let message_offset = read_u16(OFFSETS_START + 8) as usize;
    let message_size = read_u16(OFFSETS_START + 10) as usize;
    let all_in_same_instruction = [OFFSETS_START + 2, OFFSETS_START + 6, OFFSETS_START + 12]
        .iter()
        .all(|&at| read_u16(at) == SAME_INSTRUCTION);
    require!(all_in_same_instruction, SaleError::InvalidSignature);

    let signed_public_key = data
        .get(public_key_offset..public_key_offset + 32)
        .ok_or(SaleError::InvalidSignature)?;
    let signed_message = data
        .get(message_offset..message_offset + message_size)
        .ok_or(SaleError::InvalidSignature)?;
    require!(
        signed_public_key == expected_signer.as_ref(),
        SaleError::InvalidSignature
    );
    require!(
        signed_message == expected_message,
        SaleError::InvalidSignature
    );
    Ok(())
}
