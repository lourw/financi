Verdict: PASS

## AC check
- AC5: ✅ Menu twin asserted by exact string in `the_file_menu_offers_all_seven_actions` (file_menu.rs); `export_table_writes_shown_rows` clicks the table panel's `dashboard:export-csv` button, uses `simulate_new_path_selection` (hook, no dialog), asserts the written file's header + 67 lines == the table's reported row_count, and the toast "Exported 67 rows"; `export_table_defaults_to_the_range_name` asserts `financi-2026-03-01-2026-03-31.csv`. Button is `row_action_button(IconName::Download, "Export these rows as CSV")` (widgets.rs:1220 sets `.tooltip()`), gated on the active panel being the table (dock.rs:288). Focused tests PASS; full gate PASS (fmt, clippy, tests).

## Findings
- [nit] `crates/financi/src/ui/tests/imports/export.rs:81`: the test runs the default all-time view with no legend/month narrowing, so shown rows == all DB rows; a handler regression passing a default `TxTableFilter` would still pass this UI test alone. Mitigated: the handler passes the table's own triple (`dash.filter.table_filter()`/`dash.view_filter`, mod.rs:1058-1062, matching load.rs:181-188) and narrowing is covered by `crates/financi-db/tests/export_filtered_csv.rs`. Consider one variant with a legend selection.
- [nit] `crates/financi/src/ui/dashboard/dock.rs:320`: tooltip string "Export these rows as CSV" is not asserted by any test; only the button's click behavior is.
- [nit] Constraint was ~110 changed lines; commit is +167/-13. The `save_dir()` extraction is justified shared refactoring, but the overshoot is worth noting.

No blocking issues: cancel path is silent (matches zip export), DB errors toast `Export failed: …`, no debug leftovers, scope confined to T4 (backend `export_filtered_csv` landed in T3).
