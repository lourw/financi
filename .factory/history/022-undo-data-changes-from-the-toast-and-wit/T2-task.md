## Read first (only these; use the line ranges)
- `crates/financi/src/ui/widgets.rs:1573-1598` (`on_db`): the UI's write wrapper
- `crates/financi-db/src/worker.rs:380-460`: `call`, `on_db_typed`
- grep `on_db(` in `crates/financi/src/ui/` to list write sites (queue, rules, categories, transfers, dashboard row menu)
## Do
- Add `on_db_undoable(db, label, f) -> Result<(R, i64), String>` wrapping `begin_action`/`end_action` around `f` (abort → discard the action).
- Switch each AC2 write site to it with labels like "categorize COFFEE SHOP A", "delete rule COFFEE".
- Refuse conflicting undo (AC3): `undo_action` checks no later action touched the same rowids (store table+rowid per log row).
- DB tests per AC2 action comparing dumps (`crates/financi-db/tests/undo.rs`).
## Constraints
- ~150 changed lines; if the write sites exceed that, convert queue + rules here and report the rest for a follow-up task.
