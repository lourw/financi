Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/page.rs`: `PageEvent::Toast.undo` is now `Option<(i64, SharedString)>` — the journaled action's id *and* label.
- `crates/financi/src/ui/mod.rs`: `app_menus(undo: Option<&str>)` builds *Edit ▸ Undo <label>* (`format!("Undo {label}")` when `Some`, plain `"Undo"` + `.disabled(true)` when `None`); `init` calls it with `None` (the journal is cleared at startup, so the app starts disabled); new `Shell::undo_menu: Option<(i64, SharedString)>` field; `on_page_event`'s Toast arm stores the pair and rebuilds the menu bar, and its `Changed`/`ChangedWithRuleUse` arms refresh the journal head.
- `crates/financi/src/ui/widgets.rs`: `latest_undo_action` helper (the `SELECT id … ORDER BY id DESC LIMIT 1` query already in `undo_journal_action`, now also selecting `label`); `Shell::set_undo_menu` (rebuilds via `cx.set_menus` only when the head changes); `Shell::refresh_undo_menu` (reads the head on the worker after a write); `undo_journal_action` now returns the new journal head with the undone label in the same job and updates the menu (empty journal → disabled "Undo"; the empty-journal no-op also sets the disabled item).
- `crates/financi/src/ui/queue.rs`: the categorize toast carries its journal label alongside the action id.
- `crates/financi/src/ui/dashboard/load.rs`: `notify_ok_undoable` takes `Option<(i64, SharedString)>`.
- `crates/financi/src/ui/dashboard/actions.rs`: `apply_row_rule` passes `Some((action, "categorize matching rows".into()))`.
- `docs/ui-conventions.md` (Keyboard): the 022 bullet now reads *Edit ▸ Undo <label>* — names the most recent journal action, greyed out when there is nothing to undo.
## Tests
- `the_file_menu_offers_all_five_actions` in `crates/financi/src/ui/tests/imports/file_menu.rs` (updated): on a fresh shell the Edit item is named `Undo` and `disabled == true`.
- `the_edit_menu_names_the_last_undoable_action` in `crates/financi/src/ui/tests/rules.rs` (new): after the journaled rule delete the Edit item reads `Undo delete rule COFFEE` and is enabled; after Ctrl+Z undoes it, the item is back to `Undo` and disabled.
## Follow-ups
- Decision the packet didn't dictate: the packet's mechanism (the Toast payload) only reaches writes that toast undoable (queue categorize, apply-matching-rows). Rule, category and transfer writes journal but emit only `Changed`/`ChangedWithRuleUse` on success — the packet's own test (rule delete) requires the menu to follow those, so `Shell` also refreshes the journal head from the DB on those two events (one indexed `LIMIT 1` query per write completion). The Toast payload path remains as the zero-query fast path.
- Menu correctness under racing writes is last-completion-wins (each refresh reports the head at its query time); fine for a single-user app.
- `factory fmt` is not a command in this factory build; the single rustfmt nit was fixed by hand and the gate's format check passes.
