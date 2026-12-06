## Read first (only these; use the line ranges)
- `crates/financi-db/migrations/0001_init.sql`: `transactions`
- `crates/financi-db/src/overrides.rs` (grep `pub fn`): per-transaction write pattern
- `crates/financi-db/src/export.rs` (grep table list), `crates/financi-db/tests/restore.rs:1-80`
- `crates/financi-db/src/import.rs` (grep `row_hash`, `ON CONFLICT`): ensure re-import keeps notes
## Do
- Next free numbered migration; `src/tags.rs`; export/restore; tests (round-trip, re-import keeps note/tags, totals).
## Constraints
- ~150 changed lines.
