Verdict: PASS

## AC check
- AC5: ✅ `the_edit_menu_names_the_last_undoable_action` (tests/rules.rs:1183) proves all three legs: fresh shell → plain "Undo", `disabled == true` (reads `cx.get_menus()`); after the journaled rule delete → `Undo delete rule COFFEE`, enabled (flows through `PageEvent::ChangedWithRuleUse` → `refresh_undo_menu` → journal-head read); after Ctrl+Z → back to disabled "Undo" (flows through `undo_journal_action`'s `next` head). `the_file_menu_offers_all_five_actions` asserts the fresh-shell disabled state too. Ctrl+Z undo itself remains covered by the untouched `ctrl_z_undoes_last_rule_delete`. Each leg would fail if the corresponding rebuild were removed (wait_until would time out).

## Verification run
- `factory test crates/financi/src/ui/tests/rules.rs`: PASS (runs the full financi lib/bin suite, includes the new test).
- `factory gate --item 22 --task 4`: PASS (fmt, clippy, tests).

## Notes (non-blocking)
- Checked every `on_db_undoable` call site: each emits Toast-with-undo, Changed, or ChangedWithRuleUse (the `Categorized`-only emitter, queue.rs:542, emits the undoable Toast at :532 in the same block), so no journaled write leaves the menu stale today.
- `undo_action` deletes the journal row and isn't itself journaled, so `latest_undo_action` after replay returns the correct new head; a stale toast id still falls to the pre-existing error path, as the packet allows.
- Equality guard in `set_undo_menu` (widgets.rs:1633) keys on unique journal ids — no missed rebuild.

## Findings
- [nit] `crates/financi/src/ui/dashboard/actions.rs:546,554`: the journal label "categorize matching rows" is a duplicated literal (once in `on_db_undoable`, once in `notify_ok_undoable`); changing one without the other silently desyncs the Edit menu name from the journal. queue.rs got this right with a shared `journal_label` binding.
- [nit] `crates/financi/src/ui/mod.rs:932`: `PageEvent::Categorized` doesn't call `refresh_undo_menu`; safe only because its sole emitter also sends the undoable Toast. A future `Categorized`-only journaled write would silently miss the menu update.
