use anchor_lang::prelude::*;

use crate::state::Plan;

#[event]
pub struct ProUserRegistered {
    pub user_id: u64,
    pub wallet: Pubkey,
    pub external_user_id: String,
    pub amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct ProPaymentTaken {
    pub user_id: u64,
    pub wallet: Pubkey,
    pub token: Pubkey,
    pub amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct ProPaymentSkipped {
    pub user_id: u64,
    pub wallet: Pubkey,
    pub reason: u8,
    pub timestamp: i64,
}

#[event]
pub struct ProSubscriptionChanged {
    pub user_id: u64,
    pub plan: Plan,
    pub token: Pubkey,
}

#[event]
pub struct RadioUserRegistered {
    pub user_id: u64,
    pub wallet: Pubkey,
    pub external_user_id: String,
    pub amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct RadioPaymentTaken {
    pub user_id: u64,
    pub wallet: Pubkey,
    pub token: Pubkey,
    pub amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct RadioPaymentSkipped {
    pub user_id: u64,
    pub wallet: Pubkey,
    pub reason: u8,
    pub timestamp: i64,
}

#[event]
pub struct RadioSubscriptionChanged {
    pub user_id: u64,
    pub tier: u8,
    pub plan: u8,
    pub deferred: bool,
}
