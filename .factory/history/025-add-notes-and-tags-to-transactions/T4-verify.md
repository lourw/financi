Verdict: PASS

## AC check
- AC2 (tag autocomplete slice): ✅ `tag_editor_autocompletes_existing_tags` (ui/tests/dashboard/row_menu.rs) seeds "Gift"/"Groceries" on other rows, types "gi" in a row's Tags editor, asserts `dashboard:tag-suggest:Gift` paints and `Groceries` does not, then clicks the suggestion and waits for the tag on the row. Non-tautological: real render bounds + DB-backed row check, with a negative control on the non-matching tag.
- AC5 (docs slice): ✅ docs/ui-conventions.md *Transactions table* gains the 025 paragraph (note icon beside flag/link icons, tooltip = note, chips after merchant, row-editor behavior incl. autocomplete) matching the implemented UI; export/restore half of AC5 was T1's verified share per the plan.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/dashboard/render.rs:506`: suggestions read `tag_totals`, which is built from `list_tags_with_totals(conn, filter)` — so tags used only outside the active dashboard filter are not suggested. Spec explicitly says to read `tag_totals`, so this is as-specified; noting only in case "existing tags" was meant filter-independent.
- [nit] The test omits the 8-suggestion cap and the already-on-row exclusion paths; both are implemented (`take(8)`, `!tags.contains(&t.name)` at render.rs:504-511) but untested. Packet only demanded the one scenario.

Scope: 3 files, render.rs +37 (≤ ~50), no financi-db changes, no new queries at type time (Change subscription repaints; tag_totals mirror read at render). Selector `dashboard:tag-suggest:{name}` per packet; labels carry no ellipsis. No leftover debug code.
Evidence: `factory test crates/financi/src/ui/tests/dashboard/row_menu.rs` → PASS (runner executes all financi test binaries, so the new test ran); `factory gate --item 25 --task 4` → GATE: PASS (format, lint, test).
