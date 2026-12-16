## Goal
No stretched empty grid panel; the body scrolls instead.
## Read first (only these)
- `crates/financi/src/ui/reports/year.rs (year_body, grid_panel)`.
- `crates/financi/src/ui/widgets.rs:137-150`: `LIST_HEADING_HEIGHT`, `LIST_ROW_HEIGHT`.
- `crates/financi/src/ui/widgets.rs (panel)`: `panel` is `flex_1 min_h_0` by default.
- `crates/financi/src/ui/tests/reports.rs:201-283`: `seed_years` and the year test.
## Do
1. In `grid_panel`, replace `.flex_1().min_h_0()` with `.flex_none().h(px(LIST_HEADING_HEIGHT + rows * LIST_ROW_HEIGHT + 2.))` (2 px for the panel border; `rows` = summary row count, at least 1).
2. In `year_body`, make the outer `reports-year-scroll` element scroll (`.overflow_y_scroll()`) and drop `flex_1`/`min_h_0` from the inner column and the `Some(review)` v_flex so content takes its natural height.
3. If the DataList needs a bounded parent to paint, keep the fixed height from step 1 (it gives one).
4. Update the Year part of the *Reports* paragraph in `docs/ui-conventions.md`.
## Verify
- Add `#[gpui::test] fn year_grid_fits_its_rows` in `crates/financi/src/ui/tests/reports.rs` using `seed_years`: on the Year tab, `reports:year-merchants` top − `reports:year-grid` bottom ≤ 24 px; every `reports:year-category:*` row selector the existing year test asserts still paints.
## Constraints
- ≤60 changed lines; don't change the exports.
