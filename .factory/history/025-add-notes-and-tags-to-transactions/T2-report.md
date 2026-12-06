Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi-db/src/views.rs`: `ViewNarrow` gains `tags: Vec<i64>`; `FilterSql::new` adds an `EXISTS (… transaction_tags … tag_id IN (…))` clause for the popover, extends the free-text search to match `note` and tag names, and turns `#tag` tokens into exact, ASCII-case-insensitive tag-name conditions (dropped from the free text). Follows the 21 T3 `push_arg`/`push_sql` pattern.
- `crates/financi/src/ui/dashboard/load.rs`: `DashboardFilter` gains `tags` + `show_tag_totals` (feeds `view_narrow`); `DashboardData` gains `tags: Option<Vec<TagTotal>>`, populated by `list_tags_with_totals` on the launch trip and on every trip while "Show tag totals" is on; `apply_dashboard_rows` mirrors it into `tag_totals`.
- `crates/financi/src/ui/dashboard/state.rs`: `tag_totals: Vec<TagTotal>` field.
- `crates/financi/src/ui/dashboard/actions.rs`: `set_tag_checked` (multi-select, narrows whole dashboard) and `set_show_tag_totals` (display-only toggle), both `changed(FILTER)` + `reload`.
- `crates/financi/src/ui/dashboard_filters.rs`: `tags_popover` (accounts-popover shape, right-anchored, "Show tag totals" checkbox + one checkbox per tag) and `tags_label`; search min-width lowered to 40 px for the icon-only trigger.
- `crates/financi/src/ui/dashboard/render.rs`: Tags popover added to the filter row.
- `crates/financi/src/ui/dashboard/panels/summary.rs`: `summary_tag_totals_panel` renders one row per tag (name · count · amount) in place of the month grid when the toggle is on; `tag_summary_rows` respects the selected tags.
- `crates/financi/src/ui/mod.rs`: import `TagTotal`/`list_tags_with_totals`.
- Continued from the interrupted attempt per the finding; kept its backend + UI work, verified it compiles and passes, and reformatted two spots for the fmt check.

## Tests
- `search_is_case_insensitive_on_description_and_merchant` in `crates/financi-db/src/views.rs` (extended): free-text search matches notes and tag names; `#tag`/`#GIFT` matches tag names only, case-insensitive; combines with free text; never matches descriptions.
- `tags_narrow_to_rows_carrying_any_selected_tag` in `views.rs`: `ViewNarrow::tags` keeps rows carrying any selected tag; empty means no narrowing.
- `search_matches_notes_and_tag_names` in `crates/financi/src/ui/tests/dashboard/search.rs` (AC3): end-to-end note/tag free-text and `#tag` search in the dashboard table.
- `tags_filter_narrows_and_tag_totals_group_the_summary` in `search.rs` (AC4): selecting a tag narrows the whole dashboard; "Show tag totals" gives the Summary one row per selected tag with the right amount; unchecking restores all rows.

## Follow-ups
- "Show tag totals" reuses the shared Summary panel slot; the month-grid Δ/`Net`/`Income` rows are fully replaced, not shown alongside — matches the AC wording ("in place of").
- The Tags popover lists only tags already in use (`list_tags_with_totals`); no inline tag create/rename UI in this task.
