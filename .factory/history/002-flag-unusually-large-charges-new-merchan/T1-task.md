## Goal
`detect_flags(conn, import_id)` after every import.
## Read first (only these; use the line ranges)
- `crates/financi-db/migrations/0001_init.sql:86-95`: `flags`, `settings`
- `crates/financi-db/src/import.rs:300-330`: end of `commit_import` (transfer pairing then commit) — call detection after pairing
- `crates/financi-db/src/import.rs:580-595`: the other pairing call site (replacement path) — call there too
- `crates/financi-db/src/settings.rs:30-50`: `get`/`set`
- `crates/financi-core/src/parse.rs` (grep `pub fn merchant`)
## Do
- `src/flags.rs`: thresholds from settings with defaults (`flags.large_multiple`=3, `flags.fee_keywords`="fx fee,foreign transaction,interest,nsf,late fee,annual fee"); for the import's new non-hidden, non-transfer rows: large (amount > multiple × median of the merchant's prior expenses, or the category's when < 3), new merchant (no earlier row with that cleaned merchant), fx_fee (currency ≠ account currency if stored, or keyword match). Insert `ON CONFLICT DO NOTHING` with a `detail` text like "3.4× the usual $42.10".
## Verify
- Tests `src/flags/tests.rs`: each kind, dismissed survives re-run, re-import adds none, transfers/hidden skipped, thresholds from settings, undo import cascades.
- Full gate.
## Constraints
- ~150 changed lines.
