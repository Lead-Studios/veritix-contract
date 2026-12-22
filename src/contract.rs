use crate::metadata::{self, TokenMetadata};
use crate::storage_types::{
    bump_instance, DataKey, DisputeRecord, EscrowRecord, MultiEscrowRecord, RecurringExecution,
    RecurringPayment,
};
use crate::{admin, allowance, balance, escrow, fee, recurring, whitelist};
use soroban_sdk::{contract, contractimpl, Address, Bytes, Env, String, Vec};

#[contract]
pub struct VeriTixPay;

/// Stores the admin and the token metadata, refusing a second call.
fn initialize_state(e: &Env, admin_addr: &Address, meta: &TokenMetadata) {
    if admin::is_initialized(e) {
        panic!("AlreadyInitialized: contract state is locked");
    }
    admin_addr.require_auth();
    admin::set_admin(e, admin_addr);
    admin::set_initialized_at(e, e.ledger().sequence());
    metadata::store(e, meta);
}

#[contractimpl]
impl VeriTixPay {
    // ---- Initialization -------------------------------------------------

    /// Sets the admin and the default token metadata.
    ///
    /// One-shot: a second call is rejected rather than silently replacing the
    /// admin, because the admin is the root of trust for every privileged entry
    /// point below.
    pub fn initialize(e: Env, admin_addr: Address) {
        bump_instance(&e);
        initialize_state(&e, &admin_addr, &metadata::defaults(&e));
    }

    /// Sets the admin, default metadata, and a hard supply cap.
    pub fn initialize_with_max_supply(e: Env, admin_addr: Address, max_supply: i128) {
        bump_instance(&e);
        initialize_state(&e, &admin_addr, &metadata::defaults(&e));
        admin::set_max_supply(&e, max_supply);
    }

    /// Sets the admin and caller-supplied token metadata.
    pub fn initialize_with_metadata(
        e: Env,
        admin_addr: Address,
        name: String,
        symbol: String,
        decimals: u32,
    ) {
        bump_instance(&e);
        initialize_state(
            &e,
            &admin_addr,
            &TokenMetadata {
                name,
                symbol,
                decimals,
            },
        );
    }

    // ---- Admin & Compliance ---------------------------------------------

    /// Sets whether `account` is authorized to move tokens. Admin-only.
    pub fn set_authorized(e: Env, admin_addr: Address, account: Address, authorized: bool) {
        bump_instance(&e);
        admin::check_admin(&e, &admin_addr);
        crate::authorization::set_authorized(&e, &account, authorized);
    }

    /// Whether `account` is authorized to move tokens.
    pub fn is_authorized(e: Env, account: Address) -> bool {
        bump_instance(&e);
        crate::authorization::is_authorized(&e, &account)
    }

    /// True once an admin has been stored.
    pub fn is_initialized(e: Env) -> bool {
        bump_instance(&e);
        admin::is_initialized(&e)
    }

    /// The address currently holding admin authority.
    pub fn admin(e: Env) -> Address {
        bump_instance(&e);
        admin::admin(&e)
    }

    /// Ledger on which the contract was initialized, 0 when it never was.
    pub fn initialized_at_ledger(e: Env) -> u32 {
        bump_instance(&e);
        admin::initialized_at_ledger(&e)
    }

    /// Nominates `new_admin` as the next admin. Admin-only.
    ///
    /// The nomination changes nothing until the nominee accepts through
    /// [`accept_admin`](Self::accept_admin): a one-step transfer to a mistyped
    /// address would strand the contract with an admin nobody can sign for.
    pub fn transfer_ownership(e: Env, new_admin: Address) {
        bump_instance(&e);
        admin::transfer_ownership(&e, &new_admin);
    }

    /// Completes a pending nomination: `new_admin` becomes the admin.
    ///
    /// Callable only by the nominated address, which must authorize the call
    /// itself. The previous admin loses power on this call — there is no
    /// overlap window in which two addresses both hold the role.
    pub fn accept_admin(e: Env, new_admin: Address) {
        bump_instance(&e);
        admin::accept_admin(&e, &new_admin);
    }

    /// The nominated admin awaiting acceptance, if a rotation is in flight.
    pub fn pending_admin(e: Env) -> Option<Address> {
        bump_instance(&e);
        admin::pending_admin(&e)
    }

    /// The ledger from which the pending nomination becomes (or became) the
    /// admin, or 0 when no rotation has ever been proposed.
    pub fn admin_active_after_ledger(e: Env) -> u32 {
        bump_instance(&e);
        admin::admin_active_after_ledger(&e)
    }

    /// Appoints `cosigner` as the second required signer for clawbacks.
    /// Admin-only; the co-signer must differ from the admin.
    pub fn set_clawback_cosigner(e: Env, admin_addr: Address, cosigner: Address) {
        bump_instance(&e);
        admin::set_clawback_cosigner(&e, &admin_addr, &cosigner);
    }

    /// The clawback co-signer, if one has been appointed.
    pub fn read_clawback_cosigner(e: Env) -> Option<Address> {
        bump_instance(&e);
        admin::read_clawback_cosigner(&e)
    }

