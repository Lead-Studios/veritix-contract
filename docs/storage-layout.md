# Storage layout

Every value the contract persists is reached through a single `DataKey` enum in `src/storage_types.rs`. Keep exactly one enum in the crate—do not declare a second key enum or hand-build storage keys from tuples or strings.

If you need a new key, extend `DataKey` and update this reference in the same change.

## Durability tiers

| Tier | Bounded by | Holds | TTL helper |
| --- | --- | --- | --- |
| **Instance** | Contract footprint (restored as a unit if archived) | Fixed configuration: admin, supply counters, feature flags | `bump_instance(e)` |
| **Persistent** | Per-entry footprint (archived independently on expiry) | Per-account and per-record data: balances, allowances, holders, escrows, splits, schedules, disputes, snapshots | `bump_persistent(e, &key)` |

Reserve **instance** storage for small, bounded configuration so contract-wide restoration stays cheap. Put anything that scales with users, escrows, or history in **persistent** storage.

## Key reference

### Governance & access control

| `DataKey` variant | Description | Durability |
| --- | --- | --- |
| `Admin` | Address holding admin authority. | Instance |
| `PendingAdmin` | The administrator nominated by a two-step ownership transfer, if any. | Persistent |
| `AdminActiveAfterLedger` | The ledger from which `PendingAdmin` becomes the active `Admin`. | Persistent |
| `ClawbackCosigner` | The second signer required alongside the admin for a clawback. | Persistent |
| `InitializedAtLedger` | The ledger at which the contract was initialized. | Instance |
| `Balance(Address)` | Token balance of a single account. | Persistent |
| `BalanceOf(Address)` | Token balance key used by the balance module. | Persistent |
| `Allowance(Address, Address)` | Spending allowance granted by `owner` to `spender`. | Persistent |
| `AllowanceSpenders(Address)` | The spenders an owner currently has an allowance with, in grant order. | Persistent |
| `EscrowLocked(Address)` | The portion of an account's balance held by an active escrow. | Persistent |
| `Paused` | Whether the whole contract is paused. | Instance |
| `WhitelistEnabled` | Whether token holders must be whitelisted. | Instance |
| `Frozen(Address)` | Whether an account is frozen and cannot move tokens. | Persistent |
| `Authorized(Address)` | Whether an account is authorized to move tokens. Absent means authorized. | Persistent |
| `TotalSupply` | Total tokens in circulation. | Instance |
| `MaxSupply` | Hard supply cap. Unset or 0 means supply is uncapped. | Instance |
| `Name` | The token name. | Persistent |
| `Symbol` | The token symbol. | Persistent |
| `Decimals` | The number of decimals the token uses. | Persistent |
| `ProtocolFeeBps` | The configured protocol fee, in basis points. | Persistent |
| `ProtocolFeeTreasury` | The treasury address receiving protocol fees. | Persistent |
| `Escrow(u64)` | An escrow held under its id, for lifecycle and settlement tracking. | Persistent |
| `EscrowRecord(u32)` | An escrow record held under its id. | Persistent |
| `EscrowCount` | Number of escrows created so far (also the next escrow id). | Persistent |
| `EscrowValueLocked(Address)` | Total token amount still held across all active escrows for a given token. | Persistent |
| `Split(u64)` | A payment split held under its id. | Persistent |
| `RecurringHistory(u64)` | The retained execution history for a recurring schedule. | Persistent |
| `PayerRecurrings(Address)` | Recurring schedule ids indexed by payer. | Persistent |
| `PayeeRecurrings(Address)` | Recurring schedule ids indexed by payee. | Persistent |
| `Dispute(u64)` | The dispute record open over an escrow, keyed by escrow id. | Persistent |
| `Recurring(u64)` | An authorised recurring payment, keyed by recurring payment id. | Persistent |
| `RecurringCount` | Number of recurring schedules created so far (also the next id). | Persistent |
| `Arbiter` | The globally configured dispute arbiter (resolver). | Persistent |
| `MultiEscrow(u64)` | A multi-beneficiary escrow held under its id. | Persistent |
| `MultiEscrowCount` | Number of multi-escrows created so far (also the next id). | Persistent |
| `Counter(Address)` | A monotonically increasing per-address counter. | Persistent |
| `Snapshot(u64, Address)` | A holder's snapshot balance under a given snapshot id. | Persistent |

