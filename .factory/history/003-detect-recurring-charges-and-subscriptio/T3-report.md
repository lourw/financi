Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/recurring.rs`: added `RecurringRow { id, merchant, cadence_days, last_amount_cents, last_date, next_expected, yearly_cost_cents, price_up, stopped, status }` and `list_recurring(conn, today, include_ignored) -> Result<Vec<RecurringRow>>`. Reads stored series (excluding `ignored` unless `include_ignored`), sorted by merchant; per series fetches member amounts in (posted_date, id) order for the last/previous charge. next = last + cadence; yearly = last_amount * 365 / cadence; price_up when the last |amount| exceeds the previous |amount| by more than 5 % (strict); stopped when `today` is more than 1.5 cadences past the last charge, in exact integer math `(today - last) * 2 > cadence * 3` (handles cadence 7 with no rounding). `today` is a parameter — no wall-clock read (lesson). Module doc updated to cover AC4 listing.
- `crates/financi-db/src/lib.rs`: re-exported `RecurringRow` and `list_recurring`.
- `crates/financi-db/src/recurring/tests.rs`: four new tests with a fixed `today` via a `date()` helper.
## Tests
- `lists_series_with_signals` in `crates/financi-db/src/recurring/tests.rs`: all fields of a healthy monthly series — last amount/date, next_expected = last + 30 days, signed yearly cost expression, price_up/stopped false, status passed through.
- `price_up_signal`: +8 % last charge flags; exactly +5 % does not (strict "more than"); a price drop does not. Also asserts merchant sort order.
- `stopped_signal`: exactly 1.5 cadences (45 days) past the last charge is not stopped; one day later is.
- `ignored_excluded_unless_requested`: ignored series hidden by default, returned when `include_ignored`.
## Follow-ups
- Packet's "last > previous by more than 5 %" read literally on signed cents (expenses are negative) would flag price *drops*; implemented as the AC4 "price increase" using absolute values (last |amount| * 100 > previous |amount| * 105), matching detection's `amounts_within_median` precedent. yearly_cost_cents keeps the sign (negative = money out).
- Series with zero remaining member rows (e.g. cascade-deleted transactions) or a corrupt `last_seen` are skipped rather than listed with placeholder signals; packet didn't dictate.
- N+1 member query per series (one prepared statement reused); fine for a list view, could become a single windowed query if the recurring view ever needs it.
