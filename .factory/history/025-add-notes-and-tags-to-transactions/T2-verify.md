Verdict: PASS

## AC check
- AC3: ✅ `search_is_case_insensitive_on_description_and_merchant` (views.rs, extended) proves note match, tag-name match, `#gift`/`#GIFT` exact case-insensitive tag match, `#gift shop` combining tag + free text, and `#cafe` never matching descriptions — all through the real `FilterSql`. UI-level `search_matches_notes_and_tag_names` proves it end-to-end on rendered table rows.
- AC4: ✅ `tags_narrow_to_rows_carrying_any_selected_tag` proves `ViewNarrow.tags` any-of SQL; `tags_filter_narrows_and_tag_totals_group_the_summary` narrows rendered rows to the tagged row, then shows exactly one tag-totals row (gift, −1200) from the real `list_tags_with_totals` query, and restores all rows on uncheck. Tags ride the shared `FilterSql::new` (views.rs:211-224), so chart/summary/count/page/export all narrow together (load.rs:207-241); `clear_all_filters` resets tags via `DashboardFilter::default()`.

Gate: PASS (format, lint, test); both focused suites pass. No debug leftovers; popover matches the accounts-popover pattern; `finish_load`'s generation guard precedes the `tag_totals` mirror.

## Findings
- [nit] `crates/financi/src/ui/dashboard/panels/summary.rs:329`: deleting the `if self.filter.show_tag_totals` swap (or the popover's `on_click` wiring in dashboard_filters.rs:273) fails no test — the totals are asserted via `tag_summary_rows()` state, not the rendered panel. Data path is genuinely proven; only the render swap is unguarded (codebase does have popover click-level tests, e.g. accounts.rs:52).
- [nit] `docs/ui-conventions.md:355`: the Dashboard FilterRow enumeration (and the narrowing lists at :280, :289) now omit the Tags popover, and `FILTER_SEARCH_MIN_W` dropped 80→40 undocumented. The plan defers "docs" to T3 — T3's docs pass must cover these.
- [nit] `crates/financi/src/ui/dashboard/actions.rs:320`: `set_tag_checked` lacks the no-op early return `set_show_tag_totals` has — clicking an already-checked tag fires a full reload.
- [nit] budget: 517 insertions vs the packet's ~150 (≈120 are the required tests); content maps to the Do list with no feature creep, but the estimate was off ~3×.
