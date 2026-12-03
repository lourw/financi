## Problem
The dashboard Summary panel isn't virtualized: a vertical `overflow_y_scroll` of every
category row, each row its own `overflow_x_scroll` sharing one handle
(`crates/financi/src/ui/dashboard/panels/summary.rs:228-239, 315-532`). At ~80 rows × up to
240 months that's ~19 000 stateful cells (each a `format!` id, a click listener and a
layout node) rebuilt on every scroll tick. It's the most likely cause of the remaining
dashboard lag, and no perf test scrolls it.

## Acceptance criteria
- **AC1**: only the visible rows and visible month columns (plus a small overscan) are built per frame; at 80 rows × 240 months a frame builds well under 2 000 cells (a `#[cfg(test)]` counter of cells built per frame proves it)
- **AC2**: behaviour is unchanged: the sticky label column, the shared horizontal scroll of all rows, vertical and horizontal scrollbars (always shown), clicking a cell selects that category/month, totals rows, existing summary and summary_scroll tests pass
- **AC3**: an ignored perf test `perf_summary_scrolls_twenty_years` wheels the 20-year summary vertically and horizontally and asserts the median frame under `FRAME`; `debug_frame_budgets` covers a 1-year scroll at ×10

## Out of scope
- Changing summary data, formatting, or layout look
