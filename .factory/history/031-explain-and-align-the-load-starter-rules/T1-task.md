## Goal
A self-explaining, aligned starter-rules form.
## Read first (only these)
- `crates/financi/src/ui/categories/render.rs (the when_some(self.starter_preview ...) block near the page body)`: the current `cat:starter-form` `inline_form`.
- `crates/financi-db/src/starter_pack.rs:60-82`: `PlannedRule`, `StarterPlan` (`new_categories: Vec<(String, String)>` = (parent, child)).
- `crates/financi/src/ui/widgets.rs (inline_form, field_label)`.
- `crates/financi/src/ui/tests/categories/starter_pack.rs` (whole file, ~120 lines): fixture and current assertions.
## Do
1. Turn the form's body into a `v_flex().w_full().gap_2()` inside `inline_form(cx)`: the `Starter rules` label, `cat:starter-help` (text_sm, muted, the AC1 sentence), the existing `cat:starter-summary`, and, when `self.starter_create_missing && !plan.new_categories.is_empty()`, `cat:starter-new-categories` (text_xs, muted, "New categories: Food › Groceries, …" — first 6 then "and N more").
2. Below them, `h_flex().w_full().justify_end().items_center().gap_2()` with the checkbox, Cancel and Load (keep their ids and selectors; give the checkbox wrapper selector `cat:starter-create-missing`).
3. Add a short line about the help text to the Categories paragraph of `docs/ui-conventions.md` (search "starter").
## Verify
- Extend `load_starter_rules_confirms_and_applies` or add `#[gpui::test] fn the_starter_form_explains_and_aligns` in `crates/financi/src/ui/tests/categories/starter_pack.rs`: open the form with `seed_starter_rows`; assert `cat:starter-help` paints, `cat:starter-new-categories` paints when the plan has new categories (and not after clicking the checkbox off); assert the vertical centres of `cat:starter-create-missing`, `cat:starter-form-cancel`, `cat:starter-load` are within 1 px.
## Constraints
- ≤80 changed lines. Don't change mutation logic in `mutations.rs`.
