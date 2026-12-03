## Goal
Frame-budget tests for scrolling the Summary (AC3), plus the item's single full-gate run. Tests only.

## Read first (locate by grep — `perf.rs` shifted when the branch merged `factory` in T1)
- `crates/financi/src/ui/tests/perf.rs`: `report` + `const FRAME` (~49–74), `perf_rules_page_scrolls_at_1000` (~229, wheel + `report(.., FRAME)` template), `perf_summary_twenty_years` (~464, its 20-year seed — reuse it), `debug_frame_budgets` (~500, the ×10 non-ignored pattern).
- `crates/financi/src/ui/tests/dashboard/summary_scroll.rs`: the wheel helpers T1 landed.

## Do
1. `perf_summary_scrolls_twenty_years` (`#[ignore]`, next to `perf_summary_twenty_years`): 20-year summary; 8 vertical wheels inside the summary panel and 8 horizontal wheels over the month zone (aim with `debug_bounds("panel:summary")` / the month-zone selector; wheel helpers as in `summary_scroll.rs`), collect frame times, `report("frame while scrolling 20-year summary", &times, FRAME)`.
2. In `debug_frame_budgets`: a 1-year summary scroll (a few wheels each axis) with `report("debug frame, summary scroll", &times, FRAME * 10)`.

## Verify
- `factory test crates/financi/src/ui/tests/perf.rs` green, plus the ignored run of the new perf test passes locally (run it once to prove the budget holds; if the median misses `FRAME`, that is a real T1/T2 defect — report FAIL with the numbers, do not loosen the budget).
- This task, and only this task, runs the full gate: `factory gate`. It must be FULLY GREEN: T1 merged the pinned test clock (`factory` c50d069), so the old ~34 `timed out waiting for: import` failures are gone — any failure is now real and yours (or a merge slip; report it, never time out a helper).
- Commit when green: `test(dashboard): summary scroll frame budgets`.

## Constraints
- ~70 lines, only `crates/financi/src/ui/tests/perf.rs`.
