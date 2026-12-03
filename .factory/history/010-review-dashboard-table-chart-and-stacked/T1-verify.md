Verdict: PASS

## AC check
- AC1: ✅ `table_panel_ignores_summary_only_changes` (tests/dashboard/dock.rs:301) asserts counters >0 after first paint, then a SELECTION-only event leaves the table counter flat while the chart's grows, and DATA grows the table's — non-tautological (passes only if the table mask actually excludes SELECTION). Masks verified statically: table paints only `self.table` + `dashboard_body()` (row_count/total_visible, DATA); chart paints rows/legend_selection/chart_parent/uncategorized_only — every write site of those fields emits SELECTION or DATA (actions.rs:278/329/360/597/665, chart.rs:414, summary.rs:51/64, load.rs apply→DATA). The SELECTION-driven summary grid lives only in summary.rs (summary_views_dirty consumed there), which keeps SELECTION.
- AC4: ✅ `the_chart_rebuilds_its_bars_only_when_its_inputs_change` (chart.rs:986) and `the_stacked_panel_rebuilds_its_bars_only_when_its_inputs_change` (stacked_bars.rs:747): MEASURED repaints (render counter up) with build counter flat; SELECTION rebuilds. Cache keys complete: bars_gen bumped by changed() on DATA|FILTER|SELECTION only; stacked adds stacked_measure_gen (bumped in set_stacks_plot_width) + Rc::ptr_eq on the stacks shape; theme baked via palette/muted equality; catalog color-map drift arrives with `changed(DATA)` (state.rs:686).

Gate PASS (fmt, clippy, full suite); dock.rs and chart.rs test files also run fresh (PASS 26s/22s).

## Findings
- [nit] `crates/financi/src/ui/dashboard/state.rs:692-706`: the cfg(test) pinned `today()` (2026-11-07) is beyond the packet's Do list (packet: masks + bar caches, ~130 lines; actual diff ~370 across 7 files). It matches the lessons entry on pinable "today", is test-only, documented, and date_range tests derive from `today()` so they stay consistent — but it belongs in the commit message/plan as an explicit scope addition.
- [nit] `crates/financi/src/ui/dashboard/panels/chart.rs:750`: `PieChart::new(slices.as_ref().clone())` clones the slice Vec every render (was an Rc clone of the whole before the change); ≤ palette-size vector so cheap, but the cache's Rc benefit is partly spent here.

No blocking issues: no leftover debug code, `ALL` removed with no stragglers, no tautological tests found.