    /// Enables whitelist enforcement. Admin-only.
    pub fn enable_whitelist(e: Env, admin_addr: Address) {
        bump_instance(&e);
        whitelist::enable_whitelist(&e, &admin_addr);
    }

    /// Disables whitelist enforcement. Admin-only.
    pub fn disable_whitelist(e: Env, admin_addr: Address) {
        bump_instance(&e);
        whitelist::disable_whitelist(&e, &admin_addr);
    }

    /// Whether whitelist enforcement is enabled.
    pub fn is_whitelist_enabled(e: Env) -> bool {
        bump_instance(&e);
        whitelist::is_whitelist_enabled(&e)
    }

    /// Adds `account` to the whitelist. Admin-only.
    pub fn add_to_whitelist(e: Env, admin_addr: Address, account: Address) {
        bump_instance(&e);
        whitelist::add_to_whitelist(&e, &admin_addr, &account);
    }

    /// Removes `account` from the whitelist. Admin-only.
    pub fn remove_from_whitelist(e: Env, admin_addr: Address, account: Address) {
        bump_instance(&e);
        whitelist::remove_from_whitelist(&e, &admin_addr, &account);
    }

    /// Whether `account` is whitelisted.
    pub fn is_whitelisted(e: Env, account: Address) -> bool {
        bump_instance(&e);
        whitelist::is_whitelisted(&e, &account)
    }

    /// Returns the current whitelist nonce for `admin`.
    pub fn get_whitelist_nonce(e: Env, admin: Address) -> u64 {
        bump_instance(&e);
        crate::whitelist_signed::get_nonce(&e, &admin)
    }

    /// Sets the protocol fee and its treasury. Admin-only.
    ///
    /// Authorization is enforced by `fee::set_protocol_fee`.
    pub fn set_protocol_fee(e: Env, admin_addr: Address, fee_bps: u32, treasury: Address) {
        bump_instance(&e);
        fee::set_protocol_fee(&e, &admin_addr, fee_bps, &treasury);
    }

    /// Pauses or resumes all token movement. Admin-only (#1261).
    pub fn set_paused(e: Env, admin_addr: Address, paused: bool) {
        bump_instance(&e);
        admin::check_admin(&e, &admin_addr);
        crate::control::set_paused(&e, paused);
    }

    /// Whether the contract is currently paused.
    pub fn is_paused(e: Env) -> bool {
        bump_instance(&e);
        crate::control::is_paused(&e)
    }

    /// Freezes or thaws `account` so it cannot move tokens. Admin-only.
    pub fn set_frozen(e: Env, admin_addr: Address, account: Address, frozen: bool) {
        bump_instance(&e);
        admin::check_admin(&e, &admin_addr);
        crate::control::set_frozen(&e, &account, frozen);
    }

    /// Whether `account` is frozen.
    pub fn is_frozen(e: Env, account: Address) -> bool {
        bump_instance(&e);
        crate::control::is_frozen(&e, &account)
    }

    // ---- Token Metadata, Supply & Balances ------------------------------

    /// The token name.
    pub fn name(e: Env) -> String {
        bump_instance(&e);
        metadata::load(&e).name
    }

    /// The token symbol.
    pub fn symbol(e: Env) -> String {
        bump_instance(&e);
        metadata::load(&e).symbol
    }

    /// The number of decimals the token is scaled by.
    pub fn decimals(e: Env) -> u32 {
        bump_instance(&e);
        metadata::load(&e).decimals
    }

    /// Tokens held by `account`; 0 for an address that has never been credited.
    pub fn balance(e: Env, account: Address) -> i128 {
        bump_instance(&e);
        balance::balance_of(&e, &account)
    }

    /// Tokens in circulation.
    pub fn total_supply(e: Env) -> i128 {
        bump_instance(&e);
        balance::total_supply(&e)
    }

    /// The hard cap on total supply, or 0 when supply is unlimited.
    pub fn max_supply(e: Env) -> i128 {
        bump_instance(&e);
        balance::max_supply(&e)
    }

    /// All addresses currently holding a non-zero balance (#1260).
    pub fn get_holders(e: Env) -> Vec<Address> {
        bump_instance(&e);
        balance::get_holders(&e)
    }

    /// Count of addresses with a non-zero balance.
    pub fn total_holders(e: Env) -> u32 {
        bump_instance(&e);
        balance::total_holders(&e)
    }

    /// Mints `amount` new tokens to `to`. Admin-only and supply-capped.
    pub fn mint(e: Env, admin_addr: Address, to: Address, amount: i128) {
        bump_instance(&e);
        admin::check_admin(&e, &admin_addr);
        balance::mint(&e, &to, amount);
    }

    /// Moves `amount` of tokens from `from` to `to`.
    pub fn transfer(e: Env, from: Address, to: Address, amount: i128) {
        bump_instance(&e);
        from.require_auth();
        crate::authorization::require_authorized(&e, &from);
        balance::transfer(&e, &from, &to, amount);
    }

