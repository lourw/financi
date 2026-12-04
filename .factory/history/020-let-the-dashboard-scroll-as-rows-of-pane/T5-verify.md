Verdict: PASS

## AC check
- AC1: ✅ `dashboard_rows_scroll_when_taller_than_viewport` asserts the two default
  rows are equal halves of the body, and that growing a row pushes content past
  the window instead of squeezing the row below.
- AC2: ✅ `resizing_a_row_changes_only_its_height` drags the row divider and
  asserts only the dragged row grows (+100±4), the row below keeps its height
  and is pushed down, and the up-drag clamps at the tallest panel's min
  (`panel_min + 2*DOCK_GUTTER`). Not tautological — real drag + bounds asserts.
- AC5: ✅ same scroll test asserts `dashboard:vscrollbar` paints only on
  overflow, `filters:region` origin.y is unchanged after page scroll and wheel
  scroll, and the wheel over the table leaves `dock_scroll.offset()` at 0 while
  the wheel over the chart moves it.

## State (verify first)
- Clock-pin commit present: f8a1ea5 (cherry-pick of 98a3584c, adapted). ✅
- Worktree clean at 5378968; the five WIP files (380 insertions) are committed.
- Tests: `factory test crates/financi/src/ui/tests/dashboard/dock.rs` PASS (29s);
  `factory gate --item 20 --task 5` PASS (format, lint, test).

## Findings
- [nit] `537896898b58` is an empty commit: the row-stack WIP actually landed in
  T4's commit 87196e3 ("Bring the factory tip and the 017 T4 test-clock pin").
  Scenario: `git log` blame points at the clock-pin message for the dock change,
  and the packet's requested message + STATUS block are absent. Cosmetic — the
  per-item squash onto `factory` collapses task commits anyway.
- [nit] `crates/financi/src/ui/dashboard/render.rs:317-363`: the always-on
  `Scrollbar` overlay renders only when `dock_row_heights` is non-empty (after
  the first row drag). Scenario: shrink the window below the rows' mins with no
  prior drag → the scroller overflows with no bar (and a layout reset clears the
  heights, hiding it again). Fixing it is a behavior change, forbidden by T5's
  constraints; flag for the item's follow-up.
- [nit] `crates/financi/src/ui/tests/dashboard/dock.rs:513-519`: the
  wheel-over-table assertion only proves the page did not move; it would still
  pass if the table itself stopped scrolling internally.

No scope creep: T5 changed 0 lines on top of the WIP (constraint was ~0-30);
no debug leftovers; no test tampering (test diff is pure additions).
