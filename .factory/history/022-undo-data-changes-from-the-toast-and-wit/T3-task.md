## Read first (only these; use the line ranges)
- `crates/financi/src/ui/widgets.rs:1328-1565`: toast constants, `ToastMessage`, `ToastLayer` (impl + `Render`), `Shell::notify_ok`/`notify_err`
- `crates/financi/src/ui/widgets.rs:1591-1634`: `on_db_undoable` (T2) — undoable writes return `(value, action_id)`; its doc comment names this task's Undo button
- `crates/financi/src/ui/page.rs:46-75`: `PageEvent` (`Toast` variant at :50)
- `crates/financi/src/ui/mod.rs:599-620, 863-891`: page → Shell subscriptions and the handler `on_page_event` (`Toast` arm at :868)
- `crates/financi/src/ui/mod.rs:131-153, 186-218`: `app_menus()`, the `KeyBinding::new` blocks in `ui::init`, and `UndoLastImport`'s `on_action` → `route_to_shell` (the menu/global-action pattern to copy)
- `crates/financi-db/src/undo.rs:244-301`: `undo_action` (replay one by id), `undo_last` (replay newest, returns its id)

## Do
- `PageEvent::Toast` (page.rs:50) gains `undo: Option<i64>`; update all 9 construction sites (grep `PageEvent::Toast`) — `undo: None` except where the write's action id is at hand.
- A toast with `undo: Some(id)` renders an "Undo" ghost button (pattern: the history-row button at `imports.rs:126-137`; selector `toast:undo:<id>`) beside the dismiss "×" in `ToastLayer::render` (widgets.rs:1477-1542). Click → on the worker via `on_db_typed`: read the action's `label` from `undo_actions`, then `undo::undo_action(conn, id)` (the row is gone after the undo) → Shell `changed(Domains::ALL)` + toast "Undid <label>".
- Plumbing: neither `ToastLayer` nor `Shell` holds the worker today (`Shell::db` is `#[cfg(test)]`-only, mod.rs:335-340). A `DbWorker` clone is in scope where `toasts` is built (mod.rs:639) — pass it to `ToastLayer::new` and/or store it on `Shell`; pick one path for both click and key action.
- `Undo` action following the `UndoLastImport` pattern (action def, global `on_action` → `route_to_shell`): run `undo::undo_last` on the worker → the same `changed(Domains::ALL)` + "Undid <label>" toast. Bind `cmd-z` and `ctrl-z` in a context that excludes text inputs (the `cx.bind_keys` block, mod.rs:201-205); add an *Edit ▸ Undo* item to `app_menus()`.
- Pass the id for the tested toasts: the dashboard's "Applied the category to all matching rows" (dashboard/actions.rs:545-556, `_action` discarded at :552) and rule delete (editor.rs:476-505 journals "delete rule <pattern>"; the Ctrl+Z test needs only that journal).
- UI tests: `toast_undo_restores_categorized_group`, `ctrl_z_undoes_last_rule_delete`.
- Docs: *Feedback* section (`docs/ui-conventions.md` → Feedback, :228).

## Constraints
- ~150 changed lines.
