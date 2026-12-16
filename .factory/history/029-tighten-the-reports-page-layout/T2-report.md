Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/year.rs`: `grid_panel` now sizes the panel to its rows — `.flex_none().h(px(LIST_HEADING_HEIGHT + rows * LIST_ROW_HEIGHT + 2.))` (2 px border; `rows` = summary row count, `.max(1)`), replacing `.flex_1().min_h_0()`; the fixed height also bounds the `DataList` viewport. `year_body`: `reports-year-scroll` gets `.overflow_y_scroll()` (matching `reports-monthly-scroll`), and `flex_1`/`min_h_0` came off the inner column and the `Some(review)` v_flex so the body takes its natural height and scrolls when grid + merchants exceed the viewport.
- `crates/financi/src/ui/tests/reports.rs`: added `year_grid_fits_its_rows` (after `year_review_lists_categories_with_delta`) and the `LIST_HEADING_HEIGHT`/`LIST_ROW_HEIGHT` import.
- `docs/ui-conventions.md`: Reports paragraph's Year part now states the grid `Panel` is only as tall as its rows (heading + `LIST_ROW_HEIGHT` per row, min 1, plus border) and the tab body scrolls at natural height like Monthly.
## Tests
- `year_grid_fits_its_rows` in `crates/financi/src/ui/tests/reports.rs`: with `seed_years` on the Year tab, `reports:year-merchants` top is within 24 px of the `reports:year-grid` bottom, the grid's height is at most heading + summary rows × row height (pre-change it stretched to 1178 px vs the fitted 232 px — verified failing before the fix), and the `reports:year-category:Groceries:40000` / `Coffee:5000` rows still paint.
## Follow-ups
- The packet's gap-only assertion passes even before the fix (a stretched grid still leaves merchants 13 px below it), so the test also pins the grid's fitted height against the loaded review's row count; the seed summary carries 5 rows, not 2 categories, because `monthly_summary` appends the Income/Spend/Net pseudo-rows.
- AC2's scroll clause has no wheel test (the packet's Verify didn't call for one); the scroll container is the same `overflow_y_scroll` pattern the Monthly tests exercise.
- The `None` (loading) branch keeps `panel()`'s default `flex_1` inside the natural-height column — identical to Monthly's loading branch.
