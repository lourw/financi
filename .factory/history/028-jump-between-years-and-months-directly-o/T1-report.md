Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/monthly.rs`: in `monthly_body`, replaced the prev/next month buttons with a year stepper — `reports-monthly-prev-year` / `reports-monthly-next-year` (ChevronLeft/Right, selectors `reports:monthly-prev-year` / `reports:monthly-next-year`) calling `set_month(shift_month(&month, ∓12))` — around a `text_sm` year label carrying selector `reports:monthly-year:{YYYY}`, wrapped in the div that keeps `reports:month:{month}`. Dropped the now-unused `month_label` helper; updated the module doc.
- `crates/financi/src/ui/tests/reports.rs`: extracted the monthly-review seed from `monthly_review_shows_biggest_changes` into `fn seed_monthly(conn)` (pure move, as the packet allowed) and reused it in the new test.
- `docs/ui-conventions.md`: *Reports* paragraph — the Monthly review picker row is now a year stepper (chevrons around `2026`, ±12 keeping the month number) then month buttons `Jan`…`Dec`, defaulting to the last full month.
## Tests
- `monthly_year_stepper_moves_by_a_year` in `crates/financi/src/ui/tests/reports.rs`: AC1 — click `reports:monthly-next-year` waits for `month == "2027-10"` with the review reloaded and asserts `reports:monthly-year:2027` and `reports:month:2027-10` paint; click `reports:monthly-prev-year` returns to `2026-10` with `reports:monthly-year:2026` painting. Failed before the change (selector absent), passes after.
- `monthly_review_shows_biggest_changes` still passes — the picker row keeps `reports:month:2026-10`.
- No existing test clicked `reports:prev-month`/`reports:next-month`, so nothing needed porting.
## Follow-ups
- The `Jan`…`Dec` month buttons named in the updated convention arrive with T2 (the packet dictated the final-state wording); the implementation diff is ~42 lines (36 monthly.rs + 6 docs) — the test-file churn is the packet-sanctioned seed extraction.
- `factory fmt` has no `format_fix` configured; ran the gate's own `cargo fmt --all` to normalize the moved seed body, then re-gated green.
