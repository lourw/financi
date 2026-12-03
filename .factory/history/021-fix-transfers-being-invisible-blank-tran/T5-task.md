## Read first (only these; use line ranges)
- `crates/financi-db/src/views.rs:278-380`: `list_transactions_filtered`, `TxTableFilter`, the `TransactionRow` mapping; the join comment ~:381 notes a selected `category_id` already matches the category *and its children*
- `crates/financi-db/src/views.rs` `mod tests` helpers: grep `fn range`, `fn add_txn`, `fn create_parent` (~:900-970) for the seeding pattern
- `crates/financi-db/src/worker.rs` (grep `on_db`): if the UI calls queries through closures, no worker change is needed
## Do
- Add `list_category_transactions(conn, category_id: i64, limit: i64) -> Vec<TransactionRow>` in `crates/financi-db/src/views.rs`: every *non-hidden* row of the category and its children, all dates and accounts, newest first (`posted_date DESC`, tie-break `id DESC`), capped at `limit`. Prefer composing the existing SELECT/joins — reuse `list_transactions_filtered` with an all-time/all-accounts filter if it fits exactly; otherwise a small dedicated query reusing the same row mapping. Export whatever the UI needs via `lib.rs` following how `list_transfers` was exported (T1).
- Unit tests (in views.rs `mod tests`, or a sibling file if it grows): a parent selection includes its children's rows; hidden rows excluded; newest-first order; limit respected.
## Constraints
- ~120 changed lines. No UI changes.
