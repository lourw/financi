## Base note
After T4/T5 the branch is the current factory tip + the 017 clock pin + the committed
row-stack (rows render inside `dashboard:dock-scroller` with heights in
`dock_row_heights`). Line numbers moved: locate by grep anchor, not old line ranges.

## Read first (grep anchors, then ~60-line windows)
- `crates/financi/src/ui/dashboard/dock_layout.rs`: `LAYOUT_VERSION`, the stored-layout
  encode/decode and `reset_dock_layout` (grep them).
- `crates/financi/src/ui/tests/dashboard/dock_layout.rs`: the persistence/restore tests.
- `docs/ui-conventions.md` → *Dashboard* section (grep the heading).
## Do
- Bump `LAYOUT_VERSION`; stored format: `{version: 2, rows: [{height, panels: [names], sizes}]}`; version-1 JSON (the old 2x2 tree) converts into the two default rows instead of resetting; Reset restores default rows and clears `dock_row_heights`.
- Docs update per AC6: rows, row resizing, the `dashboard:new-row-drop` zone, persistence.
- Tests: `rows_survive_restart`, `version_one_layout_converts_to_rows`, `reset_restores_two_rows`.
## Constraints
- ~150 changed lines.
