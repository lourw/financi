## Problem
On the Dashboard, dragging a panel's title onto the top or bottom half of another panel's content splits that group vertically inside its row. The row keeps its old height, so the two stacked panels (each with a 160–200 px minimum frame) don't fit: their frames overflow the row and paint over the row below, and the dashboard turns into a mess.
## Repro
1. Open the Dashboard at 1200×720 (default layout: Chart | Monthly bars, Summary | Transactions, Forecast).
2. Drag the Summary title onto the lower part of the Chart panel's content (below its middle, near the centre horizontally).
3. The Chart and Summary frames now stack inside the top row; their frames overlap the Monthly bars / second row frames.
## Expected
The row grows to fit every panel at least at its minimum height (the page scrolls, as with a row-divider drag); no frames overlap.
## Actual
The move's split sizes are adopted as they are (`apply_row_resize`, non-drag branch `next = cur`), so a row can sit below its `subtree_min` and its panels overflow.
## Suspected area
- `crates/financi/src/ui/dashboard/dock.rs (apply_row_resize)`: the `else { cur }` branch, and the early return while sizes are unmeasured.
- `crates/financi/src/ui/dashboard/dock.rs (subtree_min)`: already sums a nested vertical split's minimums.
- `crates/financi/src/ui/dashboard/dock.rs (clamp_min_sizes, clamp_sizes)`: conserve the split total, so they can't grow the row stack.
## Acceptance criteria
- **AC1**: A regression test reproduces the bug and passes after the fix: after dropping the Summary title on the bottom half of the Chart content at 1200×720, no two `panel:*` frames (chart, stacked, summary, table, forecast) intersect by more than 1 px, and every panel frame's height is ≥ its minimum (`panel_min`).
- **AC2**: After that drop, the row holding Chart and Summary is at least the sum of their minimum frame heights and the dock's scroll content grows by the difference (the row below keeps its height).
## Out of scope
- Changing which drops are allowed or the drop indicators.
- Tab drops (title onto title), which already work.
## Assumptions
- Growing the row (page gets taller, scrollbar appears) is the desired fix rather than refusing top/bottom drops.