    /// Authorizes `spender` to move up to `amount` of `from`'s tokens until
    /// `expiration_ledger`.
    ///
    /// `from` authorizes the call. The allowance module overwrites rather than
    /// accumulates, rejects a non-zero amount with an expiration already in the
    /// past, and treats a zero amount as a revoke.
    pub fn approve(e: Env, from: Address, spender: Address, amount: i128, expiration_ledger: u32) {
        bump_instance(&e);
        from.require_auth();
        allowance::approve(&e, &from, &spender, amount, expiration_ledger);
    }

    /// The amount `spender` may still move on `from`'s behalf.
    ///
    /// Reads as `0` once the allowance has expired: an expired grant is spent,
    /// not an error.
    pub fn allowance(e: Env, from: Address, spender: Address) -> i128 {
        bump_instance(&e);
        allowance::allowance(&e, &from, &spender)
    }

    /// The ledger at which `spender`'s allowance from `from` expires, or 0
    /// when the grant has already expired or does not exist.
    pub fn allowance_expiration(e: Env, from: Address, spender: Address) -> u32 {
        bump_instance(&e);
        allowance::allowance_expiration(&e, &from, &spender)
    }

    /// Raises the allowance from `from` to `spender` by `amount`, keeping a
    /// live grant's existing expiry. `from` authorizes the call.
    pub fn increase_allowance(
        e: Env,
        from: Address,
        spender: Address,
        amount: i128,
        expiration_ledger: u32,
    ) {
        bump_instance(&e);
        from.require_auth();
        allowance::increase_allowance(&e, &from, &spender, amount, expiration_ledger);
    }

    /// Moves `amount` of `from`'s tokens to `to` under `spender`'s allowance.
    ///
    /// The spender authorizes the call and the allowance is consumed first.
    pub fn transfer_from(e: Env, spender: Address, from: Address, to: Address, amount: i128) {
        bump_instance(&e);
        allowance::transfer_from(&e, &from, &to, &spender, amount);
    }

    /// Lowers an allowance by `amount`, saturating at zero.
    ///
    /// The owner authorizes the call. The grant's expiry is left unchanged, so
    /// lowering an amount never slides its deadline.
    pub fn decrease_allowance(e: Env, from: Address, spender: Address, amount: i128) {
        bump_instance(&e);
        from.require_auth();
        allowance::decrease_allowance(&e, &from, &spender, amount);
    }

    /// Burns `amount` of `from`'s tokens under `spender`'s allowance.
    ///
    /// The spender authorizes the call and the allowance is consumed before the
    /// tokens move, so a spender can never burn more than `from` approved and a
    /// burn that fails on the balance reverts the allowance reduction with it.
    pub fn burn_from(e: Env, spender: Address, from: Address, amount: i128) {
        bump_instance(&e);
        spender.require_auth();
        allowance::consume_allowance(&e, &from, &spender, amount);
        balance::burn(&e, &from, amount);
    }

    /// Destroys `amount` of `from`'s own tokens.
    pub fn burn(e: Env, from: Address, amount: i128) {
        bump_instance(&e);
        from.require_auth();
        balance::burn(&e, &from, amount);
    }

    /// Moves `amount` of tokens from `from` to `to`, carrying `memo`.
    pub fn transfer_with_memo(e: Env, from: Address, to: Address, amount: i128, memo: Bytes) {
        bump_instance(&e);
        from.require_auth();
        balance::transfer_with_memo(&e, &from, &to, amount, &memo);
    }

    /// The portion of `account`'s balance held by active escrows.
    pub fn escrow_locked(e: Env, account: Address) -> i128 {
        bump_instance(&e);
        balance::escrow_locked(&e, &account)
    }

    /// Tokens `account` may currently move: its balance less escrow locks, and
    /// zero when the account is frozen.
    pub fn spendable_balance(e: Env, account: Address) -> i128 {
        bump_instance(&e);
        balance::spendable_balance(&e, &account)
    }

    // ---- Escrow ---------------------------------------------------------

    /// Holds `amount` of `token` for `beneficiary` until the event settles, and
    /// returns the new escrow's id.
    ///
    /// The funds leave the depositor immediately and sit in the contract, so a
    /// buyer cannot walk away after a ticket is sold.
    pub fn create_escrow(
        e: Env,
        depositor: Address,
        beneficiary: Address,
        token: Address,
        amount: i128,
        deadline_ledger: u32,
    ) -> u32 {
        bump_instance(&e);
        escrow::create(
            &e,
            &depositor,
            &beneficiary,
            &token,
            amount,
            deadline_ledger,
        )
    }

    /// Pays the beneficiary everything still held and closes the escrow.
    ///
    /// Settlable by the depositor or the admin, and only while the escrow is
    /// `Active`.
    pub fn release_escrow(e: Env, caller: Address, escrow_id: u32) {
        bump_instance(&e);
        escrow::release(&e, &caller, escrow_id);
    }

    /// Returns everything still held to the depositor and closes the escrow.
    ///
    /// Settlable by the depositor or the admin, and only while the escrow is
    /// `Active`.
    pub fn refund_escrow(e: Env, caller: Address, escrow_id: u32) {
        bump_instance(&e);
        escrow::refund(&e, &caller, escrow_id);
    }

