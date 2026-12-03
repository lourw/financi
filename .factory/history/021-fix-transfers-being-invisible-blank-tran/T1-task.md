## Read first (only these; use the line ranges)
- `crates/financi-db/src/transfers.rs:1-60`, `:390-480`, `:570-600`: types, `list_transfer_reviews`, `unpair_transaction`
- `crates/financi-db/migrations/0003_transfers.sql`
- `crates/financi-db/src/categories.rs` (grep `card_payment_category`, `between_accounts_category`)
- grep `#[test]` in `crates/financi-db/src/transfers.rs` for the seeding pattern
## Do
- Failing tests first: seed two accounts, a card payment pair and a between-accounts pair, resolve so no reviews remain; assert `list_transfers` returns both pairs (one entry per pair, legs ordered out → in) and an unpaired card payment row.
- `TransferPair { out_id, in_id: Option<i64>, date, from_account, to_account: Option<String>, amount_cents, kind: String }`; SQL self-join on `transfer_pair_id` plus transfer-kind rows with no pair; exclude hidden.
- Export via `lib.rs` and add a `DbWorker` call if the worker uses a typed API.
## Constraints
- ~130 changed lines.
