## Goal
Recurring tables and `detect_recurring`.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/lib.rs:242-272`: `migrate`
- `crates/financi-db/src/queue.rs:31-62`: merchant grouping via `financi_core::parse::merchant`
## Do
- Next free numbered migration: `recurring_series(id, merchant UNIQUE, cadence_days, amount_cents, first_seen, last_seen, status CHECK IN ('auto','confirmed','ignored'))`, `recurring_members(series_id, transaction_id, PRIMARY KEY both)`.
- `src/recurring.rs::detect_recurring(conn)`: expense rows grouped by cleaned merchant; sort by date; find cadence among 7/30/91/365 days with each gap within ±20 % and ≥ 3 occurrences, amounts within ±15 % of the median (a step change of one price keeps the series); upsert series keeping `status` when not 'auto'; rebuild members.
## Verify
- Tests `src/recurring/tests.rs`: monthly, yearly, weekly, jittered, price change, irregular merchant not a series.
## Constraints
- ~150 changed lines.
