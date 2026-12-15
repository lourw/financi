## Goal
The tab bar paints at its natural height on both tabs and the Year body lays out as a flex column.
## Read first (only these)
- `crates/financi/src/ui/reports/mod.rs (Render for ReportsPage)`: the tabs wrapper `div().debug_selector(|| "reports:tabs")`.
- `crates/financi/src/ui/reports/year.rs (year_body)`: the `reports-year-scroll` div at the end.
- `crates/financi/src/ui/tests/reports.rs:150-192`: `seed_years` and `year_review_lists_categories_with_delta` (the fixture and open/settle pattern to copy).
- `crates/financi/src/ui/tests/categories/layout.rs:9-52`: how `bounds(cx, handle, "<selector>")` measures elements.
## Do
1. First write the test (below) and run it to see it fail (confirms the cause). If it passes already, measure what is clipped instead (print the bounds) and fix that.
2. In `mod.rs`, add `.flex_none()` to the `reports:tabs` wrapper div.
3. In `year.rs (year_body)`, make the outer `reports-year-scroll` div a flex column (`v_flex()` instead of `div()`, keep `.id`, selector, `flex_1`, `min_h_0`) so its `flex_1` child gets a real height.
## Verify
- Add `#[gpui::test] fn reports_tabs_paint_unclipped` in `crates/financi/src/ui/tests/reports.rs`: open the shell with `seed_years`, go to `Page::Reports`, wait for `review` and `year_review` to load, `settle`; assert AC1 on the Monthly tab; click `reports:tab:year`, settle, assert AC1 again plus AC2 (`reports:year-grid` bottom ≤ `reports:year` bottom + 0.5 px).
- `scripts/test-focused.sh crates/financi/src/ui/tests/reports.rs`, then the gate.
## Constraints
- ~40 lines across 3 files. Don't restyle cards or change texts.