    /// Pays `amount` of the held funds to the beneficiary, leaving the escrow
    /// `Active` if anything is still owed.
    pub fn release_partial_escrow(e: Env, caller: Address, escrow_id: u32, amount: i128) {
        bump_instance(&e);
        escrow::release_partial(&e, &caller, escrow_id, amount);
    }

    /// A page of escrow ids created by `depositor` (at most 50 per call).
    pub fn get_escrows_by_depositor(
        e: Env,
        depositor: Address,
        start: u32,
        limit: u32,
    ) -> Vec<u32> {
        bump_instance(&e);
        escrow::ids_page(&e, &DataKey::DepositorEscrows(depositor), start, limit)
    }

    /// A page of escrow ids owed to `beneficiary` (at most 50 per call).
    pub fn get_escrows_by_beneficiary(
        e: Env,
        beneficiary: Address,
        start: u32,
        limit: u32,
    ) -> Vec<u32> {
        bump_instance(&e);
        escrow::ids_page(&e, &DataKey::BeneficiaryEscrows(beneficiary), start, limit)
    }

    /// Total token amount still held across all active escrows for `token`.
    pub fn escrowed_total(e: Env, token: Address) -> i128 {
        bump_instance(&e);
        escrow::escrowed_total(&e, &token)
    }

    /// `(total locked, active count, settled count)` across all escrows for `token`.
    pub fn escrow_stats(e: Env, token: Address) -> (i128, u32, u32) {
        bump_instance(&e);
        escrow::stats(&e, &token)
    }

    /// Reassigns an unsettled escrow to a new beneficiary. Depositor only.
    pub fn transfer_escrow_beneficiary(
        e: Env,
        depositor: Address,
        escrow_id: u32,
        new_beneficiary: Address,
    ) {
        bump_instance(&e);
        escrow::transfer_beneficiary(&e, &depositor, escrow_id, &new_beneficiary);
    }

    /// Creates one escrow per recipient of split `split_id` for its share and
    /// returns the new escrow ids.
    pub fn split_to_escrow(
        e: Env,
        sender: Address,
        split_id: u64,
        deadline_ledger: u32,
    ) -> Vec<u32> {
        bump_instance(&e);
        crate::splitter::split_to_escrow(&e, &sender, split_id, deadline_ledger)
    }

    /// The full record for `escrow_id`.
    ///
    /// # Panics
    ///
    /// Panics when no escrow exists at `escrow_id`, so a client cannot mistake
    /// "never created" for a record of zeros.
    pub fn get_escrow(e: Env, escrow_id: u32) -> EscrowRecord {
        bump_instance(&e);
        escrow::record(&e, escrow_id)
    }

    /// Ledgers elapsed since `escrow_id` was created.
    pub fn get_escrow_age(e: Env, escrow_id: u32) -> u32 {
        bump_instance(&e);
        escrow::age(&e, escrow_id)
    }

    /// Reads up to 50 escrows in one call, in order, with `None` for missing ids.
    pub fn get_escrows_batch(e: Env, ids: Vec<u32>) -> Vec<Option<EscrowRecord>> {
        bump_instance(&e);
        escrow::records_batch(&e, &ids)
    }

    /// Whether `escrow_id` has been settled — released or refunded.
    ///
    /// # Panics
    ///
    /// Panics when no escrow exists at `escrow_id`, for the same reason
    /// [`get_escrow`] does.
    pub fn is_escrow_settled(e: Env, escrow_id: u32) -> bool {
        bump_instance(&e);
        escrow::is_settled(&e, escrow_id)
    }

    /// Releases `escrow_id` to its beneficiary once its deadline has passed.
    /// Callable by anyone; refused while a dispute is open.
    pub fn trigger_auto_release(e: Env, escrow_id: u32) {
        bump_instance(&e);
        escrow::auto_release(&e, escrow_id);
    }

    /// Admin escape hatch: pays the remainder of `escrow_id` to `winner`, which
    /// must be the depositor or the beneficiary.
    pub fn admin_settle_escrow(e: Env, admin: Address, escrow_id: u32, winner: Address) {
        bump_instance(&e);
        escrow::admin_settle(&e, &admin, escrow_id, &winner);
    }

    // ---- Disputes -------------------------------------------------------

    /// Raises a dispute over `escrow_id`, freezing it until a ruling is final.
    pub fn raise_dispute(e: Env, claimant: Address, escrow_id: u32, resolver: Option<Address>) {
        bump_instance(&e);
        crate::dispute::raise_dispute(&e, &claimant, escrow_id, resolver);
    }

    /// Whether a dispute on `escrow_id` is still live and blocking settlement.
    pub fn is_dispute_open(e: Env, escrow_id: u32) -> bool {
        bump_instance(&e);
        crate::dispute::is_dispute_open(&e, escrow_id)
    }

    /// The dispute record for `escrow_id`.
    pub fn get_dispute(e: Env, escrow_id: u32) -> DisputeRecord {
        bump_instance(&e);
        crate::dispute::get_dispute(&e, escrow_id)
    }

