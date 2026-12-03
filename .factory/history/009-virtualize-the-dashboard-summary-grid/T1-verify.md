Verdict: PASS

## AC check
- AC1: ✅ `summary_builds_only_visible_columns` (ui/tests/dashboard/summary_scroll.rs:577) seeds 240 months, asserts per-frame `summary_cells_built() < rows*30` while parked at each end and mid-scroll, and that the far-end cell (`summary:cell:0:0` / `0:239`) is painted only at its end. Removing windowing makes built = rows×240 and the test fails; counter is `SUMMARY_CELLS_BUILT` (panels/summary.rs:17), reset per frame. Note: test fixture is ~9 rows, not the AC's 80, but the windowing code and this test are pre-committed (fff1cd2) and out of this task's scope.
- AC2: ✅ Fresh full-bin run at 742718b (`factory test .../summary_scroll.rs` → `cargo test -p financi --features financi-db/dev-seed --bins`, the whole UI suite incl. all summary, summary_scroll and import tests): PASS, 0 failures, no `timed out waiting for: import`. `fn today()` carries the pinned `#[cfg(test)]` clock (state.rs:653, 2026-11-15). `factory gate --item 9 --task 1`: GATE: PASS (fmt/lint/test).

## Merge correctness (the actual deliverable)
- 35c0fa9 is a true merge (parents fff1cd2 + dfdbbc3 == `factory` tip); no rebase/rewrite — 5b7dc18 and fff1cd2 are ancestors of HEAD.
- Only overlap file was `state.rs`, as predicted: merge adds factory's pinned `today()` on top of T1's side; diff vs dfdbbc3 shows T1's 6 `summary_viewport_w` lines intact (field state.rs:149, init :500, setter summary.rs:183). Both sides kept.
- The merge introduced zero changes to summary.rs, panels/mod.rs or summary_scroll.rs vs fff1cd2 ("do not touch the windowing code" honored); 742718b's diff vs the merge is empty.

## Findings (FAIL only if at least one is blocking)
- [nit] HEAD 742718b is an empty commit on top of the merge; packet said "the merge commit is the deliverable; no extra commit". Zero content change, so the judge's squash-merge diff is unaffected; harmless but off-brief.
