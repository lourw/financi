## Goal
The horizontal month-column windowing is ALREADY COMMITTED on this branch (`fff1cd2` "perf(dashboard): window summary month columns") and all summary tests pass. The task keeps failing only because this branch's base (`5b7dc18`, Nov 29) predates the **pinned test clock** that merged into the `factory` branch in `c50d069` (Dec 2, "fix(transfers): Fix transfers being invisible"). Without it, `DashboardState::today()` reads the real wall clock, the default Last-3-months window stopped covering the Sep–Oct 2026 demo fixtures on 2026-12-01, and 34–35 import tests time out deterministically on every tree lacking the fix (`timed out waiting for: import` / `67 rows` at `ui/tests/mod.rs:162`). Verified by the rescope pass: trees containing `c50d069` pass the full suite cleanly; trees without it fail the same 35 at idle load; none of the 35 is a summary test.

Your only job: merge `factory` into this branch so the suite can go green. Do not touch the windowing code.

## Do
1. `git merge factory --no-edit` (the `factory` branch ref is visible from this worktree). NEVER rebase, reset or rewrite history.
2. Expect a clean or near-clean merge: `factory` does not touch `summary.rs`, `panels/mod.rs` or `summary_scroll.rs`. The only expected overlap is `crates/financi/src/ui/dashboard/state.rs` — T1 adds the `summary_viewport_w` field + setter; `factory` pins `today()` (~line 638) and touched other members. Keep BOTH sides of any conflict, then `git merge --continue`. If any file other than `state.rs` conflicts, stop and report FAIL with the conflict list.
3. Run `factory test crates/financi/src/ui/tests/dashboard/summary_scroll.rs` (this runs the whole bin suite). Expect **0 failures** — the import tests must now pass too.
4. The merge commit is the deliverable; no extra commit.

## Verify
- Full suite green. The former "~34 baseline flakes" were deterministic date-rot, now fixed by the merge — if you still see `timed out waiting for: import` failures, the clock did NOT land (check `fn today()` has the `#[cfg(test)]` pinned date) or something else is wrong: report FAIL with the wait messages. Do NOT raise any timeout or edit any test helper.
- The harness gate runs after you; with the clock merged it should pass.

## Constraints
- Merge + conflict resolution only; zero new code. DECIDED: merge, not rebase (no history rewrite; the judge squash-merge is unaffected).
