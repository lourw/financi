Verdict: PASS

## AC check
- AC2: ✅ `table_load_more_spawns_once_per_page` (ui/tests/dashboard/table.rs) parks the viewport at the bottom, runs 15 wheel+draw+pump frames across one boundary and asserts `load_more_spawns == 1`, `!loading_more`, `has_more()==false` at full depth. Counter increments only after both guards (dashboard/table.rs:206-211), so removing the delegate guard fails the test. Focused file run PASS; guard-clear lifecycle verified across all paths (finish/dismiss/apply_dashboard_rows/full-load error arm clear the mirror; start_load bumps gen so stale appends no-op).
- AC3: ✅ `perf_table_pages_at_scale` (ui/tests/perf.rs, ignored) wheels the LARGE table until `loaded_rows >= 600` (3×TX_PAGE_SIZE=200), times both the wheel frame and the page-lands frame, and `report()` genuinely asserts median < FRAME (16 ms). Compiled by the gate; not executable through `factory test` (no `--ignored` passthrough), so the runtime assertion is unverified here — same handling as the file's other perf tests.

## Findings
- [nit] `crates/financi/src/ui/dashboard/table.rs:198`: if only the `!self.loading_more` half of `has_more` regressed, the component would resume per-frame task spawning while `load_more`'s inner guard keeps the counter at 1 — the test can't see that half-regression (DB churn is still blocked, so impact is bounded).
- [nit] `crates/financi/src/ui/dashboard/load.rs:350,356`: the page-side early returns leave the delegate mirror set; unreachable today (page guard is only true during a mirror-true append; `rows.len()==loaded_rows` and `total_rows==row_count` hold by construction), but a defensive mirror clear would make a wedge structurally impossible.
- [nit] 152 changed lines vs the packet's ~110 constraint (mostly comments); no scope creep beyond the mirror + tests.

Gate: PASS (fmt, clippy, full test suite, all cached-green at 541e535a09e6).
