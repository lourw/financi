## Read first (only these; use the line ranges)
- `crates/financi/src/ui/dashboard_filters.rs:239-296`: Options popover (`options_popover`, three `filter_checkbox` entries; a fourth joins them)
- `crates/financi/src/ui/dashboard/load.rs:12-56` (`DashboardFilter` + `view_filter`) and `:105-217` (`DashboardData`, `load_dashboard`)
- `crates/financi/src/ui/dashboard/panels/summary.rs:263-300` (pinned columns + horizontal window), `:382-403` (pinned Total header), `:478-705` (row builder with the pinned `total_cell`)
- `crates/financi-db/src/views.rs:569-580` (`monthly_summary`)
## Do
- Option "vs last year"; the load fetches the prior-year summary for the same filter shifted 12 months (`monthly_summary` with `view_filter.from`/`.to` moved back 12 months); pinned Δ column after Total (amount, % muted; up-spend in danger colour); docs.
- Test `summary_delta_column_compares_last_year` in `crates/financi/src/ui/tests/dashboard/summary.rs`.
## Constraints
- ~140 changed lines.
- Since this packet was written, the Summary grid was virtualized (3.102 horizontal column window, 009 T2 vertical row window; `summary.rs` is now 846 lines). The Δ column must mirror how `Total` is treated: a pinned fixed-width cell built outside the horizontal month window (always built, like `total_cell` at `:591`/`:699`, and the header cell at `:394-402`), and the bottom horizontal scrollbar's inset (`right(px(20. + TOTAL_W + 8.))`) widened by the Δ column's width when it shows. The vertical row window is unaffected (rows are all-or-none).
- The prior-year fetch only runs when the option is on, and adds one extra query to the existing single `load_dashboard` trip; keep the empty-accounts early return (`load.rs:167-180`) Δ-aware (no prior-year fetch there).
