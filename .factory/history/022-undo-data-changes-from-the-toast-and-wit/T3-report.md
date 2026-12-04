Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/page.rs`: `PageEvent::Toast` gains `undo: Option<i64>` (the write's journal id); all 9 construction sites updated (`undo: None` except where the action id is at hand).
- `crates/financi/src/ui/widgets.rs`: `ToastMessage` carries `undo: Option<i64>`; `ToastLayer::render` paints an xsmall ghost "Undo" button (icon `Undo2`, debug selector `toast:undo:<id>`) beside the dismiss "×" when `undo` is `Some`; click dismisses the card and calls `Shell::undo_journal_action(Some(id))`. New `ToastLayer::notify_undoable` / `Shell::notify_undoable`. `ToastLayer::new` takes the shell's `WeakEntity` (resolved at click time; the layer owns no worker). `Shell::undo_journal_action` runs on the worker via `on_db_typed`: resolves the target id (`None` → newest `undo_actions` row), reads its `label` then `undo::undo_action` in the same job, then `changed(Domains::ALL)` + "Undid <label>" toast (empty journal = no-op, refusal = error toast). `Shell::db` is now a real field (was `#[cfg(test)]`-only), per the packet's plumbing option.
- `crates/financi/src/ui/mod.rs`: `financi_edit::UndoDataChange` action (Edit menu + ⌘Z/Ctrl+Z global bindings → `route_to_shell` → `undo_journal_action(None)`); *Edit ▸ Undo* added to `app_menus()`; `on_page_event`'s `Toast` arm routes `undo: Some(id)` to `notify_undoable`.
- `crates/financi/src/ui/dashboard/load.rs`: `notify_ok` → `notify_ok_undoable(message, undo)` (the plain variant had no remaining callers).
- `crates/financi/src/ui/dashboard/actions.rs`: "Applied the category to all matching rows" toast carries the write's journal id.
- `crates/financi/src/ui/queue.rs`: queue categorize toast carries the write's journal id.
- `crates/financi/src/ui/imports.rs`, `transfers.rs`, `rules/editor.rs`: `undo: None` at the remaining `PageEvent::Toast` sites.
- `docs/ui-conventions.md`: *Feedback* documents the toast's Undo button (ghost xsmall, `Undo2`, "Undid <label>") and the shortcuts section documents ⌘Z/Ctrl+Z + *Edit ▸ Undo*.
## Tests
- `toast_undo_restores_categorized_group` in `crates/financi/src/ui/tests/dashboard/row_menu.rs`: the whole-merchant categorize toast carries the journal id, its button paints, clicking reverts the grouped rows to uncategorized, drops the created rule, keeps the locked row's category, and toasts "Undid categorize matching rows".
- `ctrl_z_undoes_last_rule_delete` in `crates/financi/src/ui/tests/rules.rs`: Ctrl+Z with no text input focused restores the deleted rule and its rows' categories and toasts "Undid delete rule COFFEE".
- `the_file_menu_offers_all_five_actions` in `crates/financi/src/ui/tests/imports/file_menu.rs`: strengthened for the new Edit menu — asserts its single item is `Undo [financi_edit::UndoDataChange]`.
## Follow-ups
- Changed-line count is ~350 vs the packet's ~150 ballpark; the excess is the two required UI tests (125 lines) and the menu-test strengthening.
- Decisions the packet didn't dictate: the toast button click resolves the `Shell` via the stored `WeakEntity` rather than giving `ToastLayer` a worker clone (one path for button and key action, no worker clone in the widget); the newest-id lookup for Ctrl+Z/Edit-menu runs inside the same worker job as the replay (reads `undo_actions` directly), so label-read and replay can't interleave with another write; the queue categorize toast also carries its id (same "write's action id is at hand" rule as the dashboard's).
- "Nothing to undo" is a silent no-op (matches `UndoLastImport`'s behavior); the packet's "disabled when nothing to undo" menu state would need dynamic menu enablement, which gpui's menu model here doesn't poll per-action — left as-is.
