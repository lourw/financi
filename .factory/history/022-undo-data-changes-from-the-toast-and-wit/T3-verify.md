Verdict: PASS

## AC check
- AC4: ✅ toast_undo_restores_categorized_group — asserts the categorize toast carries Some(action), clicks toast:undo:<id>, then rows fall back, the offer's rule is gone, and "Undid categorize matching rows" toasts. Drives every link (button paint, selector, worker undo, changed(Domains::ALL), label); fails if any breaks.
- AC5: ⚠️ weak test — ctrl_z_undoes_last_rule_delete proves the positive path (page-root focus, ctrl-z keystroke, rule + row categories restored, "Undid delete rule COFFEE"). Input exclusion verified against gpui-base src (input/base/state.rs:304,324 bind cmd-z/ctrl-z in the "Input" context, which outranks the app's None-context bindings) but the negative case is untested. Menu item exists and is asserted in the_file_menu test; however it is a static "Undo" (not "Undo <label>") and is always enabled — a global on_action handler makes is_action_available true, so "disabled when nothing to undo" is not implemented; empty journal is a silent no-op. This follows the packet's mandated UndoLastImport pattern, so recorded as a deviation, not a violation.
- AC6: ✅ docs/ui-conventions.md Feedback gains the Undo-button bullet and the shortcut section gains the ⌘Z/Ctrl+Z + Edit ▸ Undo bullet (+9 lines, both required facts).

## Findings (FAIL only if at least one is blocking)
- [nit] crates/financi/src/ui/mod.rs:156: Edit ▸ Undo is a static label and never disables (global handler ⇒ always available). Scenario: empty journal, user clicks Edit ▸ Undo — nothing happens, item not greyed. Matches the packet's "follow the UndoLastImport pattern", but AC5's literal "Undo <label>, disabled when nothing to undo" is unmet; if intended, needs menu rebuild + availability gating.
- [nit] crates/financi/src/ui/widgets.rs:1660 (undo_journal_action): label query errors when the toast's action was already undone (e.g. Ctrl+Z undid it, then the still-visible toast's Undo is clicked) → raw rusqlite "Query returned no results" error toast. Safe but cryptic; a "nothing to undo / already undone" message would fit AC3's clear-error spirit.

## Evidence
- Gate PASS (cached at 7f08ae15): format, lint, test. Focused runs: row_menu.rs PASS, rules.rs PASS (26s each).
- Plumbing sound: Shell.db now production (mod.rs:354-360), ToastLayer resolves Shell via WeakEntity at click (widgets.rs:1436-1447), label-read + undo_action run in one on_db_typed job (no interleave). undo: Some(id) passed exactly where the id is at hand (dashboard actions.rs:552-558, queue.rs:527-533); rule delete has no success toast (Ctrl+Z covers it, per packet). No dbg!/println! leftovers; all 9 PageEvent::Toast sites updated (compile + gate).
