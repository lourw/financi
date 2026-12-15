Verdict: PASS

## AC check
- AC1: ✅ `monthly_year_stepper_moves_by_a_year` clicks `reports:monthly-next-year`, waits for `month == "2027-10"` with `review.is_some()`, asserts `reports:monthly-year:2027` and `reports:month:2027-10` paint, then prev-year back to `2026-10`. Not tautological: `set_month` nulls `review` before reloading (mod.rs:156), so a missed reload would hang `wait_until`; wrong ±12 delta or a renamed selector fails the asserts. Selectors match the spec exactly (monthly.rs:59-82); `shift_month` wraps years keeping the month number.

## Packet conformance
- Prev/next-year buttons, `text_sm` year label, `reports:month:{month}` div wrapping the label: all present as specified.
- Seed extracted to `seed_monthly(conn)` and reused by both tests, per the packet.
- Docs: *Reports* paragraph in `docs/ui-conventions.md` updated (year stepper + Jan–Dec month buttons).
- No leftover `reports:prev-month` / `reports:next-month` references anywhere (`rg` clean); removed private `month_label` had no other callers.
- Constraints: `year.rs` untouched (commit touches 3 files); non-test diff is 42 lines (36 impl + 6 docs) — the test-file churn is the packet-mandated seed extraction.

## Tests
- `factory test crates/financi/src/ui/tests/reports.rs` → PASS (44s).
- `factory gate --item 28 --task 1` → PASS (format, lint, test).
