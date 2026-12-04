## Problem
Fast flows (keyboard/bulk categorize, accept-all suggestions, rule edits) are risky with
no way back: only imports can be undone. User decision (2026-11-28): every data-changing
action gets an Undo button on its toast, and Ctrl/Cmd+Z undoes the last 20 actions of the
session.

## Acceptance criteria
- **AC1**: a new migration adds an `undo_log` (action id, seq, inverse SQL) and `undo_actions` (id, label, created_at); `financi_db::undo::{begin_action(conn, label) -> i64, end_action, undo_action(conn, id), undo_last(conn)}` record changes via SQLite triggers on `transactions` (category_id, category_locked, hidden, transfer_pair_id, transfer_excluded and later note/tag columns), `category_rules`, `categories` (and any table later features add, e.g. budgets, tags), capturing the inverse statement per row change; undoing replays them in reverse in one transaction
- **AC2**: undo restores exactly the prior state for: categorize a group, bulk categorize, add/edit/delete/move rules, category add/rename/delete, row category override, hide/unhide, Not a transfer, pair/unpair (DB tests compare full table dumps before the action and after undo)
- **AC3**: the log is cleared at app start and capped at the last 20 actions; imports and restore are not undoable through this log (they keep their own Undo import); undoing an action older than a later action that touched the same rows is refused with a clear error
- **AC4**: each of those UI actions' success toast carries an "Undo" button; clicking it undoes that action, reloads the affected domains, and toasts "Undid <label>"
- **AC5**: Ctrl+Z (Cmd+Z on macOS) when no text input is focused undoes the most recent action; also *Edit ▸ Undo <label>* in the menu, disabled when nothing to undo
- **AC6**: `docs/ui-conventions.md` documents the toast Undo action and the shortcut

## Out of scope
- Redo; undo across app restarts
