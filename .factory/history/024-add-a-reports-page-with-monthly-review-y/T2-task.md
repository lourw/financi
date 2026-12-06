## Read first (only these; use the line ranges)
- `crates/financi/src/ui/page.rs:1-35`: the page-entity pattern (the doc).
- `crates/financi/src/ui/recurring.rs:39-120` + `:486-543`: the leanest, newest page — struct, `PageEntity`, `Render` root (deferred focus, `key_context`, `page_header`, empty state). Copy this shape.
- `crates/financi/src/ui/recurring.rs:239-285`: `DbWorker::call_keyed` read pattern — `monthly_review` runs this way, keyed per month, stale results dropped.
- `crates/financi-db/src/reports.rs:53-95` (T1, merged acac76c2): `CategoryChange`, `TopExpense`, `MonthlyReview`, `monthly_review(conn, "YYYY-MM")`.
- Adding a page — `crates/financi/src/ui/mod.rs`: `mod` list 10-23; `Page` enum + `content_id` 110-139; `Shell` page fields 526-534; render match 546-562; entity build 634-641 and the per-page `subscribe_in` lines 720-731; `go_page` `set_visible` chain 963-971. `crates/financi/src/ui/sidebar.rs:120-205`: nav items and the `Sidebar::new` child list (*Organize* 196, *Data* 203).
- `crates/financi/src/ui/tests/recurring.rs:158-200`: page-test shape (`open_shell`, `go_page`, `wait_until`, `paints`); register `mod reports;` in `crates/financi/src/ui/tests/mod.rs:48-62`.
- `docs/ui-conventions.md`: grep `Panel` (115), `PageHeader` (123); month label `Sep 2026`, amounts `flow::money`.
## Do
- `ui/reports/mod.rs` + `ui/reports/monthly.rs`. New `Page::Reports` (content id `page-reports`, key context `Reports`), nav item *Reports* under a new *Insights* `NavItem::Section` between *Organize* and *Data* — no pill.
- Tabs: gpui-kit `TabBar` — `gpui_kit::component::tab::{Tab, TabBar}` (no in-repo use to copy): `TabBar::new("reports-tabs").child(Tab::new().label("Monthly review")).child(Tab::new().label("Year in review")).selected_index(ix).on_click(...)`. `on_click` is a plain `Fn(&usize, &mut Window, &mut App)` — capture `cx.entity()` and `update` it. The Year tab shows a muted placeholder panel (T3 fills it).
- Monthly tab: `PageHeader` (title *Reports*); month picker = prev/next `Button`s (`IconName::ChevronLeft`/`ChevronRight`) with the month label between; state `month: String` `"YYYY-MM"` defaulting to the previous calendar month; loaded through `call_keyed(&format!("monthly_review:{month}"), ...)` on first show and on every change; body = `Panel`s for totals (spend, income, net, spend vs trailing average), biggest changes, new merchants, largest expenses. `DEPENDS: Domains::CATEGORIES_RULES_TX` (the queue's set); read-only page — empty `impl EventEmitter<PageEvent>` plus the usual shell subscription.
- Test `ui/tests/reports.rs::monthly_review_shows_biggest_changes`: seed txns over ≥3 months across ≥2 categories (style: `tests/recurring.rs`), `go_page(Page::Reports)`, settle, assert the seeded biggest-change category and its change amount paint — tag the tab body (`reports:monthly`) and each change row (e.g. `reports:change:<category>`) with `debug_selector`s the test can probe.
## Constraints
- ~150 changed lines.
- No writes, no undo, no sidebar pill, no docs change (T3 documents Reports, AC6).
