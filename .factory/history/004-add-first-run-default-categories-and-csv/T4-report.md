Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/imports.rs`: `ExportTableCsv` joins `actions!(financi, [...])`; the save-dialog directory split into `save_dir()` (shared by both exports); new `export_table_default_path(&ViewFilter)` → `financi-<from>-<to>.csv`.
- `crates/financi/src/ui/mod.rs`: `MenuItem::action("Export table as CSV…", ExportTableCsv)` under Export… in the File menu; `cx.on_action` + `route_to_shell` listener in `ui::init`; `Shell::export_table_csv` — reads the dashboard's query triple (applied `view_filter` + `filter.table_filter()`; passes the table's *effective* narrow as `export_filtered_csv`'s `narrow`, since it overrides `table_filter.narrow`), opens `cx.prompt_for_new_path`, runs `export::export_filtered_csv` on the worker, toasts "Exported N rows" / "Export failed: …"; a cancelled prompt is silent. Read-only job — no write blocking (unlike the zip export).
- `crates/financi/src/ui/dashboard/load.rs`: `DashboardFilter::table_filter` is now `pub(in crate::ui)` (the export runs the table's own filter).
- `crates/financi/src/ui/dashboard/dock.rs`: `render_tab_bar` adds a `row_action_button` (ghost xsmall, Lucide `download`, tooltip "Export these rows as CSV") right of the title, only when the panel is `table`; debug selector `dashboard:export-csv`; click dispatches `ExportTableCsv` (same global route as the menu).
- `crates/financi/src/ui/tests/imports/file_menu.rs`: File-menu list gains the new item; test renamed `…all_six_actions` → `…all_seven_actions`.
## Tests
- `export_table_writes_shown_rows` in `crates/financi/src/ui/tests/imports/export.rs`: with 67 demo rows shown, the panel button opens the save dialog (hook path in the scratch dir), the file holds the shared header + the 67 shown rows, and the toast is "Exported 67 rows".
- `export_table_defaults_to_the_range_name` in the same file: the default name is `financi-2026-03-01-2026-03-31.csv` in the real save directory.
- `the_file_menu_offers_all_seven_actions` in `file_menu.rs`: the menu definition carries *Export table as CSV…*.
## Follow-ups
- Out of scope, not done: no ⌘ shortcut for the new item (the packet didn't ask for one).
- Decisions the packet didn't dictate: the export writes every row matching the current filter, not just the loaded page (that is T3's `export_filtered_csv` semantics — the toast count is the file's row count and can exceed the 200-row page on screen); passing `table_filter.narrow` as `narrow` keeps the legend/month narrowing in the file; cancelled prompts say nothing, matching Export….
