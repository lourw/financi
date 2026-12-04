## Goal
Land the uncommitted row-stack work-in-progress (vertically scrolling dock of panel rows,
per-row divider resize that grows the page, always-on scrollbar). It was verified green
by the overseer on 2026-12-03: all 15 dock/dock_layout tests pass, including the two AC
tests `dashboard_rows_scroll_when_taller_than_viewport` and
`resizing_a_row_changes_only_its_height`. Do NOT redesign or rewrite. Remaining work is
format, gate, commit.

## State (verify first)
- `git log --oneline -3` must contain the cherry-picked clock-pin commit (from 98a3584c)
  added by T4.
- `git status --short` must show exactly: modified `ui/dashboard/dock.rs`,
  `dock_layout.rs`, `render.rs`, `state.rs`, `ui/tests/dashboard/dock.rs` (~379
  insertions). If missing or different -> STOP and report; do not recreate it.

## Do
1. `factory fmt`
2. `factory gate`. It must be fully green — T4 made the suite green on this branch. If
   `timed out waiting for: import` reappears now, the WIP merge broke something: STOP
   and report with the failing test names; never fix those tests here.
3. Fix only fmt/lint fallout in the five files (clippy may flag the new `Cell`/fold
   code in `dock.rs`).
4. Commit all five files as one commit:
   `feat(dashboard): scroll the dock as rows with per-row heights`.
   End the message with the STATUS block (gate output summary, dock test counts).

## Read first
Only `git diff` of the five files, and only if a lint fix needs context.
`docs/ui-conventions.md` scrollbars section only if a lint fix touches the scrollbar.

## Constraints
- No new features, no behavior changes, no test changes: any change beyond fmt/lint
  means STOP and report instead.
- ~0–30 changed lines on top of the WIP.
