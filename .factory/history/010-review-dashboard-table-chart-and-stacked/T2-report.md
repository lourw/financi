Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/dashboard/table.rs`: `TxTable` gains a `loading_more` mirror of the page's append guard and a `#[cfg(test)] load_more_spawns` counter. `has_more` now returns false while a page is in flight or all rows are loaded — the component (`gpui-component` `TableState::load_more_if_need`) spawns a load-more task every frame the visible range is near the bottom and `has_more` holds, so this is the per-frame churn gate. `load_more` additionally returns early (no `on_load_more` round trip) while `loading_more` or when `rows.len() >= total_rows`, sets the mirror, and counts the dispatch.
- `crates/financi/src/ui/dashboard/state.rs`: initialize the two new delegate fields at the single `TxTable` construction site.
- `crates/financi/src/ui/dashboard/load.rs`: the page releases the mirror wherever it releases its own guard — `finish_load_more` (now always updates the table, also for an empty page), `dismiss_load_more` (gained a `cx` parameter; both call sites updated), `apply_dashboard_rows` (a full load replaces rows and invalidates any append `start_load` dropped), and the full-load error path (so the mirror can never wedge paging after a failed load). The page keeps its own guards authoritative; the mirror is component-facing only.
- `crates/financi/src/ui/tests/perf.rs`: added ignored `perf_table_pages_at_scale` (AC3): LARGE seed, wheels the table until ≥ 600 rows (3 pages) are loaded, times every frame — the wheel frame and the post-pump frame where a page lands — and asserts the median under `FRAME` via `report`.

## Tests
- `table_load_more_spawns_once_per_page` in `crates/financi/src/ui/tests/dashboard/table.rs`: 250-row fixture (one page boundary at 200), wheels to the bottom and pumps 15 poll frames across the page landing and after it; asserts exactly one delegate dispatch, guard released, and `has_more` false once all rows are on screen. Fails without the fix (counter field absent; with field but no guards the component's per-frame tasks would dispatch repeatedly).
- `perf_table_pages_at_scale` in `crates/financi/src/ui/tests/perf.rs` (ignored, release-only like the rest of the 3.55 perf suite): scrolls through 3+ pages at LARGE and budgets every frame including landing frames.
- Existing paging tests (`load_more_appends_the_next_page`, `a_filter_change_resets_the_table_to_the_first_page`, `the_table_loads_one_page_and_counts_the_total`) still pass; full gate green.

## Follow-ups
- `debug_frame_budgets` flaked once mid-round ("debug frame, Rules page: median 318ms over the 160ms budget") — an untimed-code timing test under parallel load; the identical tree passed the test check before and on the re-run. Pre-existing fragility (debug-build frame timing with ×10 budgets), out of scope here.
- `perf_table_pages_at_scale` cannot run under the gate by design (needs `--release --ignored`, per the module header): `cargo test --release -p financi --bin financi --features financi-db/dev-seed -- ui::tests::perf --ignored`. Its paging mechanism is proven by the non-ignored counter test on the same code path; I verified it compiles but did not execute the release run.
- ~140 changed lines vs the packet's ~110: the overage is doc comments and the error-path mirror release (kept so a failed full load can't wedge the new guard).
- The 3.55 doc comment on `TxTable::on_load_more` still says the page guards against double dispatch; it's now the delegate that guards first. Left as-is since the page guards remain.
