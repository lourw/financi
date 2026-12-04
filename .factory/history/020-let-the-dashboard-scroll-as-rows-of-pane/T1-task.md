## Goal
Land the uncommitted work-in-progress already in this worktree: the vertically scrolling
row stack (default two rows, per-row divider resize that grows the page, always-on
scrollbar). It was verified green by the overseer on 2026-12-03: `factory test
crates/financi/src/ui/tests/dashboard/dock.rs` compiles the crate and passes all 15
dock/dock_layout tests, including the two AC tests
`dashboard_rows_scroll_when_taller_than_viewport` and
`resizing_a_row_changes_only_its_height`. Do NOT redesign or rewrite. Remaining work is
format, lint, gate, commit.

## State (verify first)
`git status --short` must show exactly: modified `ui/dashboard/dock.rs`,
`dock_layout.rs`, `render.rs`, `state.rs`, `ui/tests/dashboard/dock.rs` (~379 insertions).
Inventory of the diff:
- `state.rs`: `dock_scroll: ScrollHandle` + `dock_row_heights: Vec<Pixels>` fields and defaults.
- `dock.rs`: docs; `DashboardDock.row_dragging: Cell<bool>` latch set in the split renderer
  for active vertical handles + `take_row_drag`; `apply_row_resize` + `fold_row_drag`
  (fold base's conserved split drag into "only the dragged row moved", clamped at the
  row's `subtree_min`).
- `render.rs`: `dashboard:dock-scroller` (`overflow_y_scroll`, `track_scroll`) around the
  dock; content height = sum of `dock_row_heights` (flex halves until the first drag);
  deferred `apply_row_resize` before the existing `clamp_min_sizes` on
  `DockEvent::LayoutChanged`; always-on `dashboard:vscrollbar` once heights are set.
- `dock_layout.rs`: layout reset clears `dock_row_heights`.
- `ui/tests/dashboard/dock.rs`: the two AC tests named above.
If the branch has been rebased onto a tip carrying item 017's test-clock pin and the diff
conflicts, keep BOTH sides (clock pin and row stack). If the diff is missing or differs
materially from this inventory, STOP and report — do not recreate it.

## Do
1. `git diff` to confirm the inventory above.
2. `factory fmt`.
3. `factory gate`. Fix only lint/format fallout in the five files above (clippy may flag
   the new `Cell`/fold code). If a remaining failure is an `import`-timeout in
   `ui::tests::{imports,queue,rules,categories,dashboard}` ("timed out waiting for:
   import"), the clock pin from item 017 has not landed into this branch — STOP and
   report blocked; never fix those tests here.
4. Commit the five files: `feat(dashboard): scroll the dock as rows with per-row heights`.
   End the message with the STATUS block.

## Read first
Only `git diff` (the WIP itself). `docs/ui-conventions.md` scrollbars section only if a
lint fix touches the scrollbar.

## Constraints
- No new features, no behavior changes, no test changes: any change beyond
  fmt/lint/commit means STOP and report instead.
- ~0–30 changed lines on top of the WIP.
