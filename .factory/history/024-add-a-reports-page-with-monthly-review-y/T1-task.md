## Read first (only these; use the line ranges)
- `crates/financi-db/src/views.rs:447-580`: `CategorySpend`, `MonthlySummary`, `spend_by_category`, `monthly_summary`
- `crates/financi-db/src/views.rs:148-205`: `FilterSql`. Note (21 T3): the transfer-exclusion condition now branches on the `table` argument — only a *selected* transfer category re-includes transfers; aggregate-style callers (reports pass `table = None`) keep excluding transfers unconditionally, so the expense rules are unchanged.
## Do
- `crates/financi-db/src/reports.rs` built on the views' expense rules; tests in `crates/financi-db/src/reports/tests.rs` with seeded months (and a prior year).
## Constraints
- ~150 changed lines.
