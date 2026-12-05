Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/imports.rs`:
  - AC2: `ImportHistoryTable` now caches `cells: Vec<HistoryRowCells>` (five `SharedString`s per row), built once in the new `set_rows`/`row_cells` pair (the dashboard table's 3.85 pattern); `render_td` clones a `SharedString` instead of re-formatting per paint. `ImportsPage::apply` loads history through `set_rows`. Test-only `#[cfg(test)] cells_built` counter mirrors the dashboard's (the `cfg(test)` gate is required or the bin target hits `field is never read`).
  - AC3: the near-match line moved to `Self::near_match_row` (inline and virtual paths share it); a review over `NEAR_MATCHES_VIRTUAL` (50) renders through the shared virtualized `DataList` — hidden heading, per-row `imports:near-match:{source_line}-{existing_id}` selectors, viewport capped at `NEAR_MATCH_LIST_ROWS` (8) rows — so a huge plan builds only the visible rows. Reviews of 50 or fewer keep the 4.3 inline list unchanged.
- `crates/financi/src/ui/tests/imports/mod.rs`: register the `scroll_cost` test module.
- `crates/financi/src/ui/tests/imports/scroll_cost.rs`: new (from the interrupted round; finished this round).

Fixes to the interrupted attempt this round: `#[cfg(test)]` on `cells_built` (clippy dead-code on the bin target), redundant closure in the test, and rustfmt's exact line shapes (collapsed `on_click`/`let same` lines, `format!` join, `side("new", …)` kept split).

## Tests
- `history_cells_are_built_once_per_load_and_never_per_repaint` in `ui/tests/imports/scroll_cost.rs`: proves AC2 — the first load builds cells once, a repaint builds none, a re-load bumps the counter exactly once.
- `a_long_near_match_list_renders_through_the_virtual_list` in `ui/tests/imports/scroll_cost.rs`: proves AC3 — 40 pairs stay inline (`imports:near-list` absent), 80 pairs draw the virtual list with row 0 built and row 79 never built.
- Full `factory gate --item 15 --task 2`: format, lint, full test suite (including the existing `ui/tests/imports/`) all pass.

## Follow-ups
- The virtual review passes two decorative `DataCol`s because `DataList` requires columns; a first-class single-column row mode would express it better.
- `NEAR_MATCH_LIST_ROWS` (8) is a page-fit choice the packet didn't dictate; `docs/ui-conventions.md` was not touched since no existing component entry covers the review viewport.
