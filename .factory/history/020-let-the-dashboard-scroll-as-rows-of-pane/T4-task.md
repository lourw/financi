## Goal
Make the full test suite green on this branch again so every later task here can pass the
gate: (1) fast-forward the branch to the current `factory` tip, (2) cherry-pick the test
clock pin `98a3584c` ("perf(categorize): T4 Pin the UI test clock so date-relative
fixtures stop rotting (fix 1)", currently only on branch
`factory-wip/017-make-categorizing-a-merchant-fast-at-rea`, not yet merged anywhere),
(3) restore the uncommitted dashboard row-stack WIP on top, still uncommitted.
No ACs of its own; it unblocks T5.

## Why
The suite fails 35 tests, all `timed out waiting for: import` at the `wait_until` helper
in `ui/tests/mod.rs` — date-rotted fixtures (demo CSVs Sep–Nov 2026, seeds Nov 1–8)
against the real December clock. Verified pre-existing on this branch on 2026-12-03; the
WIP does not cause it. `98a3584c` is the settled fix: a debug-only
`crate::ui::dashboard::pin_today(NaiveDate)` (pins to 2026-11-15) plus `pin_clock()`
calls in the four shell-creating test helpers, with the rest adapting call sites.

## Do (strict order; no exploration beyond these steps)
1. `git status --short` — must show exactly the five WIP files modified:
   `crates/financi/src/ui/dashboard/{dock.rs,dock_layout.rs,render.rs,state.rs}` and
   `crates/financi/src/ui/tests/dashboard/dock.rs`. Anything else -> STOP and report.
2. `git stash push -m 020-row-stack`
3. `git merge --ff-only factory` (HEAD e175c21 is a strict ancestor of the tip; if it
   cannot fast-forward -> STOP and report).
4. `git cherry-pick -x 98a3584c`
5. Conflicts. Decision rule: the pin was authored on 017's branch, so hunks anchored to
   tests/functions that do NOT exist on this branch (017's T1/T2-era tests) are dropped;
   hunks to shared helpers and to tests that DO exist take the pin's version. The
   `pin_today`/`today()` plumbing in `ui/dashboard/mod.rs` + `ui/dashboard/state.rs` and
   the `pin_clock()` plumbing in `ui/tests/mod.rs` must land fully. Expect conflicts in
   `ui/queue.rs` and `ui/tests/queue.rs` (both the tip and 017 T2 rewrote them).
6. `factory gate` — fmt + clippy + full suite must go green (~405 tests). Remaining
   `timed out waiting for: import` or date-window failures in tests that exist on this
   branch: apply the same pinned-clock pattern the commit uses elsewhere. Compile errors
   referencing 017-only symbols: delete that test's hunk (it belongs to 017). NEVER edit
   fixtures or seed dates.
7. `git stash pop`. Expected conflicts, resolve by keeping BOTH sides:
   - `ui/dashboard/state.rs`: pin's `today()`/`pin_today` plumbing + WIP's
     `dock_scroll: ScrollHandle` and `dock_row_heights: Vec<Pixels>` fields/defaults.
   - `ui/tests/dashboard/dock.rs`: tip's `table_panel_ignores_summary_only_changes` +
     the WIP's two AC tests; keep all three.
   No semantic changes while resolving.
8. `factory test crates/financi/src/ui/tests/dashboard/dock.rs` — all dock tests pass,
   including `dashboard_rows_scroll_when_taller_than_viewport` and
   `resizing_a_row_changes_only_its_height`. If the tip's dashboard virtualization broke
   a WIP assumption, make the minimal adaptation inside the five WIP files; anything
   bigger -> STOP and report what conflicts.
9. Do NOT commit the WIP (T5 commits it) and do not push. Emit a STATUS block: base tip
   sha, pin commit sha, suite pass/fail counts, dock test counts.

## Read first
Only conflict hunks (+/-60-line windows). Do not read whole files.

## Constraints
- Fast-forward + cherry-pick + mechanical merge resolution only; no features, no
  redesign, no fixture/date edits.
- Budget guard: if any step's stated expectation is not met, STOP and report instead of
  investigating.
