Detect recurring charges and subscriptions.

detect_recurring groups expense rows by cleaned merchant into weekly,
monthly, quarterly and yearly series (±20% day tolerance, ≥3 occurrences,
amounts within ±15%) and runs after every import and rule change, keeping
user-set confirmed/ignored statuses. list_recurring derives per-series
signals — next expected date, yearly cost, price up (>5%), stopped (>1.5
cadences silent) — surfaced in a new Recurring sidebar page with Ignore /
Confirm actions and a click-to-expand list of each series' charges.
