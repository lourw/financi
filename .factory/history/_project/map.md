## Stack
Rust 2024 workspace (toolchain pinned in `mise.toml`), SQLite via rusqlite, GPUI desktop UI
with gpui-component ("gpui-kit"). Single-user offline finance app: imports Amex/Simplii CSV
exports into SQLite and shows spending. Product requirements: `plan.md`.

## Layout
- `crates/financi-core/`: GPUI/DB-free logic. `raw` (`RawFile`, `read_raw_file`), `parse`
  (cents, dates, merchant cleaning), `dates`, `rules` (`CompiledRules`, `pick_category`,
  `winning_rule`), `StatementParser` trait, `row_hash`.
- `crates/financi-parsers/`: `amex`, `simplii`; registry `all()`, `detect()`, `by_id()`.
  Tests: `tests/*_fixtures.rs`, fixtures in `tests/fixtures/`.
- `crates/financi-db/`: everything SQL. `src/lib.rs` (`open`, `open_in_memory`, `migrate`),
  one module per domain: `accounts categories rules overrides queue import transfers views
  settings export master_csv repair undo`, `worker.rs` (`DbWorker`), `seed.rs` (feature
  `dev-seed`). Migrations `migrations/0001`–`0007` (0001 frozen; add new numbered files).
  Integration tests in `tests/` (`import.rs`, `export.rs`, `restore.rs`, `acceptance.rs`,
  `perf_scale.rs`, `undo.rs`).
- `crates/financi-db/src/views.rs`: dashboard queries. `ViewFilter` / `ViewNarrow` /
  `TxTableFilter`, shared WHERE builder `FilterSql`, `list_transactions_filtered`,
  `list_transactions_page`, `spend_by_category`, `monthly_summary`, `dashboard`.
- `crates/financi/src/flow.rs`: GPUI-free helpers (formatting, import flow), unit-tested.
- `crates/financi/src/ui/`: GPUI views. `mod.rs` = `Shell` (window root, pages, toasts),
  `sidebar.rs`, `page.rs`, `widgets.rs` (shared components: `DataList` — the virtualized
  list + `DataListCache` — `InlineForm`, ...), `catalog.rs` (change domains / reload
  wiring), one module per page: `imports.rs`,
  `queue.rs`, `transfers.rs`, `categories/`, `rules/`, `dashboard/` (dock: `dock.rs`,
  `dock_layout.rs`, panels in `dashboard/panels/{chart,stacked,summary,table}.rs`).
- `crates/financi/src/ui/tests/`: headless UI tests, one module per page (or a directory
  split by feature, e.g. `tests/dashboard/*.rs`); shared helpers in `tests/mod.rs`.
- `fixtures/demo/`: synthetic exports + `expected.json` reference totals.
- `docs/ui-conventions.md`: design system (tokens, components, page patterns). `docs/gpui.md`:
  GPUI architecture, practices, pitfalls. Read both ONLY for UI tasks.

## Key patterns (copy these)
- New dashboard query: follow `crates/financi-db/src/views.rs` (`monthly_summary`,
  `spend_by_category`) built on `FilterSql`, so every dashboard filter applies; tests next
  to the existing ones (`views.rs` `mod tests`; new big blocks go in a sibling file).
- Settings key/value: `crates/financi-db/src/settings.rs` (`get`, `set`, `dashboard_layout`).
- New migration: next number in `crates/financi-db/migrations/`, registered in `migrate`
  (`crates/financi-db/src/lib.rs`).
- New parser: copy `crates/financi-parsers/src/amex.rs` + its fixture test.
- UI DB access: always through `DbWorker` (`crates/financi-db/src/worker.rs`), never a
  `Connection` in view code.
- UI DB write the user should be able to take back: run it through `on_db_undoable`
  (`ui/widgets.rs`) so it journals as one undo action (`crates/financi-db/src/undo.rs`)
  for the toast Undo button and Ctrl+Z.
- New dashboard panel: an entity like `ui/dashboard/panels/stacked.rs`, registered in the dock layout (`ui/dashboard/dock_layout.rs`).
- New sidebar page: copy `ui/transfers.rs` + `ui/tests/transfers.rs`; nav in `ui/sidebar.rs`.
- Element ids follow `page:thing:id` (enforced by `selectors_follow_the_page_thing_id_pattern`
  in `ui/tests/mod.rs`); button labels never end in an ellipsis.

## Testing
- `cargo test --workspace --features financi-db/dev-seed`. Unit tests live in a sibling
  module file (`src/x.rs` declares `#[cfg(test)] mod tests;`, tests in `src/x/tests.rs`),
  not a large inline block.
- DB tests use `financi_db::open_in_memory()` + synthetic rows; `seed.rs` for bigger data.
- UI tests: `#[gpui::test]` with helpers `open_shell`, `open_shell_with_conn`, `wait_idle`,
  `click`, `bounds`, `draw_frame`, `import_demo_file` from `ui/tests/mod.rs`.
- Parser tests: synthetic CSV under `tests/fixtures/`. Never commit real bank data.
- `scripts/test-focused.sh <file>` runs one crate's lib/bin tests or one integration test.

## Don't read
- `target/`, `.factory/`, `.cache/`, `Cargo.lock`, `spikes/`, `assets/icon/png/`
- whole fixture CSVs (`fixtures/demo/*.csv`, `crates/financi-parsers/tests/fixtures/`)
- `crates/financi/src/ui/tests/rules.rs` and `crates/financi-db/src/views.rs` whole (2-3k
  lines): grep, then read ranges
- `plan.md` whole: grep the section you need