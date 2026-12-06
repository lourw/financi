## Problem
The user wants to see what's coming: expected income, bills and spending for the next
months. Account balances were declined (2026-11-28), so the forecast shows flows, not a
balance. Depends on recurring detection (item 3, v1.3) being merged.

## Acceptance criteria
- **AC1**: `financi_db::forecast::forecast(conn, months: 1..=3) -> Vec<ForecastMonth { month, recurring_income, recurring_bills: Vec<(merchant, amount, date)>, variable_spend, net }>`: recurring parts come from active, non-ignored recurring series' next expected dates and amounts; variable spend is the trailing 6-month median of non-recurring expense per category; tests on seeded series
- **AC2**: a *Forecast* dashboard panel (registered like other panels) shows the next 3 months as stacked bars (bills, variable spend) against an income line, a list of upcoming bills in the next 30 days (date, merchant, amount), and the projected net per month
- **AC3**: stopped or ignored series are excluded; a price-increased series uses its latest amount (tests)
- **AC4**: `docs/ui-conventions.md` documents the panel

## Out of scope
- Account balances; scenario editing
