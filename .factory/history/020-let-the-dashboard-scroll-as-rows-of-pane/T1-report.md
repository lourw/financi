Status: blocked
Gate: FAIL (test; format PASS, lint PASS)

## Changed
- (nothing) — the WIP in the worktree was verified against the packet inventory and left untouched. `git diff` matches exactly: `state.rs` (dock_scroll + dock_row_heights fields/defaults), `dock.rs` (docs, row_dragging Cell latch + take_row_drag, apply_row_resize + fold_row_drag), `render.rs` (dashboard:dock-scroller with overflow_y_scroll + track_scroll, content height = sum of dock_row_heights with flex halves until first drag, deferred apply_row_resize before clamp_min_sizes, always-on dashboard:vscrollbar), `dock_layout.rs` (layout reset clears dock_row_heights), `ui/tests/dashboard/dock.rs` (the two AC tests). 380 insertions across the five files.

## Tests
- `dashboard_rows_scroll_when_taller_than_viewport` in `crates/financi/src/ui/tests/dashboard/dock.rs`: passes (AC1/AC5 — scrolling row stack, always-on scrollbar, filter row pinned).
- `resizing_a_row_changes_only_its_height` in same file: passes (AC2 — per-row divider resize grows the page, clamps at row min).
- All 15 dock/dock_layout tests pass in the focused run (`factory test crates/financi/src/ui/tests/dashboard/dock.rs`): 370 passed / 35 failed suite-wide; every failure is in the pre-existing set below.

## Follow-ups
- None made. Commit is intentionally NOT created: the packet's step 3 says STOP on this failure pattern, and step 4 (commit) is gated on the gate passing. The WIP stays uncommitted for the next attempt; once item 017's T4 clock pin (98a3584c) lands into this branch's base, the remaining work is just `factory gate` + the one commit — format and lint are already green (cached PASS), and no fmt/lint fallout exists in the five files.
- `factory fmt` does not exist in this factory build (no `fmt` subcommand); the gate's format check passes cached, so nothing was needed.

## Blocker
- The gate's 35 test failures are exactly the packet's STOP condition: `ui::tests::{imports,queue,rules,categories,dashboard}` panicking "timed out waiting for: import" (plus waits that depend on the import landing) at `ui/tests/mod.rs:162`. Verified cause: item 017 is still `building`; its T4 test-clock pin (98a3584c, verified 12-03 15:55) has not landed into this branch's base — `DashboardState::today()` on this branch is still `chrono::Local::now()` (state.rs:649), and the suite-wide failures are the known date rot (default Last3Months stopped covering the Sep fixtures on Dec 1). Per the packet I did not touch those tests. The packet should have said: this branch requires 017-T4's clock pin in its base before the gate can go green — either rebase onto a tip carrying it, or order 020 after 017 lands.
