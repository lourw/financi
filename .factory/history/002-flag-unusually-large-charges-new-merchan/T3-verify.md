Verdict: PASS

## AC check
- AC5: ✅ `list_flags`/`set_flag_status`/`open_flag_count` exist in flags.rs, exported at lib.rs:27-29, and are reachable through `DbWorker`'s generic `call`/`call_read`/`on_db_typed` closures (same pattern as every other query; no worker.rs change needed). `Domain::Flags = 1 << 7`, `Domains::FLAGS` shorthand, `ALL = 0b1111_1111`, `sections_for` maps Flags to no section (mirrors Settings). Tests: `list_flags_newest_first_with_transaction_fields` (inserts oldest-first and asserts exact id order incl. same-date tiebreak — fails if ORDER BY breaks; checks all joined fields), `list_flags_filters_by_status_and_set_flag_status_moves_it` (filter + status moves + unknown-id error), `open_flag_count_counts_only_open_flags` (count across transitions), and `the_full_reload_covers_the_flags_domain` (ALL contains FLAGS — fails at 0b0111_1111).

## Verification run
- `factory test crates/financi-db/src/flags/tests.rs` → PASS
- `factory test crates/financi/src/ui/tests/catalog.rs` → PASS
- `factory gate --item 2 --task 3` → PASS (format, lint, test)

## Notes
- [nit] `crates/financi-db/src/flags.rs:352`: `set_flag_status` accepts any status string; invalid values are rejected only by the schema CHECK (verified present, 0001_init.sql). Fine as-is, but the error surfaced to the UI will be a raw Sqlite CHECK failure rather than a domain error.
- [nit] `crates/financi/src/ui/catalog.rs:104`: `Domains::FLAGS` is `#[allow(dead_code)]` until T4 — intentional per packet, but T4 must consume it or the allow silently persists.
- Scope: production lines ≈ packet's ~110 (flags.rs +81, catalog.rs +30, lib.rs +5); the rest is mandated tests and the catalog doc-table sync. No scope creep found. No leftover debug code.
