## Goal
`forecast` query from recurring series and variable spend.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/recurring.rs` (`list_recurring`, from the recurring item — must be merged; if missing, report BLOCKED)
- `crates/financi-db/src/views.rs:531-656`: `monthly_summary` expense rules
## Do
- `ForecastMonth { month, recurring_income_cents, bills: Vec<(String, i64, NaiveDate)>, variable_spend_cents, net_cents }` for 1..=3 months from `today`: bills/income from confirmed or auto series (not stopped/ignored), using latest amounts; variable = trailing 6-month median of expense not belonging to any series.
## Verify
- Tests with seeded series and a fixed `today`: stopped excluded, price-up uses latest, net arithmetic.
## Constraints
- ~120 changed lines.
