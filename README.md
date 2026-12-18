# veritix-contract

Soroban smart contract for VeriTix payments. `VeriTixPay` combines a SEP-41-style token (`VTX`) with ticket-payment primitives: single and multi-beneficiary escrows, disputes, recurring schedules, and payment splits.

## Architecture & modules

| Module | Purpose | Contract surface status |
| --- | --- | --- |
| `admin`, `control`, `authorization`, `whitelist` | Two-step admin transfers, pause/freeze flags, allowlists, compliance gates | Partly exposed |
| `balance`, `allowance`, `metadata` | Balances, holder paging (`MAX_HOLDER_PAGE`), allowances, token metadata | Balances and metadata exposed |
| `escrow`, `multi_escrow` | Single and multi-beneficiary escrow lifecycle and settlement | Exposed |
| `dispute` | Escrow dispute resolution and arbiter workflows | Exposed |
| `recurring`, `splitter` | Recurring payment schedules and split distributions | Recurring exposed; splitter in progress |

Reference docs:

* `docs/architecture.md` — contract boundaries and module responsibilities
* `docs/storage-layout.md` — single `DataKey` enum, durability tiers, and TTL rules
* `docs/upgrade-guide.md` — key migrations and storage compatibility

## Prerequisites

Install the pinned toolchain (configured in `rust-toolchain.toml`) and the Soroban Wasm target:

```bash
rustup target add wasm32v1-none

```

## Local workflow & Make targets

Run the standard pre-PR verification sequence before pushing:

```bash
make preflight && make fmt-check && make lint && make test

```

| Target | Description |
| --- | --- |
| `make preflight` | Verify the pinned Rust toolchain and `wasm32v1-none` target |
| `make build` | Compile for the host target |
| `make test` | Execute unit and contract harness tests |
| `make fmt` / `make fmt-check` | Format source files / verify `rustfmt` compliance |
| `make lint` | Run Clippy with `-D warnings` |
| `make wasm` | Build and optimize the Wasm artifact |
| `make install-hooks` | Install repository Git hooks (formatting, lint, and hygiene checks) |

## Contributing & security

* Contribution guidelines: `CONTRIBUTING.md`
* Vulnerability reporting and disclosures: `SECURITY.md`
* License: Apache-2.0 (`LICENSE`)