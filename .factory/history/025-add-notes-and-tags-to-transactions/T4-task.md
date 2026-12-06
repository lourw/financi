## Read first (only these; use the line ranges)
- `crates/financi/src/ui/dashboard/render.rs` — the row editor panel the
  previous task added (Tags branch: input + tag chips with ×).
- `crates/financi/src/ui/dashboard/state.rs` (grep `tag_totals`):
  `Vec<TagTotal>` — every tag name with its total, refreshed on load; the
  input's `Change` already repaints the page (`changed(SELECTION)`).
- `crates/financi/src/ui/dashboard/actions.rs` (grep `add_row_tag`): the
  add write a clicked suggestion must call.
- `crates/financi/src/ui/dashboard_filters.rs` (grep `tags_popover`):
  list-row idiom to copy for the suggestion rows.
## Do
- Autocomplete in the editor panel, Tags kind only: while the input is
  non-empty, list up to 8 existing tag names from `self.tag_totals` whose
  name contains the typed text (case-insensitive), excluding tags already
  on the row; each suggestion is clickable and calls `add_row_tag(txn,
  <name>, window, cx)`; `debug_selector(format!("dashboard:tag-suggest:{name}"))`.
- Test in `crates/financi/src/ui/tests/dashboard/row_menu.rs`: with the
  existing tags "Gift" and "Groceries" in the DB (add via `add_tag` in the
  seed closure or a first edit), typing "gi" in a row's Tags editor paints
  the `dashboard:tag-suggest:Gift` suggestion; clicking it lands the tag
  on the row.
- `docs/ui-conventions.md`: document the 025 UI in the *Transactions
  table* section — the note icon (tooltip = the note) beside the flag/link
  icons, tag chips after the merchant, and the row editor popover
  (*Edit note…*/*Tags…*, Enter saves/adds, × removes, tag autocomplete).
  ~6 lines, matching the doc's existing style.
## Constraints
- ~50 changed lines + docs. Suggestions read `tag_totals` at render time:
  no new DB queries, no changes to `financi-db`.
- Selectors follow `page:thing:id`; button labels never end in an ellipsis.
- Gate green (`factory gate`).
