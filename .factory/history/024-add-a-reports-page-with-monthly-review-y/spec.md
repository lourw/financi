## Problem
There's no recap view: the user wants a monthly review, a year-end / tax summary, and
year-over-year comparison. User decision (2026-11-28): a new *Reports* sidebar page with
tabs Monthly review and Year in review; YoY also as a Δ toggle in the dashboard Summary.

## Acceptance criteria
- **AC1**: `financi_db::reports::monthly_review(conn, month)` returns: total spend, income, net; spend vs the trailing 6-month average; the 5 categories with the biggest change vs that average (amount and %); new merchants that month; the 10 largest expenses; tests on seeded data
- **AC2**: `financi_db::reports::year_review(conn, year)` returns category × month totals (parents with children), income per month, top 20 merchants (total, count), and the same totals for the previous year for Δ; tests
- **AC3**: a *Reports* sidebar page (under a new *Insights* section or after Dashboard) with tabs *Monthly review* (month picker, default last full month; cards for totals, biggest changes, new merchants, largest expenses) and *Year in review* (year picker; category × month `DataList` with Total and Δ vs last year columns, top merchants list)
- **AC4**: *Year in review* exports CSV (category × month + totals) and a self-contained HTML report via a save dialog (test hook in tests), toast with the path
- **AC5**: the dashboard Summary gets a "vs last year" toggle (filter row Options) adding a Δ column (amount and %) per row comparing the selected range with the same range a year earlier; uses the same filters
- **AC6**: `docs/ui-conventions.md` documents the Reports page and the Summary Δ column

## Out of scope
- PDF output; budgets in reports (can come later)
