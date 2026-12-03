## Goal
Make the full gate green again on any run date. 35 page tests (imports/, queue/, rules/, categories/, dashboard/) time out in `wait_until` on dashboard counts ("import", "67 rows", …) because the dashboard's **default date range is `DateRange::Preset(DatePreset::Last3Months)` relative to `Local::now()`** (`crates/financi-db/src/settings.rs:62-66`, `crates/financi-core/src/dates.rs:71-84`) while the demo fixtures are fixed at Sep–Nov 2026 — since 2026-12-01 the window excludes fixture rows, so counts never reach the expected values. This is a test-fixture rot, NOT a product bug and NOT related to the DataList work.

## Read first (only these; use the line ranges)
- `crates/financi-db/src/settings.rs:57-66` (`DateRange::default` = Last3Months) and `:139-151` (`date_range` / `set_date_range`, key `ui.date_range`)
- `crates/financi-core/src/dates.rs:71-84` (`preset_range` is relative to `today`)
- `crates/financi/src/ui/tests/mod.rs:68-130` (`open_shell`, `open_shell_with_conn`) and `:1222-1258` (`import_and_top_merchant`, the `wait_until(cx, "import", … row_count == 67)` site)

## Do
- For every failing test's setup path, seed the persisted dashboard range into the test DB **before opening the shell**: `financi_db::settings::set_date_range(&conn, &DateRange::Preset(DatePreset::AllTime))` (the dashboard loads `ui.date_range` on its first load, so an AllTime seed makes every fixture row visible on any run date).
- Seed in the per-file setup helpers that open a shell AND import demo fixtures (shared ones in `crates/financi/src/ui/tests/mod.rs` plus the direct `wait_until(cx, "import", …)` sites in `tests/rules.rs:27`, `tests/queue.rs:70`, `tests/imports/undo.rs:29,91`, `tests/categories/tree.rs:148`, and each other failing test's opener). Do NOT seed unconditionally inside the plain `open_shell` path: tests that assert a fresh launch shows `DateRange::default()` (`tests/dashboard/global_filters.rs:397,403,455`) pass today and must keep passing — they don't import fixtures, so leave them unseeded.
- Production code is untouched: no change to `DateRange::default()`, the dashboard, the fixtures, or any selector.

## Verify
- `factory gate` fully green (fmt + clippy + whole suite). Iterate: run the gate, for each remaining failure seed its setup the same way.

## Constraints
- Test files under `crates/financi/src/ui/tests/` only, ~40 lines. No production, fixture, or selector changes.
