Verdict: PASS

## AC check
- AC1: ✅ `forecast(conn, months, today)` (today pinned per packet "fixed today") returns `ForecastMonth { month, recurring_income_cents, bills: Vec<(String, i64, NaiveDate)>, variable_spend_cents, net_cents }`; recurring parts from `list_recurring(include_ignored=false)` next expected dates + latest amounts; variable = trailing-6-full-month per-category median of non-series expense (forecast.rs:100-125). Tests: `forecast_projects_bills_per_month`, `forecast_variable_spend_is_trailing_median_per_category`, `forecast_variable_excludes_series_members`, `forecast_net_arithmetic`, `forecast_rejects_out_of_range_months` — all real seeded-data assertions, none tautological.
- AC3: ✅ `forecast_excludes_stopped_and_ignored_series` — GYM/HULU are genuinely detected (MIN_OCCURRENCES=3, cadence 30, uniform amounts; recurring.rs:32) and GYM is stopped ((187d)*2 > 30*3), so the assertion isn't vacuous. `forecast_uses_latest_amount_after_price_increase` pins -1449 after a 1299→1449 bump.

Focused tests PASS; full gate (fmt/clippy/test) PASS.

Edge cases checked, no bugs: slot index in bounds (date>=today guard, forecast.rs:65-66); projection loop terminates (strictly increasing date + checked_add); cadence_days<=0 guarded; median never on empty (entries pushed with a row); year rollover in month_ix/label correct; transfer rows are transfer-kind categories so the `kind='expense' OR category_id IS NULL` filter excludes them; income sign split at forecast.rs:67.

## Findings
- [nit] `crates/financi-db/src/forecast.rs:119-124`: per-category median is over months with spend only; a category billing once in the 6-month window gets that full amount as its "typical monthly" figure rather than a zero-inclusive median. AC1 is ambiguous here and the docstring states the choice; if the dashboard later treats missing months as zero, this diverges.
- [nit] 396 changed lines vs the packet's ~120; implementation is ~150 with the rest tests the packet explicitly requires. Sizing drift only.
