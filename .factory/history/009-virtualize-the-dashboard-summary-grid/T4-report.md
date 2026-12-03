Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/tests/dashboard/summary_scroll.rs`: rustfmt fix only — collapsed the multi-line `assert!(built < 40 * 30, "the bottom stays windowed: {built} cells")` at the end of `summary_builds_only_visible_rows` into the single line rustfmt wants (the sole hunk in the failed format log). No behaviour or test-logic change; committed as `254a8e5 test(dashboard): summary row window count`.

## Tests
- `summary_builds_only_visible_rows` in `crates/financi/src/ui/tests/dashboard/summary_scroll.rs`: proves the T2 row window — 80 spend parents × 24 months seed; settled frame builds < 40×30 cells; at the top row 79's cell does not paint while row 0's does; after wheels park the bottom handle, row 79 paints, row 0 is windowed out, and the per-frame count stays < 40×30 every settled frame. Passes in the full gate (test check, 47s).
- Full `factory gate --item 9 --task 4`: PASS format (1s), PASS lint (3s), PASS test (47s).

## Follow-ups
- None. The blocking finding was purely the format failure; `factory fmt` does not exist in this factory build, so the exact rustfmt-collapsed line from the finding's diff was applied by hand and verified with the gate.
