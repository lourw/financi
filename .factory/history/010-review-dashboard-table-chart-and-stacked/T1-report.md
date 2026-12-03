Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/dashboard/state.rs` (this round): pinned `DashboardState::today()` to 2026-11-07 under `#[cfg(test)]` (production keeps the wall clock). This is the lesson's "pinable today": the demo fixtures (Sep 1 - Nov 6, 2026) no longer drift out of the default *Last 3 months* range. Proven pre-existing: at base commit 5b7dc18 the same 35 tests fail (`left: 23, right: 67` == exactly the fixture's Oct-posted row count; December's Last3Months = Oct 1 - Dec 31).
- Carried in from the previous attempt (committed, verified complete here): per-panel subscription masks in `panels/table.rs` (DATA|FILTER|MEASURED), `panels/chart.rs` (DATA|SELECTION|MEASURED), `DashboardChanges::ALL` removed; `bars_gen`/`stacked_measure_gen` generations bumped in `DashboardState::changed`; `ChartBarsCache` + `chart_bars_cached` and `StackedColsCache` + `stacked_cols_cached` keyed on the generations, theme colours and (stacked) `Rc::ptr_eq` on the shaped months; `#[cfg(test)]` render counters on TablePanel/ChartPanel and build counters on both caches; four fixture tests that wrote `chart_rows` with a bare `cx.notify()` now report `changed(DATA)` like a load does.
## Tests
- `table_panel_ignores_summary_only_changes` in `ui/tests/dashboard/dock.rs`: a SELECTION-only change leaves the table panel's render counter alone while the chart's advances; DATA repaints the table.
- `the_chart_rebuilds_its_bars_only_when_its_inputs_change` in `ui/tests/dashboard/chart.rs`: a MEASURED repaint bumps the chart render counter but not the bars build counter; a SELECTION change bumps both.
- `the_stacked_panel_rebuilds_its_bars_only_when_its_inputs_change` in `ui/tests/dashboard/stacked_bars.rs`: same proof for the stacked columns.
- Full suite green: 399 passed, 0 failed (35 calendar-drift failures resolved by the pinned clock).
## Follow-ups
- The pinned test clock is the lesson-prescribed stopgap; the durable fix for the import-flow tests (queue/rules/imports/panel_lifecycle, ~35 tests) is to switch them to `change_date_preset(AllTime)` like the dashboard fixture tests already do, so they don't depend on the pin's date choice.
- TablePanel/ChartPanel render counters prove AC1; a render counter for the stacked/summary panels was not added (their masks were already narrow at base; the AC's counter test names the table).
