Status: done
Gate: SKIP (packet: T3 runs the full gate once; focused tests only)

## Changed
- `crates/financi/src/ui/dashboard/state.rs`: added `summary_viewport_h: f32` to `DashboardState` (default 0., mirrors `summary_viewport_w` from T1).
- `crates/financi/src/ui/dashboard/panels/summary.rs`:
  - `set_summary_viewport_h`: reads the `summary_rows_scroll` handle's viewport height, notify-on-≥0.5-change, mirroring the width setter; wired into the existing 3.102 `bounds_probe` callback alongside `set_summary_viewport_w`.
  - Row window: builds `row_tops` from the pinned row heights (`ROW_H`/`INCOME_ROW_H`, body `v_flex` lays rows flush — the scroller's `gap_1` is only the header→body gap), computes `first_row`/`last_row` from `-summary_rows_scroll.offset().y` clamped to `[0, body_h - viewport_h]` with overscan 2, then renders leading/trailing fixed-height spacer divs around the windowed rows. Content height equals the unwindowed height, so the always-visible vertical scrollbar's thumb size/extent are unchanged.
  - Rows outside the window are filtered out before building, so their month cells never run (never reach the 3.102 cell counter). Header, sticky name column, shared `summary_scroll` month viewports, both scrollbar overlays, selectors, and the in-place Income/Spend/Net total rows untouched.

## Tests
- `factory test crates/financi/src/ui/tests/dashboard/summary_scroll.rs`: PASS (26s) — includes the vertical-scroll behaviour tests (scroll-to-row, scrollbar extent) that prove the spacer math keeps offsets identical to unwindowed.
- `factory test crates/financi/src/ui/tests/dashboard/summary.rs`: PASS (22s) — grid/selection/summary behaviour unchanged at 12/24-month grids.
- No new tests per packet (the proving cell-count test at 80×240 is T4).

## Notes
- FIX round: continued from the interrupted attempt's uncommitted changes; reviewed them (spacer-vs-gap bookkeeping, offset sign convention, and clamping all match T1's column window), re-verified both suites green, and committed as `e0e31b7 perf(dashboard): window summary rows vertically` (2 files, +145/−43 — within the ~120-line budget for net new logic).
- Formatting was verified in the prior attempt via rustfmt (applied its 3 hunks) and no edits were made after; full fmt/lint runs at T3's gate.

## Follow-ups
- None. The cell-built-per-frame proving test is explicitly T4's scope.
