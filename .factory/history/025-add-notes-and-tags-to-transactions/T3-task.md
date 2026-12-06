## Situation — CONTINUE, do not restart
Most of this task already exists as **uncommitted changes** in this worktree
(earlier attempts ran out of budget; the findings say to continue from them).
Do not rewrite, reformat or duplicate the uncommitted pieces. Already in place:
- `crates/financi/src/ui/dashboard/table.rs`: `RowMenuItem::EditNote`/`Tags`
  and the *Edit note…* / *Tags…* `context_menu` items calling
  `on_row_editor`; `RowEditorKind` + `RowEditorFn`; `render_td` already
  paints the note icon (tooltip = note, selector
  `dashboard:row-note:{txn}:{}` flag idiom) and tag chips
  (`dashboard:row-tag:{txn}:{name}`) beside the flag/link icons.
- `dashboard/mod.rs` + `ui/tests/mod.rs`: `RowEditorKind`/`RowEditorFn` exports.
- `dashboard/state.rs`: `row_editor: Option<(i64, RowEditorKind,
  Entity<InputState>)>` + `_row_editor_sub`; the `on_row_editor` callback
  wired into `TxTable`.
- `dashboard/actions.rs`: `open_row_editor` / `close_row_editor` /
  `save_row_note` / `add_row_tag` / `remove_row_tag` (writes via
  `on_db_undoable`, emit `Changed(Domains::TX)`; the input's `Change`
  repaints the page via `changed(SELECTION)`).
- `financi-db`: `TransactionRow.note`/`.tags` filled by `views.rs`
  (columns 13/14, `char(31)`-joined names).
- `crates/financi/src/ui/tests/dashboard/row_menu.rs`:
  `edit_note_from_row_menu` and `add_and_remove_tag_chip` are written —
  treat them as the spec, do not edit them except for a genuine bug.

## Do (remaining work only)
1. Fix the single remaining compile error: `dashboard/actions.rs:813-816` —
   `input` is moved into `self.row_editor` at :813 then borrowed at :815
   (E0382). Read the focus handle before moving the entity. Baseline:
   `factory test crates/financi/src/ui/tests/dashboard/row_menu.rs`
   fails today with exactly this one error.
2. Mount the row editor panel in `crates/financi/src/ui/dashboard/render.rs`
   (`render_dashboard`, line 26): when `self.row_editor` is
   `Some((txn, kind, input))`, render a small floating form over the dock:
   - Wrap the existing page `v_flex` in a `div().relative()` and add the
     panel as an `.absolute()` child (overlay idiom:
     `panels/summary.rs:906-928`); build it only while an editor is open.
   - The panel holds `input` (the editor's `Entity<InputState>`) and a
     Cancel control calling `close_row_editor(cx)`. Give the panel a stable
     `.id(...)` so the input and buttons keep state across frames.
   - Tags kind: also list the row's current tags (look the row up by id in
     `self.table.read(cx).delegate().rows` at render time) as chips, each
     with a × control that calls `remove_row_tag(txn, <name>, cx)` and
     `debug_selector(format!("dashboard:tag-remove:{txn}:{name}"))`.
   - Style with theme tokens (border, radius, background, padding) per
     `docs/ui-conventions.md`; no hard-coded pixels.
3. `edit_note_from_row_menu` and `add_and_remove_tag_chip` green, then the
   full gate (`factory gate`).
## Constraints
- ~80 changed lines; additive only — do not touch the T1/T2 commits or
  restructure the uncommitted pieces.
- Autocomplete suggestions are deliberately NOT here (next task); the Tags
  editor works with Enter-add and ×-remove alone.
- Any new `debug_selector` follows `page:thing:id` (selector walk,
  `ui/tests/mod.rs:429-483`).
