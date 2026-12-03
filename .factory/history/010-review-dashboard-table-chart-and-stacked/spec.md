## Problem
Dashboard performance improved, and the user wants each dashboard component reviewed.
Known issues: the transactions `DataTable` grows without bound as pages append and is only
perf-tested at one year without ever paging; gpui-kit's `load_more_if_need` re-spawns a
task every frame while near the bottom (guarded only by `loading_more`); `TablePanel` and
`ChartPanel` subscribe to dashboard changes with `MASK = ALL`
(`dashboard/panels/table.rs:99`, `panels/chart.rs:986`), so unrelated changes re-render them.

## Acceptance criteria
- **AC1**: each dock panel (table, chart, stacked, summary) subscribes only to the `DashboardChanges` bits it renders; a test proves a change to one panel's data (e.g. summary-only) doesn't re-render the table panel (render counter)
- **AC2**: scrolling the transactions table to the bottom at LARGE scale triggers exactly one `load_more` per page boundary (no per-frame task spawn while one is in flight or when all rows are loaded)
- **AC3**: an ignored perf test `perf_table_pages_at_scale` scrolls the table through at least 3 pages at LARGE scale and asserts the median frame under `FRAME`, including frames where a page lands
- **AC4**: the chart and stacked panels rebuild their bar data only when their inputs change, not on unrelated re-renders (build counter test)

## Out of scope
- Summary virtualization (separate item); new dashboard features
