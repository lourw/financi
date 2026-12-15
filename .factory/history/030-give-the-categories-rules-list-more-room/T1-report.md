Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/categories/render.rs`: collapsed the add-rule `inline_form` into one centred row — `.items_center()` + `.py(px(10.))` on the form; pattern `Input` in `div().flex_1().min_w_0()` (selector `cat:pattern-input:add` unchanged), then the switch div, `sub_picker`, and the Add rule button (all selectors kept); dropped the `field_label(muted, "Pattern")`; moved `add_summary` out of the row to its own line under the form, before `add_preview`, still only while a pattern is typed.
- `crates/financi/src/ui/tests/categories/forms.rs`: added `the_add_rule_form_is_one_line`.
- `crates/financi/src/ui/tests/categories/labels.rs`: `label:Pattern` moved from the present- to the absent-labels list (parent panel), and the subcategory assertion flipped to assert the form carries no pattern label.
- `crates/financi/src/ui/tests/categories/layout.rs`: the 3.42 alignment test now centres the Pattern input with the switch/picker/button instead of asserting it sits above the controls line; doc comment updated.
- `crates/financi/src/ui/tests/categories/rule_preview.rs`: summary assert message now says "its own line under the row".
- `docs/ui-conventions.md`: Categories add-rule sentences rewritten for the one-line centred form, the 10 px vertical padding (≤56 px row) and the summary's own line.
## Tests
- `the_add_rule_form_is_one_line` in `crates/financi/src/ui/tests/categories/forms.rs`: selects a parent with a child and proves `cat:add-rule-row` is ≤ 56 px tall (measures 54) and the centres of `cat:pattern-input:add` and `cat:switch:add` are within 1 px of `cat:add-rule-btn:add`.
- Focused run of the `financi` bin suite (478 tests) via `factory test .../forms.rs` — green, covering `rules_list.rs`, `rule_preview.rs`, `layout.rs`, `labels.rs`; full `factory gate --item 30 --task 1` PASS on the first attempt.
## Follow-ups
- AC1 mentions the placeholder "Pattern": `rule_pattern`'s `InputState` is shared with the Rules page add-row (`rules/render.rs`), and the packet says to leave the placeholder alone unless it is Categories-only, so it stays "Text or regex a description must contain". Giving the Categories input its own placeholder needs either a split state or a per-`Input` placeholder API.
- `.py_2_5()` on this form stretched the row to ~523 px in the gpui layout (reproduced, isolated to that call); used `py(px(10.))` instead. Possibly worth a `docs/gpui.md` pitfalls line.
- The render.rs diff counts ~216 lines, but most is re-indentation from collapsing the nested block; the file net-shrank and no code outside the packet's Do list was touched.
