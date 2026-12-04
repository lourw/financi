## Base note
After T4/T5 the branch is the current factory tip + the 017 clock pin + the committed
row-stack (`dashboard:dock-scroller`, `dock_row_heights`, per-row resize). Files grew and
line numbers moved: locate code by grep anchor, not by old line numbers.

## Read first (grep anchors, then ~60-line windows)
- `crates/financi/src/ui/dashboard/dock.rs`: the frame struct, tab-bar drag handle, drop
  indicator and drag preview — grep for `drop`, `drag`, `indicator`; the row stack and
  `apply_row_resize` are now at the end of the split renderer.
- `crates/financi/src/ui/tests/dashboard/dock.rs`: an existing drag-to-split test to copy
  the drag mechanics from.
## Do
- Drop on a row's left/right edge inserts the panel there (refuse a 4th with no indicator); a "Drop here for a new row" zone (`dashboard:new-row-drop`) after the last row while dragging; empty rows are removed (and their `dock_row_heights` entry with them).
- Tests: `drag_panel_to_new_row`, `row_disappears_when_emptied`, `fourth_panel_refused`.
## Constraints
- ~150 changed lines.
