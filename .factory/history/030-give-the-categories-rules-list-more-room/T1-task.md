## Goal
Collapse the two-line add-rule `inline_form` into one centred row.
## Read first (only these)
- `crates/financi/src/ui/categories/render.rs:175-205`: `add_summary` and `add_preview`.
- `crates/financi/src/ui/categories/render.rs:577-720`: the add-rule form (Line 1 label+input, Line 2 controls).
- `crates/financi/src/ui/widgets.rs (inline_form)`: it is `items_end`; override with `.items_center()` on this form.
- `crates/financi/src/ui/tests/categories/rules_list.rs:80-134` (subcategory add flow) and `crates/financi/src/ui/tests/categories/rule_preview.rs` (summary/preview selectors).
## Do
1. Replace the inner two-line `v_flex` with one `h_flex().w_full().gap_2().items_center()`: `div().flex_1().min_w_0()` holding the pattern `Input` (selector `cat:pattern-input:add`; give the `InputState` the placeholder "Pattern" where it is created only if it is the Categories-only input — otherwise leave the placeholder alone), then the switch div, `sub_picker`, and the Add rule button. Drop the `field_label(muted, "Pattern")`.
2. Add `.items_center()` to this `inline_form(cx)` call.
3. Move `add_summary` out of the row: render it as its own line directly under the form (before `add_preview`), only when it is `Some`.
4. Grep tests for `cat:add-rule-row` / `Pattern` label geometry (`rg -n "add-rule-row|field_label|\"Pattern\"" crates/financi/src/ui/tests/categories`) and update any that assume two lines.
5. Update the *Categories* add-rule sentences in `docs/ui-conventions.md`.
## Verify
- Add `#[gpui::test] fn the_add_rule_form_is_one_line` in `crates/financi/src/ui/tests/categories/forms.rs`: select a parent with children (copy a seed from `rules_list.rs`), assert `cat:add-rule-row` height ≤ 56 px and the centres of `cat:pattern-input:add`, `cat:switch:add`, `cat:add-rule-btn:add` are within 1 px.
- `scripts/test-focused.sh` on `forms.rs`, `rules_list.rs`, `rule_preview.rs`, `layout.rs`.
## Constraints
- ≤80 changed lines in `render.rs` + test + doc. Don't touch the Edit row editor (`rule_editor_row`).
