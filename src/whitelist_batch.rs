//! Bulk whitelist onboarding.

use crate::storage_types::{bump_persistent, DataKey};
use soroban_sdk::{Address, Env, Vec};

/// Maximum batch size for bulk whitelisting.
pub const MAX_BATCH_SIZE: u32 = 50;

/// Adds a batch of accounts to the whitelist, checking admin authorization once.
///
/// # Panics
///
/// Panics when caller is not admin, or when batch size exceeds [`MAX_BATCH_SIZE`].
pub fn add_to_whitelist_batch(e: &Env, admin: &Address, accounts: Vec<Address>) {
    crate::admin::check_admin(e, admin);
    if accounts.len() > MAX_BATCH_SIZE {
        panic!(
            "BatchTooLarge: batch size {} exceeds maximum of {}",
            accounts.len(),
            MAX_BATCH_SIZE
        );
    }
    for account in accounts.iter() {
        let key = DataKey::Whitelisted(account);
        e.storage().persistent().set(&key, &true);
        bump_persistent(e, &key);
    }
}


/// Bumps a metadata persistent key (`Name`, `Symbol`, or `Decimals`).
///
/// Kept here as a shared helper so metadata reads/writes can extend TTL without
/// duplicating the threshold constants.
pub fn bump_metadata_key(e: &Env, key: &DataKey) {
    bump_persistent(e, key);
}
