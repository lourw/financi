Verdict: PASS

## AC check
- AC2: ✅ `edit_note_from_row_menu` (ui/tests/dashboard/row_menu.rs:563) and
  `add_and_remove_tag_chip` (:645) pass (`factory test` 42s, fresh). They drive
  open_row_editor → set value → focus → Enter, then assert the *reloaded DB row*
  carries the note/tag, the note icon selector and row-tag chip paint, editor
  close-on-save and note prefill, and × removal via `dashboard:tag-remove:{txn}:{name}`.
  Menu items: `row_menu_items` test asserts EditNote/Tags (:29-72); the
  context_menu wiring runs panic-free in :77. These fail if the behavior breaks —
  not tautological. Autocomplete absent by packet design (deferred to T4).
- AC5: ✅ (this task's share) Export/restore round-trip proven by
  `export_and_restore_round_trips_notes_and_tags` (financi-db/tests/notes_tags.rs:358)
  and the CSV Note/Tags columns (export.rs:698-811, tested in tests/); the
  transactions CSV convention is in docs/ui-conventions.md:221-227 (T1's commit).
  The row-editor UI prose is explicitly assigned to T4 by the plan.
- Gate: `factory gate --item 25 --task 3` → PASS (fmt, clippy, full test suite).

## Findings
- [nit] `crates/financi/src/ui/dashboard/table.rs:489`: the selector literal is
  `icons/sticky-note.svg` but the painted icon is `IconName::NotebookText` (:499).
  The flag idiom's literal names the asset it paints; this one doesn't. Cosmetic —
  no failure scenario (selector is an opaque string, test asserts the same literal).
- [nit] `crates/financi/src/ui/dashboard/actions.rs:880`: `add_row_tag` clears the
  input before the write resolves; a failed add (DB error toast) loses the typed
  name. Minor UX; error is surfaced.
- [nit] AC2's "tooltip = note" is implemented (table.rs:490-497) but untested —
  the test asserts the icon paints, not the tooltip text. Same gap as the pre-existing
  flag tooltip; fine to leave.

E0382 fix verified: focus handle read before the entity moves (actions.rs:815-817).
Panel uses theme tokens + spacing utilities; the `const … Pixels = px(…)` width
matches the codebase idiom (dashboard_filters.rs:55-67). No debug leftovers, no
scope creep beyond the packet.
