Verdict: PASS

## AC check
- AC2: ✅ `monthly_month_chip_picks_that_month` (ui/tests/reports.rs:149) opens
  Reports at the default 2026-10, asserts `reports:month-chip:03` paints and
  `reports:month-chip:10:active` (default month reads selected), clicks
  `reports:month-chip:03`, waits for `reports.month == "2026-03"` with the
  review reloaded, then asserts `reports:month:2026-03` paints,
  `reports:month-chip:03:active` paints and `reports:month-chip:10:active`
  stops painting. Non-tautological: checks real app state and painted debug
  selectors; would fail on wrong year, wrong MM, or broken selected state.
  Implementation matches the packet: 12 ghost/xsmall buttons in
  `h_flex().gap_1()` appended after the year stepper
  (crates/financi/src/ui/reports/monthly.rs:64-85), two-digit `{MM}`,
  `.selected(i+1 == month_num)`, on-click `set_month("{year}-{MM}")` with the
  year taken from the shown `self.month` (monthly.rs:80-83). The `:active`
  suffix matches the codebase's selected convention
  (dashboard/panels/chart.rs:878, summary.rs:823).

## Findings (FAIL only if at least one is blocking)
- [nit] Constraint "≤60 changed lines": total diff is 78+/4-; implementation
  alone is ~40 changed lines (monthly.rs +38/-4, year.rs +1/-1) with the rest
  being the required test. Reading the constraint as implementation-only
  (packet's Verify mandates the test), it holds; flagging only if the cap was
  meant to include tests.
- No correctness issues found: id tuple `("reports-month-chip", i)` is unique
  per chip; malformed `month` falls back to nothing selected
  (`month.get(5..7)...unwrap_or(0)`) rather than a wrong selection; T1's
  conventions paragraph (docs/ui-conventions.md:639-642) already lists the
  `Jan`…`Dec` month buttons, so packet item 2 needed no change.

## Tests
- `factory test crates/financi/src/ui/tests/reports.rs`: PASS (39s)
- `factory gate --item 28 --task 2`: PASS (format, lint, test)