| `DataKey` variant | Description | Durability |
| --- | --- | --- |
| `TotalSupply` | Total tokens currently in circulation. | Instance |
| `MaxSupply` | Hard supply cap (`0` or unset means uncapped). | Instance |
| `Name` | Token display name. | Persistent |
| `Symbol` | Token ticker symbol. | Persistent |
| `Decimals` | Token decimal precision. | Persistent |
| `Balance(Address)` | Legacy/alternate balance key—verify against `BalanceOf` before adding reads. | Persistent |
| `BalanceOf(Address)` | Primary token balance key used by the balance module. | Persistent |
| `Holders` | Ordered list of accounts with non-zero balances (page via `MAX_HOLDER_PAGE`). | Persistent |
| `EscrowLocked(Address)` | Portion of an account's balance locked in active escrows. | Persistent |
| `Allowance(Address, Address)` | Spending allowance granted by `owner` to `spender`. | Persistent |
| `AllowanceSpenders(Address)` | Spenders with active allowances for `owner`, in grant order. | Persistent |
| `Counter(Address)` | Monotonically increasing per-address counter. | Persistent |
| `Snapshot(u64, Address)` | Holder balance snapshot keyed by `(snapshot_id, address)`. | Persistent |

### Escrows, splits & recurring schedules

| `DataKey` variant | Description | Durability |
| --- | --- | --- |
| `Escrow(u64)` | Escrow record keyed by id for lifecycle and settlement tracking. | Persistent |
| `EscrowRecord(u32)` | Alternate/compact escrow record keyed by `u32` id. | Persistent |
| `EscrowCount` | Escrows created so far (also the next escrow id). | Persistent |
| `EscrowValueLocked(Address)` | Total token amount locked across active escrows for a token. | Persistent |
| `MultiEscrow(u64)` | Multi-beneficiary escrow keyed by id. | Persistent |
| `MultiEscrowCount` | Multi-escrows created so far (also the next id). | Persistent |
| `Dispute(u64)` | Dispute record tied to an escrow id. | Persistent |
| `Split(u64)` | Payment split configuration keyed by id. | Persistent |
| `Recurring(u64)` | Authorized recurring payment schedule keyed by id. | Persistent |
| `RecurringCount` | Recurring schedules created so far (also the next id). | Persistent |
| `RecurringHistory(u64)` | Retained execution history for a recurring schedule. | Persistent |

## TTL policy

Archived Soroban entries cannot be distinguished from never-written keys on read, so TTL bumps must cover both reads and writes.

| Helper | Applies to | Threshold | Extends by | Approx. duration (5s ledger) |
| --- | --- | --- | --- | --- |
| `bump_instance(e)` | Instance storage | `518,400` ledgers | `2,592,000` ledgers | ~30d threshold / ~150d bump |
| `bump_persistent(e, &key)` | Single persistent entry | `2,073,600` ledgers | `4,752,000` ledgers | ~120d threshold / ~275d bump |

### Operational rules

* Call `bump_instance(e)` at entry points touching instance config or supply counters so the contract itself is not archived.
* Call `bump_persistent(e, &key)` on **every read and write** of persistent entries—dormant escrows or long-lived allowances will expire if reads only bump on mutations.

## Adding a key

1. Add the variant to `DataKey` in `src/storage_types.rs` under the appropriate domain section.
2. Choose `Instance` only for bounded contract-wide settings; use `Persistent` for everything else.
3. Update the matching table in this document and add `bump_persistent` / `bump_instance` coverage at every call site.
4. If migrating or retiring an existing key (such as reconciling `Balance` vs. `BalanceOf`), document the migration path in `docs/upgrade-guide.md`.