## Goal
Panels re-render only for changes that affect them; chart/stacked cache their derived data.
## Read first (only these; use the line ranges)
- `crates/financi/src/ui/dashboard/panels/table.rs:80-120`: subscription with `MASK = ALL`
- `crates/financi/src/ui/dashboard/panels/chart.rs:1069-1099`: subscription with `MASK = ALL`
- `crates/financi/src/ui/dashboard/panels/stacked.rs` (grep `MASK`, `subscribe`)
- `crates/financi/src/ui/dashboard/state.rs` (grep `DashboardChanges`): the change bits
- `crates/financi/src/ui/dashboard/dock.rs:364-376`: panels mounted `.cached(...)`
## Do
- Give each panel the mask of bits it reads (table: rows/filter/selection; chart: category spend/selection/filters; stacked: monthly). Add `#[cfg(test)]` render counters to TablePanel and ChartPanel.
- Chart/stacked: cache derived bar data keyed by a generation number bumped when their inputs change.
## Verify
- Add `table_panel_ignores_summary_only_changes` in `crates/financi/src/ui/tests/dashboard/dock.rs`.
- Full gate.
## Constraints
- ~130 changed lines.
