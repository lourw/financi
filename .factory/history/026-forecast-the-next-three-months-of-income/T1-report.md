Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/forecast.rs`: new `forecast(conn, months: 1..=3, today)` query returning `Vec<ForecastMonth { month, recurring_income_cents, bills: Vec<(merchant, amount, date)>, variable_spend_cents, net_cents }>`. Bills/income are projected from `list_recurring` (ignored excluded; stopped skipped) starting at each series' next expected date, stepping by cadence through the window, always at the latest member amount; positive amounts accumulate as income, negative are bills. Variable spend is per-category (uncategorized = its own bucket) median of monthly totals over the six full months before today's month, for spend-bucket rows (expense-kind or uncategorized, not hidden, no transfer) that are not members of any series. Money stays signed cents (negative = money out); `net = income + bills + variable`. Out-of-range `months` returns the new `DbError::BadForecastMonths`.
- `crates/financi-db/src/forecast/tests.rs`: seven tests, all with a pinned `today` (2026-12-05).
- `crates/financi-db/src/lib.rs`: `pub mod forecast;` + re-exports; `DbError::BadForecastMonths(u32)`.
- `crates/financi-db/src/reports.rs`: `shift_months` made `pub(crate)` and reused by forecast (no duplicated month math).
## Tests
- `forecast_projects_bills_per_month` in `crates/financi-db/src/forecast/tests.rs`: month labels and per-month projected bill dates/amounts from a seeded monthly series.
- `forecast_excludes_stopped_and_ignored_series`: AC3 — a stale (stopped) and an ignored series produce no bills.
- `forecast_uses_latest_amount_after_price_increase`: AC3 — projected bill uses the latest member amount after a price step.
- `forecast_variable_spend_is_trailing_median_per_category`: AC1 — per-category trailing-6-month median (upper middle, as in `recurring`); rows older than the window, income-category and hidden rows excluded.
- `forecast_variable_excludes_series_members`: AC1 — series member rows do not enter the variable median.
- `forecast_net_arithmetic`: AC1 — seeded positive-amount income series + Netflix bill + variable spend; `net = income + bills + variable`.
- `forecast_rejects_out_of_range_months`: 0 and 4 error; 1..=3 return that many months.
## Follow-ups
- Sign convention is signed cents (bills and variable spend negative, like `RecurringRow.last_amount_cents`); reports.rs-style positive display is a T2/display concern — flag if the panel wants positive spend instead.
- The variable median counts only months that have rows for a category (views' bucket convention); a category with two thin months is medianed over two values, not padded with zeros. Deliberate, matches the dashboard's month-bucket model.
- Income series can only be seeded directly today (`detect_recurring` tracks expenses only), so `recurring_income_cents` is 0 in practice until income detection exists; the forecast handles positive-amount series generically.
- The window is calendar months starting with today's; occurrences before `today` are never listed even for series whose stored next date slipped.
