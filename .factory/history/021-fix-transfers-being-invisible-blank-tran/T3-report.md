Status: blocked
Gate: FAIL (format PASS, lint PASS, test FAIL — 34 pre-existing failures unrelated to T3)

## Changed
- `crates/financi-db/src/views.rs`: (resumed work, verified unchanged) `FilterSql` skips the transfer exclusion when the *table* query has a category selected that is (or is a child of) a transfer-kind category; aggregate queries (no table) keep excluding.
- `crates/financi/src/ui/tests/transfers.rs`: (resumed work, verified unchanged) `seed_paired_transfers_and_card_payment` is `pub(super)` for the T4 dashboard tests.
- `crates/financi/src/ui/tests/mod.rs`: temporary debug instrumentation added and fully reverted; file is byte-identical to HEAD (`git status` clean for it).

## Tests
- `selecting_a_transfer_category_overrides_the_exclusion` in `crates/financi-db/src/views.rs`: proves a selected transfer parent/child shows its legs with Include transfers off, the count agrees, and the exclusion still stands with no selection or an expense selection. `factory test crates/financi-db/src/views.rs` PASS (whole financi-db suite).
- `factory gate --item 21 --task 3`: format PASS, lint PASS, test FAIL — 34 failures, all in `financi` bin UI tests (imports, queue, rules, categories/tree, dashboard row_menu/table/layout/legend_selection), every one `timed out waiting for: import` (row_count never reaches 67).

## Blocker
The 34 gate failures are **pre-existing at HEAD and deterministic**, not caused by T3:
- Evidence 1: reverting the T3 `views.rs` hunk reproduces the identical failure set (357 passed / 34 failed, same tests).
- Evidence 2: instrumenting the wait showed the dashboard has **23** rows, not 67, after importing `fixtures/demo/amex-sep-oct.csv`.
- Root cause: date-rot time bomb. The default dashboard range is `DateRange::default()` = `DatePreset::Last3Months` (`crates/financi-db/src/settings.rs:64`), which is whole calendar months (`crates/financi-core/src/dates.rs:77`) computed from the **real clock** (`DashboardState::today()` = `Local::now()`). The fixture's 67 rows are hard-dated 2026-09-04…2026-10-15. On Dec 1 2026 the window became Oct 1–Dec 31, dropping the 44 September rows; only the 23 October rows remain, so every test asserting `row_count == 67` after this import has been failing since Dec 1.
- Fixing it (inject a fixed test clock, or re-anchor the fixture dates) touches the test harness and/or fixture generator across ~6 call sites — far outside this packet's ~0-line scope, and the packet says to report unrelated gate failures rather than widen scope. T4–T6 cannot land green on this suite until it is fixed; recommend a separate `fix` item (regression AC: the 34 tests pass on any run date).

## Follow-ups
- New bug item: make the import-based UI tests date-independent (fixed clock in tests, or generate fixture dates relative to today). Until then, `factory gate` on any branch is red as of 2026-12-01.
- T3's own deliverable is complete and green (verified resumed work matches the packet; focused test passes); it just cannot land through a red gate.
