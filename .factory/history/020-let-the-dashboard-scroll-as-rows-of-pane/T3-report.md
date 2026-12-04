STATUS: done
GATE: PASS (format, lint, test — full suite)
CHANGED:
- crates/financi/src/ui/dashboard/dock_layout.rs — LAYOUT_VERSION 1 -> 2. encode_layout
  now takes the page's dock_row_heights and writes the row schema
  {version: 2, rows: [{height, panels, sizes}]} from the raw layout tree
  (dock.layout(Center), not dump): root v-split -> rows, height = slot size
  or null while flexing; each row flattened to group entries (bare name for
  a lone panel, {tabs, active} for a tab group) plus split slot widths.
  decode_layout parses serde_json::Value: v2 rebuilds the synthetic
  StackPanel/TabPanel tree (0.0 = gpui-base's flex sentinel; heights ride in
  as the v-stack sizes and are adopted by the deferred row-resize fold),
  v1 is CONVERTED — the old 2x2 tree is kept and only its root vertical
  stack's sizes are zeroed (rows flex again; arrangement survives) — any
  other version still rejects to None. Panel validation (sorted leaf names
  == PANEL_NAMES) unchanged. Reset already cleared dock_row_heights and
  re-set the default; the save now records that as two null-height rows.
- crates/financi/src/ui/tests/dashboard/dock_layout.rs — new tests
  rows_survive_restart (3rd row via new-row drop + dragged height come back
  in order at the saved heights), version_one_layout_converts_to_rows
  (stored v1 with swapped rows: converts, summary stays above chart, rows
  flex equally — not a reset), reset_restores_two_rows (reset flexes,
  stores version-2 two null-height default rows, survives restart).
  Pure-decode helpers rewritten for the v2 stored shape; empty rows /
  empty group now rejected.
- docs/ui-conventions.md — Dashboard section: row stack + page scroll,
  row-divider resizes only its row, saved format {version: 2, rows: [...]},
  v1 conversion, reset semantics.
TESTS: factory test crates/financi/src/ui/tests/dashboard/dock_layout.rs
PASS (33s); factory gate --item 20 --task 3 PASS.
FOLLOW-UPS:
- Changed lines exceed the ~150 budget (551): ~315 are the three new
  windowed tests plus the pure-test rework for the new stored shape.
- This factory build has no `factory fmt`; rustfmt diffs were applied by
  hand to pass the format check.
- encode flattens any nested split inside a row into sibling group entries
  (heights are per-row only); if T1/T2 ever produce 2-D nests with their
  own heights, the inner widths survive but inner splits do not.
