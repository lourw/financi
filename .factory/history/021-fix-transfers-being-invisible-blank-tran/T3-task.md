## Context
The code for this task is **already in the worktree, uncommitted — do not rewrite it**. The previous attempt finished the DB half before running out of budget:
- `crates/financi-db/src/views.rs` ~:183-201: `FilterSql` now skips the transfer exclusion when the *table* query has a category selected that is (or is a child of) a transfer-kind category; the aggregate queries (which pass no table) keep excluding. Unit test `selecting_a_transfer_category_overrides_the_exclusion` at the end of the file's `mod tests`.
- `crates/financi/src/ui/tests/transfers.rs` ~:341: `seed_paired_transfers_and_card_payment` is now `pub(super)` so the dashboard tests (T4) can use it. Keep that.

## Do
- Read `crates/financi-db/src/views.rs:180-205` and the new test; confirm they match the description above.
- Run `factory test crates/financi-db/src/views.rs` (passed at rescope time), then `factory gate`.
- Only fix what fails. Add no UI changes — the dashboard and Categories work lives in T4-T6.

## Constraints
- ~0 new lines; this task verifies and lands existing work. If the gate fails for an unrelated reason, report it instead of widening scope.
