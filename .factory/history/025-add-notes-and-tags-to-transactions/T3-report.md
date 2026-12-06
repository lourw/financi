Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/dashboard/actions.rs`: fixed the last compile error (E0382) in `open_row_editor` — the input's focus handle is now read before the entity moves into `self.row_editor`.
- `crates/financi/src/ui/dashboard/render.rs`: mounted the row editor — while `row_editor` is `Some`, the page `v_flex` gains a `relative()` wrapper and the new `row_editor_panel` helper adds an `.absolute()` `inline_form` (theme border/radius/background, `p_3`/`gap_2` tokens, `ROW_EDITOR_W`) top-centre over the dock with a stable `.id("dashboard:row-editor")`. It holds the editor's `InputState`, a field label, Cancel (`close_row_editor`), and for the Tags kind the row's current tags (read from `table.delegate().rows` at render time) as chips, each with a ghost × Button calling `remove_row_tag` under selector `dashboard:tag-remove:{txn}:{name}`. Built only while an editor is open.
- `crates/financi/src/ui/dashboard/table.rs`, `crates/financi/src/ui/mod.rs`: rustfmt reflow only (the gate's format diffs on the uncommitted pieces; applied from the format log — `factory fmt` does not exist in this build, so the exact expected output was applied by hand and verified by the gate).
## Tests
- `edit_note_from_row_menu` in `crates/financi/src/ui/tests/dashboard/row_menu.rs`: *Edit note…* opens the editor, Enter saves (note lands on the row, note icon paints, editor closes), prefill works, empty Enter clears.
- `add_and_remove_tag_chip` in `crates/financi/src/ui/tests/dashboard/row_menu.rs`: *Tags…* + Enter adds the tag (row chip paints), the open editor lists the tag with a ×, clicking `dashboard:tag-remove:{txn}:{name}` removes it and the chip stops painting.
- Full gate (`factory gate --item 25 --task 3`): format, lint, test all PASS.
## Follow-ups
- Tag-name autocomplete in the editor input (packet: deliberately the next task).
- AC5 (notes/tags in export/restore + CSV export, `docs/ui-conventions.md` update) is not in this task's Do list; untouched.
- The Cancel button has no test of its own (tests drive `close_row_editor` paths via Enter); harmless.
