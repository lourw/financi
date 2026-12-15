Verdict: PASS

## AC check
- AC1: ✅ `the_add_rule_form_is_one_line` (tests/categories/forms.rs:759) asserts
  `cat:add-rule-row` height ≤ 56 px and `cat:pattern-input:add` / `cat:switch:add`
  centres within 1 px of `cat:add-rule-btn:add`; layout.rs's
  `the_regex_switch_lines_up_with_the_rule_fields` now centres input, switch,
  `cat:rule-subcategory-select:cat-add` and the button on one line (and its old
  "input above the line" assertion was removed, so a two-line regression fails
  both tests). Label removal proven: labels.rs moved `label:Pattern` from the
  paints list to the !paints list (fails if the label reappears, incl. under a
  subcategory). Summary placement proven: rule_preview.rs:126 shows
  `cat:add-rule-preview` while a pattern is typed, :299 asserts it is gone for
  an empty pattern; render.rs:683 renders it as a v_flex sibling after the
  inline_form, so it is its own line above `add_preview`. Focused runs of
  forms.rs, rules_list.rs, rule_preview.rs, layout.rs all pass; `factory gate
  --item 30 --task 1` PASS (fmt, clippy, full test suite).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/categories/render.rs:613`: AC1's parenthetical
  "placeholder Pattern" is not implemented — the input keeps the shared
  "Text or regex a description must contain" (`rules/mod.rs:561`). Correct per
  the packet ("otherwise leave the placeholder alone"): `rule_pattern` is the
  Rules page's state, also rendered at `rules/render.rs:632`, so setting
  "Pattern" would change that page. No test asserts either placeholder text;
  worth confirming the spec author accepted the shared placeholder.
- [nit] `crates/financi/src/ui/categories/render.rs` +86/−130 exceeds the
  packet's ≤80-changed-lines budget (≈300 incl. tests/docs). Almost all of it
  is mechanical re-indentation from deleting the two-line `v_flex` nesting;
  no scope creep — the forbidden `rule_editor_row` is untouched and only the
  packet's files changed. `.py(px(10.))` was not in the Do list but is needed
  to meet the AC's ≤56 px row height.
