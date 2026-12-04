Verdict: PASS

## AC check
(T4 covers no ACs by plan; judged on the packet: ff + pin cherry-pick + WIP restore, suite green.)
- AC1: ✅ `dashboard_rows_scroll_when_taller_than_viewport` passes; default 2×2 horizontal splits pinned by pre-existing dock tests. (half-viewport proved via row equality + tiling, not measured directly — nit)
- AC2: ✅ `resizing_a_row_changes_only_its_height` passes: dragged row +100 px, row below keeps height and is pushed down, clamp at tallest-panel min. Fails if `fold_row_resize` regressed to base's conserved drag.
- AC3: ➖ N/A — T2 scope; no tests expected or added here.
- AC4: ➖ N/A — T3 scope (no `LAYOUT_VERSION` bump in this commit; reset clearing `dock_row_heights` already in the restored WIP).
- AC5: ✅ same AC test asserts bar paints only on overflow, filter row origin fixed, wheel-over-table leaves `dock_scroll.offset` at 0 while wheel-over-chart scrolls the page.
- AC6: ➖ N/A — T3 scope; no docs file touched.

Packet verification:
- ff: `f8a1ea5^` = 421b641, the factory tip at merge time. ✅ (tip has since advanced to 029fbf1; not T4's doing.)
- pin: `f8a1ea5` carries the `-x` trailer of 98a3584c; `pin_today` (state.rs:729) + `today()` honoring it + mod.rs re-export + `PINNED_TODAY = 2026-11-15` and `pin_clock()` in all four shell helpers (tests/mod.rs:83,98,128,142,156) landed fully. ✅
- Dropped hunks (page.rs, ui/queue.rs, tests/reloads.rs) are all 017-AC4 feature code absent from this branch — matches the packet's decision rule. ✅
- Diff = exactly the five WIP files, matching T1's inventory; no fixture/seed edits; `.debug_selector` is the established test-hook pattern. ✅
- Tests: `factory test crates/financi/src/ui/tests/dashboard/dock.rs` PASS (29 s, fresh); `factory gate --item 20 --task 4` GATE: PASS (fmt/lint/test, cached on this exact tree). ✅

## Findings
- [nit] `crates/financi/src/ui/dashboard/dock.rs` (whole commit): the WIP is now committed as 87196e3 although packet step 9 said leave it uncommitted for T5. This looks like the factory task-commit snapshot (plan records the sha, message = task title), not builder work — but T5's "verify first" precondition (`git status --short` shows the five files modified) will no longer hold, so T5 or the overseer must adapt or T5 will STOP on its own guard.
- [nit] `crates/financi/src/ui/tests/dashboard/dock.rs:478`: AC1's "each half the viewport" is asserted as chart-height ≈ table-height only; two equal non-half rows would pass. Existing tiling tests close the gap.

No blocking issues: T4's stated goal (green suite, pin landed, WIP restored) is proven.
