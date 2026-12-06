Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/dashboard/render.rs`: tag autocomplete in `row_editor_panel` (Tags kind only) — while the input holds text, up to 8 names from `self.tag_totals` whose name contains it (case-insensitive), excluding tags already on the row, render as ghost `xsmall` Buttons calling `add_row_tag(txn, name, …)` under selector `dashboard:tag-suggest:{name}`. Read at render time off the load-refreshed mirror; no new DB queries, no `financi-db` changes. (Clippy fix: `tags.contains(&t.name)`; layout applied per the format log since `factory fmt` does not exist in this build.)
- `crates/financi/src/ui/tests/dashboard/row_menu.rs`: new test `tag_editor_autocompletes_existing_tags`.
- `docs/ui-conventions.md`: 025 bullet in the transactions-table bullets (*Tables and lists* — the doc has no standalone "Transactions table" heading): note icon (tooltip = the note) beside the flag/link icons, tag chips after the merchant, and the row editor popover (*Edit note…*/*Tags…*, Enter saves/adds, × removes, autocomplete of up to 8 matching existing tags).
## Tests
- `tag_editor_autocompletes_existing_tags` in `crates/financi/src/ui/tests/dashboard/row_menu.rs`: seeds "Gift" and "Groceries" on two rows via `add_tag` (third row untagged), types "gi" in the third row's Tags editor — `dashboard:tag-suggest:Gift` paints, `dashboard:tag-suggest:Groceries` does not — and clicking the suggestion lands the tag on the row. Written first; failed on the missing suggestion before the render change.
## Follow-ups
- Suggestions list `tag_totals`, which refreshes on the launch trip and while "Show tag totals" is on (025 T2's rule), so a tag *created* since the last such trip is not suggested until one refreshes the mirror — accepted under the packet's "no new DB queries" constraint.
- The doc wording places the 025 UI in *Tables and lists* (transactions-table bullets); if a dedicated Transactions-table section is ever split out, the bullet moves with it.
