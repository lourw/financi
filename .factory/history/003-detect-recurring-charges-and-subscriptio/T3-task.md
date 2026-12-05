## Goal
`list_recurring` with subscription signals.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/recurring.rs` (T1)
## Do
- `RecurringRow { id, merchant, cadence_days, last_amount_cents, last_date, next_expected, yearly_cost_cents, price_up: bool, stopped: bool, status }`: next = last + cadence; yearly = last amount × 365/cadence; price_up when last > previous by > 5 %; stopped when today (param) > next + 0.5 × cadence. Excludes ignored unless asked.
## Verify
- Tests per signal with a fixed `today`.
## Constraints
- ~90 changed lines.
