Verdict: PASS

## AC check
- AC4: ✅ `backfill_runs_once` (second `detect_all_flags` returns 0, adds nothing for rows added after the first run, `flags.backfilled` recorded), `backfill_skips_new_merchant` (backfill creates 1 flag, newco has none; `detect_flags` on the same import does create the new_merchant flag), `backfill_limited_to_90_days` (window anchored on MAX(posted_date) with inclusive `-90 days` edge: 2026-09-01 flagged, 2026-08-31 not; would fail if the window were dropped). `detect_kinds(..., new_merchants=false)` structurally prevents new-merchant flags in the backfill path. Wiring in `open()` is after `migrate` (flags table exists) and before `undo::install` (backfill not journaled); `open_in_memory` skips it so tests control invocation.
- Focused tests: PASS. Full gate (`factory gate --item 2 --task 2`): fmt/lint/test PASS.

## Findings
- [nit] `crates/financi-db/src/lib.rs:206`: the open()-time invocation itself has no regression test — deleting the call would leave all three tests green. Consistent with how the `repair_*` one-time runs are tested (direct-call only), so not blocking; a file-backed `open()` test would close the gap.
- [nit] `crates/financi-db/src/flags.rs:117`: `settings::set(BACKFILLED_KEY, &created.to_string())` stores the flag count as the value; only existence is read. A timestamp or "1" would be less misleading to a future reader inspecting `settings`.

Notes: mid-backfill failure is safe (setting unset → retried next open; inserts are ON CONFLICT DO NOTHING). Empty DB records the key with 0 — correct, since imports after that run through `detect_flags` anyway. `detect_flags` behavior is unchanged by the `candidates_where`/`detect_kinds` refactor. Test-file churn is mostly rustfmt re-wrapping plus one setup fix (built-in Transfers category lookup); non-tautological assertions throughout.
