Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/mod.rs` (new): `ReportsPage` — page-entity shape per the Recurring page (focus/deferred-focus, `key_context("Reports")`, `Cancel` on Escape); tabs via gpui-kit `TabBar` (*Monthly review* / *Year in review*); month state `YYYY-MM` defaulting to the previous calendar month (via the pinable `DashboardState::today()`); keyed read `call_keyed("monthly_review:<month>", ...)` with stale results dropped; `DEPENDS = CATEGORIES_RULES_TX`; read-only (no writes guard, empty `EventEmitter<PageEvent>`); Year tab renders a muted placeholder panel for T3.
- `crates/financi/src/ui/reports/monthly.rs` (new): the Monthly tab body — prev/next `Button`s (`ChevronLeft`/`ChevronRight`) around a `Sep 2026` label, and `Panel` cards for totals (spend, income, net, spend vs trailing 6-mo avg), biggest changes (name, month spend, Δ, %), new merchants, and the 10 largest expenses; `flow::money` amounts; `debug_selector`s on the tab body (`reports:monthly`), month label (`reports:month:<YYYY-MM>`) and every row (`reports:change:<category>:<cents>`, `reports:new-merchant:<name>`, `reports:expense:<id>`).
- `crates/financi/src/ui/mod.rs`: `mod reports;`, `Page::Reports` (content id `page-reports`), Escape binding for the `Reports` context, Shell field + render match + entity build + page-event subscription + `go_page` `set_visible`.
- `crates/financi/src/ui/sidebar.rs`: nav item *Reports* (`IconName::ChartPie`) under a new *Insights* `NavItem::Section` between *Organize* and *Data*, no pill.
- `crates/financi/src/ui/tests/mod.rs`: register `mod reports;` and the `reports` selector namespace.
## Tests
- `monthly_review_shows_biggest_changes` in `crates/financi/src/ui/tests/reports.rs`: seeds txns over 7 months across 2 categories, opens `Page::Reports`, asserts the review opens on the last full month (Oct 2026 under the pinned clock), the tab body and month label paint, the biggest-change category (Groceries, +40 000 vs its trailing average) paints with its change amount, and the flat category is not listed.
## Follow-ups
- Year-in-review tab body is the placeholder panel; T3 fills it (per plan).
- The change-row selector carries the change amount (`reports:change:<category>:<cents>`) — a superset of the packet's `reports:change:<category>` example; the test probes it.
- `factory fmt` does not exist in this CLI; the format findings were applied by hand to match `cargo fmt --all` exactly (gate format now passes).
- Continued from the interrupted attempt as instructed: the page, wiring and test were already on disk; this round verified them and fixed the three rustfmt diffs.