    /// The arbiter picks a winner: records the ruling and opens the appeal
    /// window; a second call after the window lapses settles and pays.
    pub fn resolve_dispute(e: Env, resolver: Address, escrow_id: u32, winner: Address) {
        bump_instance(&e);
        crate::dispute::resolve_dispute(&e, resolver, escrow_id, winner);
    }

    /// The losing party escalates a ruling within the appeal window.
    pub fn appeal_dispute(e: Env, caller: Address, escrow_id: u32) {
        bump_instance(&e);
        crate::dispute::appeal_dispute(&e, &caller, escrow_id);
    }

    /// The final, unappealable ruling: settles the escrow and pays the winner.
    pub fn resolve_appeal(e: Env, resolver: Address, escrow_id: u32, winner: Address) {
        bump_instance(&e);
        crate::dispute::resolve_appeal(&e, resolver, escrow_id, winner);
    }

    /// Sets the global dispute arbiter (resolver) used to settle disputes.
    ///
    /// Admin-only. Disputes need a designated resolver before any of them can
    /// be settled.
    pub fn set_arbiter(e: Env, admin: Address, arbiter: Address) {
        bump_instance(&e);
        crate::dispute::set_arbiter(&e, &admin, &arbiter);
    }

    /// The configured dispute arbiter.
    ///
    /// # Panics
    ///
    /// Panics with `ArbiterNotSet` when no arbiter has been configured.
    pub fn get_arbiter(e: Env) -> Address {
        bump_instance(&e);
        crate::dispute::get_arbiter(&e)
    }

    /// Returns `(open_count, resolved_count, expired_count)` across all disputes.
    pub fn dispute_stats(e: Env) -> (u32, u32, u32) {
        bump_instance(&e);
        crate::dispute_stats::dispute_stats(&e)
    }

    // ---- Recurring Payments ---------------------------------------------

    /// The retained successful charge history for a recurring schedule.
    pub fn get_recurring_history(e: Env, recurring_id: u64) -> Vec<RecurringExecution> {
        bump_instance(&e);
        recurring::get_recurring_history(&e, recurring_id)
    }

    /// Reads a recurring schedule by id.
    pub fn get_recurring(e: Env, recurring_id: u64) -> RecurringPayment {
        bump_instance(&e);
        recurring::get_recurring(&e, recurring_id)
    }

    /// Whether the recurring schedule at `recurring_id` is active and not paused.
    pub fn is_recurring_active(e: Env, recurring_id: u64) -> bool {
        bump_instance(&e);
        recurring::is_recurring_active(&e, recurring_id)
    }

    /// Creates a recurring schedule, authorising future charges from `payer`.
    pub fn create_recurring(
        e: Env,
        payer: Address,
        payee: Address,
        token: Address,
        amount: i128,
        interval_ledgers: u32,
    ) -> u64 {
        bump_instance(&e);
        recurring::create(&e, &payer, &payee, &token, amount, interval_ledgers)
    }

    /// All recurring schedules created by `payer`.
    pub fn get_recurring_by_payer(e: Env, payer: Address) -> Vec<RecurringPayment> {
        bump_instance(&e);
        recurring::get_recurring_by_payer(&e, &payer)
    }

    /// Recurring schedule ids associated with `payee`.
    pub fn recurring_ids_for_payee(e: Env, payee: Address) -> Vec<u64> {
        bump_instance(&e);
        recurring::recurring_ids_for_payee(&e, &payee)
    }

    /// Number of recurring schedules associated with `payee`.
    pub fn recurring_count_for_payee(e: Env, payee: Address) -> u32 {
        bump_instance(&e);
        recurring::recurring_count_for_payee(&e, &payee)
    }

    /// Executes one due charge from an authorised recurring payment.
    pub fn execute_recurring(e: Env, recurring_id: u64) {
        bump_instance(&e);
        recurring::execute_recurring(&e, recurring_id);
    }

    /// Cancels a recurring payment schedule.
    pub fn cancel_recurring(e: Env, caller: Address, recurring_id: u64) {
        bump_instance(&e);
        recurring::cancel_recurring(&e, &caller, recurring_id);
    }

    // ---- Multi-escrow ---------------------------------------------------

    /// Holds `total` of `token` split across `beneficiaries` and returns the
    /// new record's id.
    ///
    /// `beneficiaries[i]` is owed `amounts[i]`; the two vectors must be the
    /// same length and `amounts` must sum exactly to `total`.
    pub fn create_multi_escrow(
        e: Env,
        depositor: Address,
        token: Address,
        beneficiaries: Vec<Address>,
        amounts: Vec<i128>,
        total: i128,
    ) -> u64 {
        bump_instance(&e);
        crate::multi_escrow::create(&e, &depositor, &token, beneficiaries, amounts, total)
    }

    /// The full record for `multi_escrow_id`.
    ///
    /// # Panics
    ///
    /// Panics when no multi-escrow exists at `multi_escrow_id`.
    pub fn get_multi_escrow(e: Env, multi_escrow_id: u64) -> MultiEscrowRecord {
        bump_instance(&e);
        crate::multi_escrow::record(&e, multi_escrow_id)
    }

