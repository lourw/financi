Verdict: PASS

## AC check
- AC2: ✅ `forecast_panel_shows_three_months` (fresh focused run PASS) asserts `panel:forecast` and `forecast:chart` paint, `forecast:bar:{0..2}` / `forecast:income:{0..2}` / `forecast:net:{0..2}` each paint, and exact state values (months `2026-11/12/27-01`, income 320000, variable −4200, net = income−rent−median). `upcoming_bills_listed` asserts `forecast:bill:0` paints and `!paints(forecast:bill:1)` — the 30-day window boundary fails if widened. Registration is the full other-panels path (PANEL_NAMES, `register_dock_panels`, `DashboardPanels`, `panel_title`, `default_layout` bottom row); stacked bills+variable and per-month net render in `forecast.rs:87-180`; bill rows carry date, merchant, amount (`forecast.rs:195-210`). Income renders as a per-month line segment (3px, wider than the bar) at the income level — matches the AC's "income line" as documented.
- AC4: ✅ ui-conventions.md:448+ documents the panel (bars, colors, marker, net, legend, bills list, empty state, filter-agnostic load) and rewrites the versioning paragraph (v1/v2 saves fall back, no conversion); test `version_one_layout_falls_back_to_the_default` proves the new behavior.

Gate: PASS (fmt/lint/test). Focused forecast tests: PASS. No menu items added, selector pattern kept, diff matches packet scope exactly, no debug leftovers.

## Findings
- [nit] `crates/financi/src/ui/dashboard/dock_layout.rs:24,28,163`: comments still claim "names exactly the four panels" and that version 1 "converts" — with five `PANEL_NAMES`, `decode_version_one`'s four-leaf output always fails the name check, so v1 now falls back and the function is dead code. Scenario: maintainer trusts the comment and extends the v1 converter. Fix: update comments; consider dropping the v1 branch.
- [nit] `crates/financi/src/ui/tests/dashboard/forecast.rs:134-141`: the bills-list test asserts only row presence, not that the row shows date/merchant/amount — a swapped tuple field (e.g. amount rendered as date) would pass. Fix: assert the row's text content once.
- [nit] `crates/financi/src/ui/tests/dashboard/layout.rs:710`: `assert_ne!` message says the wheel "was absorbed by neither the panel's own scroller nor the page", but the assertion proves the summary's own scroller *did* absorb it. Message contradicts the check.
