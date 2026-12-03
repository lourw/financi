Verdict: PASS

## AC check
- AC5: ✅ Full gate (fmt + clippy + whole suite) PASS at f82a54c; independently re-ran the two rewritten tests fresh (`factory test .../dashboard/layout.rs`, `.../legend_selection.rs`) — both pass. No selector, fixture, or production changes (all 15 changed files under `crates/financi/src/ui/tests/`). Plain `open_shell` path stays unseeded (mod.rs diff is additive-only), so `tests/dashboard/global_filters.rs` fresh-launch assertions are untouched.

## Notes on the two non-seed rewrites (verified, not just accepted)
- `legend_selection.rs`: `ThisMonth` → fixed custom range 2026-10-06..2026-11-30. Checked `date_picked(is_end, ...)` semantics (`dashboard/actions.rs:139-165`): start-then-end pick yields the intended Custom range; excludes the 2026-10-05 Gifts row, keeps the four 2026-11-05 chart rows — holds on any run date.
- `layout.rs`: adds one txn dated `Local::now()` and captures `restored` by visiting `Last3Months` before `clear_all_filters`. Not tautological: `row_count == restored` still fails if clear lands on AllTime (101) or another window; `restored == 101` would need a run date inside a ~1-day window (≈Nov 30–Dec 1) and today is Dec 2. `seed_txn` call matches the helper signature (mod.rs:1204).

## Findings
- [nit] `crates/financi/src/ui/tests/dashboard/mod.rs:61`: `seed_chart_rows` still inserts fixed `2026-11-05` rows and ~28 chart/drill_down/dock/queue tests use it unseeded under the default rolling range. Scenario: run the gate after ~2027-02-05 → Last3Months excludes all seeded rows → those tests' wait_untils time out (same rot class this task fixes). Out of packet scope (not failing today); one-line fix: call `seed_all_time(conn)` inside `seed_chart_rows`.
- [nit] Diff is +103/-21 vs the packet's ~40-line estimate; the excess is the two test rewrites above, which seeding alone cannot fix (they exercise the rolling default itself). Behavior preserved — acceptable deviation.
- [nit] Commit subject uses `perf(ui):` for a test-only change; CLAUDE.md prescribes `test:`.

No leftover debug code; no production/fixture/selector edits found in any hunk.
