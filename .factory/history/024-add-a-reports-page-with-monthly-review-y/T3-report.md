Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/year.rs` (new): the *Year in review* tab — year picker (chevrons around `2026`, default the pinable today's year), category × month `DataList` (Category flex, 72 px month columns, Total 100 px, Δ vs last year 110 px), top-merchants card, and the **Export** menu writing CSV and a self-contained HTML report (inline-style template string, no external deps) through the save dialog, atomically (temp + rename, the `financi_db::export::write_atomic` pattern), toast naming the written path; cancelled dialogs say nothing.
- `crates/financi/src/ui/reports/mod.rs`: `mod year;`; `year` / `year_review` / `year_task` / `export_menu` state; `load_year` keyed read `call_keyed("year_review:<year>", ...)` with superseded results dropped, re-run from `apply`; `set_year`; `toast` helper emitting `PageEvent::Toast`; replaced the T3 placeholder with `year_body`; tab `debug_selector`s (`reports:tab:monthly|year`).
- `crates/financi/src/ui/reports/monthly.rs`: `card` and `none_line` made `pub(super)` for the Year tab.
- `crates/financi/src/ui/imports.rs`: `save_dir` made `pub(crate)` (the export dialog's Desktop-default pattern, reused).
- `docs/ui-conventions.md`: new **Reports** section documenting both tabs and defining the **Summary Δ column** (AC6).
- Continued the interrupted attempt per the finding: its code and tests were kept; this round fixed the five rustfmt deviations in `year.rs` (the only gate failure) and drove the gate green. The "toast off by 3px" queue failure from the prior attempt did not reproduce (full suite green three times, including `categorizing_a_queue_group_toasts_without_moving_the_page`).
## Tests
- `year_review_lists_categories_with_delta` in `crates/financi/src/ui/tests/reports.rs`: Year tab paints, picker shows 2026, Groceries row carries Δ +40 000 and new-category Coffee carries its full total as Δ.
- `year_review_exports_csv` in `crates/financi/src/ui/tests/reports.rs`: Export → CSV opens the save dialog (test hook `did_prompt_for_new_path` / `simulate_new_path_selection`), the written file has the `Category,<YYYY-MM>×12,Total,Δ vs 2025` header and Groceries' row with plain-decimal total and Δ, and the toast names the path.
## Follow-ups
- The HTML export shares the CSV's dialog/write/toast path and is exercised only through that shared code; no separate HTML-content test (the packet named only the two tests above).
- Decisions the packet didn't dictate: CSV/HTML amounts are plain decimal units (no currency symbol/grouping — file format, not UI text); the Δ column header reads `Δ vs <last year>` in the UI and `Δ vs <YYYY-1>` in the exports; the export menu is a two-button inline dropdown toggled by **Export** (no popup-menu primitive was introduced); HTML escapes only `& < >`.
