Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/mod.rs`: added `.flex_none()` to the `reports:tabs` wrapper div so the page's `v_flex` can never shrink the tab bar below its natural height (its borders were the clipped pixels).
- `crates/financi/src/ui/reports/year.rs`: `year_body`'s outer `reports-year-scroll` wrapper is now `v_flex()` (was a plain `div()`; kept `.id`, selector, `flex_1`, `min_h_0`) so its `flex_1` child — and the grid panel's `flex_1`/`min_h_0` — get a real height instead of collapsing.
- `crates/financi/src/ui/tests/reports.rs`: added `reports_tabs_paint_unclipped` (AC1 + AC2).
## Tests
- `reports_tabs_paint_unclipped` in `crates/financi/src/ui/tests/reports.rs`: opens Reports with `seed_years`, waits for `review` + `year_review`, and on both tabs asserts each tab's bounds lie fully inside `reports:tabs` and the wrapper is at least as tall as the tabs; after clicking `reports:tab:year` also asserts `reports:year-grid`'s bottom ≤ `reports:year` bottom + 0.5 px.
- Measurement (the packet's "if it passes already, measure" path): the AC assertions passed at HEAD with this fixture, so a temporary bounds probe (since removed) dumped geometry at 1200×1440 and 1200×720. Before the fix `reports:year-grid` — a `v_virtual_list` — was pinned at 32 px (header only, rows overflowing) regardless of the 603/1323 px body, confirming the plain-div wrapper starves the `flex_1` chain; after the fix it gets 458 px (720 viewport) / 1178 px (1440), bottom inside the body. `reports:tabs` holds its 32 px natural height (tab 32 px inside wrapper 32 px) with `flex_none` blocking the shrink path the spec identifies.
- `factory test crates/financi/src/ui/tests/reports.rs` PASS; `factory gate --item 27 --task 1` PASS (format, lint, test).
## Follow-ups
- AC1's bounds relation does not itself fail at HEAD with the small `seed_years` fixture at the test window sizes (the shrink needs body content taller than the viewport); the regression test pins the relation and the squashed-grid measurement confirmed the mechanism, as the spec's Assumptions line directs.
- `factory fmt` is not a command in this project; I applied the two rustfmt diffs from the gate's format log by hand (gate then PASSed on attempt 2).
