## Goal
*File ▸ Export table as CSV…* and the transactions panel download button.
## Read first (only these; use the line ranges)
- `crates/financi/src/ui/mod.rs:136-184`: actions + menus — `app_menus` now takes `undo: Option<&str>` (022 T4); the File menu is 163-171. Your menu item goes there.
- `crates/financi/src/ui/mod.rs:251-277`: `init`'s `cx.on_action` registrations via `route_to_shell` — every menu/button action gets one (022 added `UndoDataChange` at 273-277 as the latest example).
- `crates/financi/src/ui/imports.rs:786-798`: `actions!(financi, [...])` — the File-menu actions live here; add `ExportTableCsv` to the list.
- `crates/financi/src/ui/imports.rs:1194-1239`: `export_data` — full save-dialog + toast example (`cx.prompt_for_new_path` at 1201).
- `crates/financi/src/ui/dashboard/dock.rs:259-423`: `render_tab_bar` — the panel title row is 292-338; `.child(region_title(...))` at 309 is where a right-of-title action goes. The transactions panel's name is `"table"`, title "Transactions" (`panel_title`, 83-95); show the button only for it.
- `crates/financi/src/ui/tests/imports/export.rs:28-54`: `export_writes_the_chosen_zip_and_toasts` — the test hook pattern: `cx.did_prompt_for_new_path()`, `cx.simulate_new_path_selection(|_| Some(dest))`, toast assert.
## Do
- Action `ExportTableCsv` (menu + `download` icon button with tooltip "Export these rows as CSV" right of the Transactions title), default name `financi-<from>-<to>.csv`, toast "Exported N rows".
## Verify
- Test `export_table_writes_shown_rows` (hook path in a temp dir; toast count).
## Constraints
- ~110 changed lines.
