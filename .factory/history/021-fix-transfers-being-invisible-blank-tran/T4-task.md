## Read first (only these; use line ranges)
- `crates/financi/src/ui/tests/dashboard/legend_selection.rs:1-70`: `click_chart_legend` / `top_category_id` / `wait_until` patterns
- `crates/financi/src/ui/tests/dashboard/accounts.rs:7-50`: `set_include_transfers` test pattern
- `crates/financi/src/ui/tests/transfers.rs` ~:338-375: `seed_paired_transfers_and_card_payment` (`pub(super)`; seeds a between-accounts pair + a card-payment pair = 4 transfer rows, returns their ids)
- `crates/financi/src/ui/dashboard/panels/chart.rs:305-380`: legend click handler and `sync_chart_to_selection` (the stale-selection revalidation to watch)
- `crates/financi/src/ui/dashboard/actions.rs:205-240`: `set_include_transfers`
## Do
- New test `selecting_transfers_filters_table_without_include_transfers` in `crates/financi/src/ui/tests/dashboard/legend_selection.rs`:
  1. `open_shell` seeded with `seed_paired_transfers_and_card_payment` (wrap it — the seeder takes only `&Connection`). "Include transfers" is off by default: wait for the table, assert none of the 4 legs show.
  2. `set_include_transfers(true, ...)`; wait; `top_category_id(..., "Transfers")` and `click_chart_legend` to select the Transfers parent; wait until the table shows exactly those 4 rows.
  3. `set_include_transfers(false, ...)`; assert `filter.legend_selection` is still `Some(LegendSelection::Category(<transfers id>))` and the table still shows the same 4 rows (the SQL override from T3 does the filtering; its DB half is already tested).
- If toggling the flag off clears the legend selection, or the chart's stale-selection revalidation drops a transfer-category selection, make the minimal production fix that keeps a *transfer-kind* selection alive while the flag is off. Nothing more general.
- If the seed's dates fall outside the dashboard's default range, widen the range in the test (DatePreset pattern at `legend_selection.rs:49-52`).
## Constraints
- ~80 changed lines. Do not touch Categories-page files (T6).
