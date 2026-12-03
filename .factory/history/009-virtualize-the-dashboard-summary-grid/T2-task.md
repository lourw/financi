## Goal
Window the Summary rows vertically: build only the visible rows (+2 overscan each side) with leading/trailing spacer divs preserving the full content height, so the always-visible scrollbar extent is unchanged. Implementation only — the proving test is T4; your verification is that existing tests stay green.

## Read first (only these; use the line ranges; read the CURRENT file — it already contains T1's column window)
- `crates/financi/src/ui/dashboard/panels/summary.rs:393-404`: body `v_flex` over all `views`; row-height constants `ROW_H = 30.5` and `INCOME_ROW_H = 31.5` (two heights — the Income row is taller).
- `crates/financi/src/ui/dashboard/panels/summary.rs:580-616`: row wrapper (height per kind) and pinned `Total` cell.
- `crates/financi/src/ui/dashboard/panels/summary.rs:617-658`: `summary-vscroll` (`overflow_y_scroll`, `track_scroll(&self.summary_rows_scroll)`) and the always-visible vertical scrollbar.
- `crates/financi/src/ui/dashboard/panels/summary.rs:178-190, 625-631`: the 3.102 `bounds_probe` → `set_summary_viewport_w` pattern — copy it for height.
- `crates/financi/src/ui/tests/dashboard/summary_scroll.rs:225-245`: vertical-scroll behaviour to keep green.

## Do
1. Add `summary_viewport_h: f32` to `DashboardState` (mirror `summary_viewport_w`: default 0., set from the probe only on ≥0.5 change); extend the existing probe callback or add one reporting the `summary-vscroll` viewport height.
2. Compute `first_row`/`last_row` from `-self.summary_rows_scroll.offset().y` and `summary_viewport_h` by walking running row heights (use `INCOME_ROW_H` for the Income row, `ROW_H` otherwise, plus the `gap_1` between rows), overscan 2, clamped to `0..views.len()-1`.
3. Render: leading spacer of the heights above `first_row`, the windowed rows, trailing spacer of the heights below `last_row` — same spacer-vs-gap bookkeeping as T1's column window (see `summary.rs:278-290`). Content height must equal the unwindowed height so the scrollbar thumb size/extent is unchanged.
4. The header is built outside the body and stays as-is. The three total rows (Income/Spend/Net) are entries of `views` rendered in place — the spacer math keeps them at the same absolute positions; do NOT pin them specially.
5. Keep untouched: sticky name column, per-row month viewport sharing `summary_scroll`, `restrict_scroll_to_axis`, both scrollbar overlays, all selectors.
6. The per-frame cell counter already counts built month cells; rows outside the window must not be built at all (their cells simply never run).

## Verify
- `factory test crates/financi/src/ui/tests/dashboard/summary_scroll.rs` and `factory test crates/financi/src/ui/tests/dashboard/summary.rs` green (12/24-month grids fit the window, so behaviour is identical).
- Do NOT run the full gate (T3 runs it once).
- Pre-existing baseline: ~34 suite tests fail at HEAD with `timed out waiting for: import` — never chase them.
- Commit when green: `perf(dashboard): window summary rows vertically`.

## Constraints
- ~120 changed lines, only `summary.rs` + `state.rs` (plus the probe if it needs a height variant).
- No new tests (T4). No refactor of the row builder beyond slicing the window.
