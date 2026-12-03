Verdict: PASS

## AC check
- AC2: ✅ `datalist_actions_render_only_on_hover` — resting frame builds zero row actions (fails on the old build-every-row behavior), hovering builds exactly the hovered row's, the build follows the hover, the last hovered row stays built (sticky), and `wh:row:1:c2`'s x is unchanged across hover (spacer `div().w(px(w))` is unconditional at widgets.rs:895-901). Group headers always build — allowed by the AC.
- AC3: ✅ row/cell ids are `(name, ix)` ElementId tuples (widgets.rs:882, 916, 983); only two `format!`s per render (the ns strings), none per row; the tooltip's `financi:tooltip:{text}` string is built inside the open-tooltip closure (widgets.rs:263).
- AC5: ✅ all pre-existing selectors (`wh:row:N`, `:act`, `:cN`, `{selector}:toggle`, `financi:tooltip:*`) unchanged; grep shows zero references to the retired `financi-row-`/`financi-cell-` id strings; full `ui/tests/widgets.rs` focused run PASS and `factory gate --item 8 --task 2` fully green (fmt/lint/test).

Flex-only tooltip attachment matches docs/ui-conventions.md ("a Flex text column … ellipsizes with a tooltip"); `a_flex_text_cell_tooltips_its_full_text` still passes. ListHovers keys are the callers' static, distinct selectors — no cross-list collisions. Only the two permitted files touched.

## Findings
- [nit] git: the brief's commit 5060616e6046 is empty; all T2 content is in its parent de3ce5d (same message). Harmless for the squash workflow, but the pair is redundant.
- [nit] `crates/financi/src/ui/widgets.rs:914-917`: single-cell rows (`single == true`) never render the actions child yet still get the `on_hover` listener when the list has actions — hovering an in-line editor row updates ListHovers and notifies the host for no benefit. Gate `on_hover` on `hover_actions && !single`.
- [nit] `crates/financi/src/ui/widgets.rs:433`: ListHovers entries are never pruned when a list unmounts; bounded by the handful of static selectors, and a stale entry only pre-builds one invisible row's actions after remount — acceptable, noting for the record.
