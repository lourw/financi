# T4 — Dynamic *Edit ▸ Undo <label>* menu item (label + disabled state)

## Gap (AC5)
AC5 requires *Edit ▸ Undo <label>* in the menu, **disabled when nothing to
undo**. T3 shipped a static `MenuItem::action("Undo", UndoDataChange)`
(`crates/financi/src/ui/mod.rs:153`) that is always enabled and nameless.
Everything else (shortcut, routing, toast button, docs) is done.

## What to build
The Edit menu's single item must carry the most recent journaled action's
label and be disabled when the journal is empty. gpui-pre 0.3.11 supports
this: `MenuItem::action(name, action).disabled(bool)` (app_menu.rs:126,198)
and `App::set_menus` replaces the menu bar at any time (app.rs:2909);
`cx.get_menus()` exposes `OwnedMenuItem::Action { name, disabled, .. }`
(the existing file_menu test already reads it).

1. **Label into the Shell.** `PageEvent::Toast`
   (`crates/financi/src/ui/page.rs:52`) currently carries `undo: Option<i64>`
   (action id). The pages that set it already know the journal label (they
   passed it to `begin_action`); extend the payload to carry the label too
   (e.g. `Option<(i64, SharedString)>`). In `Shell::on_page_event`
   (mod.rs ~895) store it in a new `undo_menu: Option<(i64, SharedString)>`
   field and rebuild the menus.
2. **Menu builder.** Turn `fn app_menus()` (mod.rs ~138) into
   `fn app_menus(undo: Option<&str>) -> Vec<Menu>`: item name
   `format!("Undo {label}")` when `Some`, plain `"Undo"` + `.disabled(true)`
   when `None`. `init` (mod.rs:223) calls it with `None` — the journal is
   cleared at startup (`crates/financi-db/src/lib.rs:204`), so the app
   starts disabled. Rebuild with `cx.set_menus(app_menus(...))` whenever
   `undo_menu` changes.
3. **After an undo.** `undo_journal_action` (widgets.rs:1639-1680) knows the
   undone id; in the same worker job also select the new most-recent action
   (`SELECT id, label FROM undo_actions ORDER BY id DESC LIMIT 1`, the query
   already there at :1650 becomes that helper) and pass it back so the Shell
   updates `undo_menu` + menus (empty journal → disabled "Undo"). A trimmed
   (older than 20) stale entry is fine: clicking falls through to the
   existing no-op/error path.

## Tests
- Update `the_file_menu_offers_all_five_actions`
  (`crates/financi/src/ui/tests/imports/file_menu.rs`): Edit item is named
  `Undo` and `disabled == true` on a fresh shell.
- New test in `crates/financi/src/ui/tests/rules.rs`, modeled on
  `ctrl_z_undoes_last_rule_delete` (:1139): after the journaled write, the
  Edit item is named `Undo <that action's label>` and enabled; after the
  Ctrl+Z undoes it, the item is back to `Undo` and disabled.
- `factory gate` green.

## Constraints / out of scope
- No changes to the undo engine, triggers, keybindings, or the
  `financi_edit::UndoDataChange` action name.
- Do not add a Linux header button (the toast's Undo button is the Linux
  path, already documented).
- Update the 022 bullet in `docs/ui-conventions.md` (shortcuts section):
  *Edit ▸ Undo <label>*, greyed out when nothing to undo.