    /// Whether `multi_escrow_id` has been settled — released or refunded.
    ///
    /// # Panics
    ///
    /// Panics when no multi-escrow exists at `multi_escrow_id`.
    pub fn is_multi_escrow_settled(e: Env, multi_escrow_id: u64) -> bool {
        bump_instance(&e);
        crate::multi_escrow::is_settled(&e, multi_escrow_id)
    }

    /// Pays every beneficiary their stored amount and marks the record
    /// `Released`. Settlement is atomic: a failure on any leg reverts the
    /// whole call.
    ///
    /// Settlable by the depositor or the admin, and only while the record is
    /// `Active`.
    pub fn release_multi_escrow(e: Env, caller: Address, multi_escrow_id: u64) {
        bump_instance(&e);
        crate::multi_escrow::release(&e, &caller, multi_escrow_id);
    }

    /// Returns the whole deposit to the depositor and marks the record
    /// `Refunded`.
    ///
    /// Settlable by the depositor or the admin, and only while the record is
    /// `Active`.
    pub fn refund_multi_escrow(e: Env, caller: Address, multi_escrow_id: u64) {
        bump_instance(&e);
        crate::multi_escrow::refund(&e, &caller, multi_escrow_id);
    }

    // ---- Batch, Distribution, Emergency & Splits ------------------------

    /// Admin-gated batch minting that returns the total minted.
    pub fn mint_batch(e: Env, admin: Address, mints: Vec<(Address, i128)>) -> i128 {
        bump_instance(&e);
        crate::batch::mint_batch(&e, &admin, mints)
    }

    /// Recovers `amount` of `from`'s tokens for the admin.
    ///
    /// Admin-only, with the configured clawback co-signer required when set.
    pub fn clawback(e: Env, admin: Address, from: Address, amount: i128) {
        bump_instance(&e);
        admin::require_clawback_auth(&e, &admin);
        balance::clawback(&e, &admin, &from, amount);
    }

    /// Admin-gated batch clawback across multiple targets.
    pub fn clawback_batch(e: Env, admin: Address, targets: Vec<(Address, i128)>) {
        bump_instance(&e);
        crate::batch::clawback_batch(&e, &admin, targets)
    }

    /// Admin-gated airdrop distributed evenly across current holders.
    pub fn airdrop(e: Env, admin: Address, token: Address, total_amount: i128) {
        bump_instance(&e);
        crate::airdrop::airdrop(&e, &admin, &token, total_amount);
    }

    /// Distributes dividends pro rata to snapshot balances.
    pub fn distribute_dividend(
        e: Env,
        admin: Address,
        snapshot_id: u32,
        total: i128,
        holders: Vec<Address>,
    ) {
        bump_instance(&e);
        crate::dividend::distribute_dividend(&e, &admin, snapshot_id, total, holders);
    }

    /// Emergency withdrawal of stranded tokens. Admin-only; refuses to touch escrowed funds.
    pub fn emergency_withdraw(
        e: Env,
        admin: Address,
        recipient: Address,
        token: Address,
        amount: i128,
    ) {
        bump_instance(&e);
        crate::emergency::emergency_withdraw(&e, &admin, &recipient, &token, amount);
    }

    /// Creates a payment split and returns its new `split_id`.
    ///
    /// `sender` authorizes the call; the shares must total 10_000 bps.
    pub fn create_split(
        e: Env,
        sender: Address,
        token: Address,
        total_amount: i128,
        recipients: Vec<Address>,
        shares_bps: Vec<u32>,
    ) -> Result<u64, crate::splitter::SplitterError> {
        bump_instance(&e);
        crate::splitter::create_split(&e, sender, token, total_amount, recipients, shares_bps)
    }

    /// Replaces one recipient without changing that recipient's share.
    ///
    /// Authorization is enforced inside `splitter::replace_split_recipient`
    /// against the split's sender.
    pub fn replace_split_recipient(
        e: Env,
        split_id: u64,
        old_recipient: Address,
        new_recipient: Address,
    ) -> Result<(), crate::splitter::SplitterError> {
        bump_instance(&e);
        let split = crate::splitter::record(&e, split_id)?;
        crate::splitter::replace_split_recipient(
            &e,
            &split.sender,
            split_id,
            &old_recipient,
            &new_recipient,
        )
    }

