## Goal
One new test proving the vertical row window: at 80 rows the per-frame cell count stays far below the full grid, and far-away rows do not paint. Tests only — one concern: proving T2.

## Read first (only these; use the line ranges)
- `crates/financi/src/ui/tests/dashboard/summary_scroll.rs`: `summary_builds_only_visible_columns` (T1's test, near the end of the file — grep it; copy its structure: open, seed, pump frames until the probe lands, assert on `summary_cells_built()`, use `painted()` for windowed-in/out checks).
- `crates/financi/src/ui/tests/dashboard/summary_scroll.rs:7-45`: `seed_summary_months` (8 parents) — you need ~80 spend parents; write a local `seed_summary_rows(conn, n_parents, months)` following it, 1 spend per parent per month.
- `crates/financi/src/ui/dashboard/panels/summary.rs:17-27`: the `summary_cells_built()` counter.

## Do
Add `summary_builds_only_visible_rows` to `crates/financi/src/ui/tests/dashboard/summary_scroll.rs`:
- Seed 80 spend parents over 24 months; open the dashboard, all-time preset; pump frames until rows are non-empty.
- Assert `summary_cells_built() < 40 * 30` on a settled frame (80 rows × 24 months unwindowed is far more; AC1's 80-rows target).
- At the top: a bottom-row cell (e.g. row 79's first-month selector) does NOT paint while row 0's does; wheel down inside `dashboard:summary-scroll` (follow the wheel loops in `summary_builds_only_visible_columns`; wheel until the handle parks) and assert the reverse, with the count still `< 40 * 30` every settled frame on the way.
- Reuse existing helpers (`open_shell_on_file`, `set_all_time_covering`, `wait_until`, `draw_frame`, `wheel`, `viewport_centre`, `painted`, `bounds`); no new helpers unless a two-liner.

## Verify
- `factory test crates/financi/src/ui/tests/dashboard/summary_scroll.rs` green (all tests in the file, old and new).
- Do NOT run the full gate (T3 runs it once). The suite has no baseline failures since T1 merged the pinned test clock — any failure elsewhere is real; report it, never chase a timeout away.
- Commit when green: `test(dashboard): summary row window count`.

## Constraints
- ~90 lines, only `summary_scroll.rs`. Do not touch panel code — if the test exposes a T2 defect, report FAIL with the symptom instead of fixing the panel.
