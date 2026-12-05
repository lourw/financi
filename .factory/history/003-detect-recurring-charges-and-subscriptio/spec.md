## Problem
Users can't see which charges recur, what subscriptions cost per year, or when one
changed price or stopped. v1.3 detects recurring series and adds a *Recurring* page.
(Old tasks 8.1–8.3.)

## Acceptance criteria
- **AC1**: a new migration adds `recurring_series (id, merchant, cadence_days, amount_cents, first_seen, last_seen, status)` and `recurring_members (series_id, transaction_id)`
- **AC2**: `detect_recurring(conn)` groups expense rows by cleaned merchant and finds weekly, monthly, quarterly and yearly series (±20 % day tolerance, at least 3 occurrences, amounts within ±15 %); jittered dates still match, a price change stays in one series, irregular merchants are not series
- **AC3**: detection runs after every import and rule change and keeps user-set statuses (ignored, confirmed) across runs
- **AC4**: `list_recurring(conn)` gives per series the next expected date, yearly cost, price increase (latest amount > previous by more than 5 %) and stopped (no charge for 1.5 × the cadence past the expected date)
- **AC5**: a *Recurring* sidebar page shows a `DataList` of series (merchant, cadence, last charge, next expected, yearly cost) with "price up" and "stopped" tags and the total yearly cost in the `PageHeader` summary, matching AC4
- **AC6**: Ignore / Confirm row actions; an ignored series is hidden and stays ignored after re-detection
- **AC7**: clicking a series row lists its charges under the list (same pattern as the Categories page's transactions)

## Out of scope
- Cancelling subscriptions, reminders, income recurrence
