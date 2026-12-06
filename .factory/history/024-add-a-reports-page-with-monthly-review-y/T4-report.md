Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/dashboard/load.rs`: `DashboardFilter::vs_last_year` (display option, not persisted); `DashboardData::prior: Option<MonthlySummary>`; `load_dashboard` fetches the prior-year grid with `monthly_summary` on a `ViewFilter` whose `from`/`to` moved back twelve months (new `prior_year` helper, `checked_sub_months`), same accounts/narrow, only while the option is on — one extra query in the existing trip; the empty-accounts early return stays Δ-aware (`prior: None`, no prior-year query); `apply_dashboard_rows` stores `data.prior`.
- `crates/financi/src/ui/dashboard/state.rs`: `prior_summary: Option<MonthlySummary>` field, init `None`.
- `crates/financi/src/ui/dashboard/view.rs`: `SummaryDelta { cents, amount, pct }` (pre-formatted per 3.85); `SummaryRowView::delta`.
- `crates/financi/src/ui/dashboard/mod.rs`: re-export `SummaryDelta`.
- `crates/financi/src/ui/dashboard/panels/summary.rs`: `summary_rows()` builds a prior-total map keyed like the view rows (category id / `uncat` / income-spend-net by position — works drilled and collapsed) and attaches each row's Δ; pinned 110 px Δ column mirroring `Total` (header cell `summary:delta-header`, row cell `summary:delta:<ix>`, built outside the month window, attached after `total_cell`); the month strip's hscrollbar inset (`right(px(20. + TOTAL_W + 8.))`) widens by `DELTA_W + 8.` when the column shows.
- `crates/financi/src/ui/dashboard/actions.rs`: `set_vs_last_year` — filter change + reload, no persistence.
- `crates/financi/src/ui/dashboard_filters.rs`: fourth Options checkbox `checkbox:vs-last-year` ("vs last year"); it counts toward the "Options · N" trigger label.
- `crates/financi/src/ui/tests/perf.rs`: `prior` in the `DashboardData` literal.
- `docs/ui-conventions.md`: Options list gains "vs last year"; the Monthly-summary paragraph specifies the Δ column (width, format, colours, one-extra-query rule).
## Tests
- `summary_delta_column_compares_last_year` in `crates/financi/src/ui/tests/dashboard/summary.rs`: seeds Mar–Apr 2025 alongside the existing 2026 rows, sets a Custom 2026-03-01..04-30 range, toggles the option through the Options popover, and asserts every row's Δ (Food 1 050 / "$10.50" / "+100%", Transport and Uncategorized 0, Income 221 000, Spend 1 050, Net 219 950), the header selector painting, and that the column and `prior_summary` clear when toggled off. Full workspace suite green (one unrelated queue scroll-assert flaked once, passes in isolation and on the gate runs).
## Follow-ups
- Decisions the packet didn't dictate: Δ amount is `flow::money` (no explicit `+`) with a muted `text_xs` `{:+.0}%` after it (the monthly-review percent format); percent is `None` when the prior total is zero; a row absent last year carries its full total (the Reports grid's rule); `danger` on a positive Δ only for spend rows (parents, children, Uncategorized, Spend) — `Income` and `Net` stay default-coloured; the toggle counts in "Options · N"; the prior window reuses the current `ViewNarrow` (search, uncategorized-only, show-hidden) verbatim.
- Implementation lines ≈ 120 (the ~140 budget); the 155 extra lines are the new test and seed.