    /// Revokes all active allowances granted by `from` and returns how many
    /// were revoked. `from` authorizes the call.
    pub fn revoke_all_allowances(e: Env, from: Address) -> u32 {
        bump_instance(&e);
        from.require_auth();
        allowance::revoke_all_allowances(&e, &from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage_types::EscrowStatus;
    use soroban_sdk::testutils::{Address as _, Events as _};
    use soroban_sdk::token::StellarAssetClient;
    use soroban_sdk::{vec, xdr, IntoVal};

    fn v<T: IntoVal<Env, soroban_sdk::Val>>(e: &Env, x: T) -> soroban_sdk::Val {
        x.into_val(e)
    }

    struct Fixture {
        e: Env,
        client: VeriTixPayClient<'static>,
        contract_id: Address,
        contract: Address,
        admin: Address,
    }

    impl Fixture {
        fn new() -> Self {
            let e = Env::default();
            e.mock_all_auths();
            let contract_id = e.register(VeriTixPay, ());
            let client = VeriTixPayClient::new(&e, &contract_id);
            let admin = Address::generate(&e);
            client.initialize(&admin);
            let contract = contract_id.clone();
            Fixture {
                e,
                client,
                contract_id,
                contract,
                admin,
            }
        }

        /// A SEP-41 asset, and an escrow over `amount` of it.
        fn escrow(
            &self,
            amount: i128,
        ) -> (Address, Address, Address, StellarAssetClient<'static>, u32) {
            let depositor = Address::generate(&self.e);
            let beneficiary = Address::generate(&self.e);
            let token_address = self
                .e
                .register_stellar_asset_contract_v2(self.admin.clone())
                .address();
            let token = StellarAssetClient::new(&self.e, &token_address);
            token.mint(&depositor, &amount);
            let id = self.client.create_escrow(
                &depositor,
                &beneficiary,
                &token_address,
                &amount,
                &2_000,
            );
            (depositor, beneficiary, token_address, token, id)
        }

        /// A SEP-41 asset with `holder` holding `amount` of it.
        fn asset(&self, holder: &Address, amount: i128) -> (Address, StellarAssetClient<'static>) {
            let address = self
                .e
                .register_stellar_asset_contract_v2(self.admin.clone())
                .address();
            let token = StellarAssetClient::new(&self.e, &address);
            token.mint(holder, &amount);
            (address, token)
        }

        /// The total the contract reports as still held in escrow for `token`.
        fn locked(&self, token: &Address) -> i128 {
            self.e
                .as_contract(&self.contract_id, || escrow::value_locked(&self.e, token))
        }

        fn escrows_created(&self) -> u32 {
            self.e
                .as_contract(&self.contract_id, || escrow::count(&self.e))
        }
    }

    fn last_topics(e: &Env) -> std::vec::Vec<xdr::ScVal> {
        let events = e.events().all();
        let last = events.events().last().expect("no event was emitted");
        let xdr::ContractEventBody::V0(body) = &last.body;
        body.topics.to_vec()
    }

    fn last_data(e: &Env) -> xdr::ScVal {
        let events = e.events().all();
        let last = events.events().last().expect("no event was emitted");
        let xdr::ContractEventBody::V0(body) = &last.body;
        body.data.clone()
    }

    fn panics<R>(f: impl FnOnce() -> R) -> bool {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err()
    }

    #[test]
    fn set_protocol_fee_updates_the_fee_and_treasury() {
        let f = Fixture::new();
        let treasury = Address::generate(&f.e);

        f.client.set_protocol_fee(&f.admin, &250, &treasury);

        let fee_bps = f.e.as_contract(&f.contract_id, || fee::get_fee_bps(&f.e));
        let stored_treasury = f.e.as_contract(&f.contract_id, || fee::get_treasury(&f.e));
        assert_eq!(fee_bps, 250);
        assert_eq!(stored_treasury, Some(treasury));
    }

    // ---- create_escrow (prerequisite) -----------------------------------

    #[test]
    fn create_escrow_holds_the_funds_for_the_beneficiary() {
        let f = Fixture::new();
        let (depositor, beneficiary, token_address, token, _id) = f.escrow(1_000);

        assert_eq!(token.balance(&depositor), 0);
        assert_eq!(token.balance(&f.contract), 1_000);
        assert_eq!(token.balance(&beneficiary), 0);
        assert_eq!(f.locked(&token_address), 1_000);
    }

    #[test]
    fn a_new_escrow_is_active_and_spendable_by_neither_side() {
        let f = Fixture::new();
        let (_depositor, _beneficiary, _token_address, _token, id) = f.escrow(1_000);

        assert!(!f.client.is_escrow_settled(&id));
        assert_eq!(f.client.get_escrow(&id).status, EscrowStatus::Active);
    }

    // ---- #883: release_escrow -------------------------------------------

    #[test]
    fn release_pays_the_beneficiary_everything_held() {
        let f = Fixture::new();
        let (_depositor, beneficiary, _token_address, token, id) = f.escrow(1_000);

        f.client.release_escrow(&f.admin, &id);

        assert_eq!(token.balance(&beneficiary), 1_000);
        assert_eq!(token.balance(&f.contract), 0);
    }

    #[test]
    fn release_marks_the_escrow_released_and_settled() {
        let f = Fixture::new();
        let (_depositor, _beneficiary, _token_address, _token, id) = f.escrow(1_000);

        f.client.release_escrow(&f.admin, &id);

        assert_eq!(f.client.get_escrow(&id).status, EscrowStatus::Released);
        assert!(f.client.is_escrow_settled(&id));
    }

    #[test]
    fn release_decrements_the_locked_value() {
        let f = Fixture::new();
        let (_depositor, _beneficiary, token_address, _token, id) = f.escrow(1_000);

        f.client.release_escrow(&f.admin, &id);

        assert_eq!(f.locked(&token_address), 0);
    }

    #[test]
    fn the_depositor_can_release() {
        let f = Fixture::new();
        let (depositor, beneficiary, _token_address, token, id) = f.escrow(1_000);

        f.client.release_escrow(&depositor, &id);

        assert_eq!(token.balance(&beneficiary), 1_000);
    }

    #[test]
    fn the_admin_can_release() {
        let f = Fixture::new();
        let (_depositor, beneficiary, _token_address, token, id) = f.escrow(1_000);

        f.client.release_escrow(&f.admin, &id);

        assert_eq!(token.balance(&beneficiary), 1_000);
    }

    #[test]
    fn a_stranger_cannot_release() {
        let f = Fixture::new();
        let (_depositor, _beneficiary, _token_address, token, id) = f.escrow(1_000);
        let stranger = Address::generate(&f.e);

        assert!(panics(|| {
            f.client.release_escrow(&stranger, &id);
        }));
        assert_eq!(token.balance(&f.contract), 1_000);
        assert!(!f.client.is_escrow_settled(&id));
    }

    #[test]
    fn a_released_escrow_cannot_be_released_again() {
        let f = Fixture::new();
        let (_depositor, _beneficiary, _token_address, _token, id) = f.escrow(1_000);

        f.client.release_escrow(&f.admin, &id);
        assert!(panics(|| {
            f.client.release_escrow(&f.admin, &id);
        }));
    }

    // ---- #1315: split and allowance entry points ------------------------

    #[test]
    fn create_split_and_replace_recipient_are_contract_entry_points() {
        let f = Fixture::new();
        let sender = Address::generate(&f.e);
        let token = Address::generate(&f.e);
        let first = Address::generate(&f.e);
        let second = Address::generate(&f.e);
        let replacement = Address::generate(&f.e);

        let split_id = f.client.create_split(
            &sender,
            &token,
            &1_000,
            &vec![&f.e, first.clone(), second.clone()],
            &vec![&f.e, 6_000u32, 4_000u32],
        );
        assert_eq!(split_id, 1);

        f.client
            .replace_split_recipient(&split_id, &first, &replacement);

        let stored = f.e.as_contract(&f.contract_id, || {
            crate::splitter::record(&f.e, split_id).unwrap()
        });
        assert_eq!(stored.shares.get(0).unwrap().recipient, replacement);
        assert_eq!(stored.shares.get(0).unwrap().bps, 6_000);
        assert_eq!(stored.shares.get(1).unwrap().recipient, second);
    }

    #[test]
    fn revoke_all_allowances_is_a_contract_entry_point() {
        let f = Fixture::new();
        let holder = Address::generate(&f.e);
        f.client.mint(&f.admin, &holder, &1_000);
        let spender = Address::generate(&f.e);
        let expiry = f.e.ledger().sequence() + 100;
        f.client.approve(&holder, &spender, &500, &expiry);

        let revoked = f.client.revoke_all_allowances(&holder);

        assert_eq!(revoked, 1);
        assert_eq!(f.client.allowance(&holder, &spender), 0);
        assert_eq!(f.client.allowance_expiration(&holder, &spender), 0);
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Bytes;

    /// A registered, initialized contract with a known admin.
    pub struct Fixture {
        pub e: Env,
        pub client: VeriTixPayClient<'static>,
        pub contract_id: Address,
        pub admin: Address,
    }

    impl Fixture {
        pub fn new() -> Self {
            let e = Env::default();
            e.mock_all_auths();
            let contract_id = e.register(VeriTixPay, ());
            let client = VeriTixPayClient::new(&e, &contract_id);
            let admin = Address::generate(&e);
            client.initialize(&admin);
            Fixture {
                e,
                client,
                contract_id,
                admin,
            }
        }

        /// A new account holding `amount` tokens.
        pub fn fund(&self, amount: i128) -> Address {
            let holder = Address::generate(&self.e);
            self.client.mint(&self.admin, &holder, &amount);
            holder
        }

        /// Locks `amount` of `account`'s balance in an escrow, without going
        /// through `create_escrow` — the lock is the bookkeeping entry
        /// `spendable_balance` reads, and a test can set it directly.
        pub fn set_escrow_lock(&self, account: &Address, amount: i128) {
            self.e.as_contract(&self.contract_id, || {
                self.e
                    .storage()
                    .persistent()
                    .set(&DataKey::EscrowLocked(account.clone()), &amount);
            });
        }

        /// Sets the supply cap directly, bypassing whatever entry point would
        /// normally configure it.
        pub fn set_max_supply(&self, amount: i128) {
            self.e.as_contract(&self.contract_id, || {
                self.e
                    .storage()
                    .instance()
                    .set(&DataKey::MaxSupply, &amount);
            });
        }
    }

    impl Default for Fixture {
        fn default() -> Self {
            Self::new()
        }
    }

    /// The empty holder set, for asserting against `get_holders` before
    /// anything has been minted.
    pub fn no_holders(e: &Env) -> Vec<Address> {
        Vec::new(e)
    }

    /// `len` bytes, all set to `fill`.
    pub fn bytes_of_len(e: &Env, len: u32, fill: u8) -> Bytes {
        Bytes::from_slice(e, &std::vec![fill; len as usize])
    }
}
