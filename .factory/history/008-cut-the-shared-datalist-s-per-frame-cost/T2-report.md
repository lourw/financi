Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/widgets.rs`: AC2 — `ListHovers` window-global keyed by the list's `selector`, updated by a sticky row `on_hover` (hover-start only, so the queue's Edit-rule popover survives hover-end); the `actions` closure runs only for the hovered row (group headers always build theirs), other rows paint the fixed-width reserved spacer (visibility still via `group_hover`, so pixels are unchanged). AC3 — element ids are `(name, ix)` `ElementId`s (`{list}:row`, `{list}:cell` ns `ix*ncols+j`, `ElementId::named_usize("financi-group-toggle", ix)`); tooltips attach only to `Col::Flex` text cells and their `financi:tooltip:{text}` selector is built lazily inside the open-tooltip closure; shared `ROW_GROUP_NAME`/`GROUP_HEADER_NAME` consts replace per-row `format!`ed group names.
- `crates/financi/src/ui/tests/widgets.rs`: `ListHost.acts` records every line the `actions` closure is called with; new `datalist_actions_render_only_on_hover` test.

NOTE ON STATE: the packet said the implementation existed uncommitted in this worktree; it did not — the tree was clean (the 16:34 rescope reset it). The final verified diff was recovered from the rescope job log (`.factory/logs/jobs/20261202-163424-008-rescope.log`), re-applied, and confirmed to match the packet's diffstat exactly (198/72 + 147). Two deltas were then required to get the gate green: dropped `let _ =` on `host.update(...)` (clippy `let_unit_value`), and rustfmt's line-wrapping in the test's actions closure and the chevron id (applied from the gate diff; `factory fmt` is not a subcommand of this CLI).
## Tests
- `ui::tests::widgets::datalist_actions_render_only_on_hover` in `crates/financi/src/ui/tests/widgets.rs`: resting frame builds no row actions (space reserved), hover builds only the hovered row's, the entry is sticky after leaving, and the last column never shifts.
- Full gate green: every pre-existing list test passes with unchanged selectors (AC5), incl. the flex-cell tooltip test and the heading/rows/actions layout test.
## Follow-ups
- The 16:34 rescope discarded the verified-but-uncommitted T2 work this packet described; the overseer should not reset a worktree whose task it then calls "a continuation, NOT a restart".
- `factory fmt` (referenced by the builder instructions) does not exist in the factory CLI; formatting fixes had to be applied from the gate's diff output.
