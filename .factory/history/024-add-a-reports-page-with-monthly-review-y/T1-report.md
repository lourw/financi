Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/reports.rs`: new module — `monthly_review(conn, month)` (totals, trailing-6-month spend average and Δ, top-5 category changes vs their own average with amount and %, new merchants, 10 largest expenses) and `year_review(conn, year)` (category × month grid via `monthly_summary`, income per month, top-20 merchants with total and count, and the identical totals for the previous year for Δ). Both build their windows as `ViewFilter`s and their conditions from one `FilterSql` with `table = None`, so the dashboard expense rules (transfers and hidden rows excluded) are reused verbatim.
- `crates/financi-db/src/reports/tests.rs`: seeded tests (in-memory DB, synthetic rows only).
- `crates/financi-db/src/lib.rs`: `pub mod reports;` and a `DbError::BadMonth` variant for invalid `YYYY-MM` / year inputs.

## Tests
- `monthly_review_totals_changes_merchants_and_top_expenses` in `crates/financi-db/src/reports/tests.rs`: totals (spend/income/net), trailing-6 avg and spend-vs-avg, per-category changes with % (incl. `Uncategorized` with avg 0 → `change_pct: None`), new-merchant detection, top-expense ordering; proves transfer and hidden rows are excluded from every figure.
- `monthly_review_keeps_biggest_changes_and_handles_empty_months`: caps changes at the 5 biggest |Δ|; a month with no data returns zeroes and empty lists.
- `year_review_grid_merchants_and_previous_year`: 12 month columns, parent totals with children following in the grid, income per month, Spend/Net totals, top-20 merchant ranking (netted total + count, smallest dropped), and the previous-year totals for Δ.

## Follow-ups
- Decisions the packet didn't dictate: "trailing 6-month average" = the six months *before* the review month; "new merchant" = merchant on a spend-row in the month with no earlier spend-row ever (income/transfer/hidden rows don't count either way); `change_pct` is `None` when a category's average is 0; `avg_cents`/`change_pct` are `f64`, Δ cents is rounded.
- Over the ~150-line budget (impl ≈260 + tests ≈210 + 4 in lib.rs): the ACs list two functions with several figures each plus tests; kept implementation doc-light to compensate.
- `factory fmt` does not exist in the CLI (gate runs `cargo fmt --all --check`); applied the gate log's rustfmt diff by hand.
