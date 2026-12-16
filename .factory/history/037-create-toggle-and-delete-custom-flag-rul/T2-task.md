## Goal
Create custom rules from the page.
## Read first (only these)
- `crates/financi/src/ui/flags.rs` after T1.
- `crates/financi/src/ui/categories/render.rs (new_category_open form)`: an `inline_form` with inputs, Cancel and a primary add button.
- `crates/financi/src/ui/category_picker.rs:1-60` and its use in `crates/financi/src/ui/categories/pickers.rs`: building a sub-category `Select` from the catalog's shared choices.
- `crates/financi-db/src/flag_rules.rs (NewFlagRule, create_flag_rule)`, `crates/financi-db/src/flags.rs (rescan_flag_rule)`.
## Do
1. State: `new_rule_open`, inputs `new_rule_name`, `new_rule_amount`, `new_rule_merchant` (`InputState`), a sub-category `Select` entity (optional; if wiring the shared picker exceeds the budget, leave the category out and note it in STATUS), `new_rule_error: Option<String>`.
2. **New flag** button (`flags:new-rule`) in the section opens the form (`flags:new-rule-form`); **Add flag** (`flags:new-rule-add`) parses the amount (`"500"`, `"500.5"`, `"$1,200"` → cents; invalid → error "Enter an amount above 0"), then one `on_db` job: `create_flag_rule` then `rescan_flag_rule`, returning the count. Success: close form, reload rules, toast `Flagged {n} transactions`, emit `Changed(Domains::FLAGS)`. Error: show `new_rule_error` (`flags:new-rule-error`), keep inputs.
3. Update the *Flags* conventions paragraph (rules rows, New flag form).
## Verify
- Add `#[gpui::test] fn new_flag_rule_flags_history` in `crates/financi/src/ui/tests/flags.rs`: seed a -60 000 expense, open the section, open the form, type name "Big purchase" and amount "500" (see how other tests type into an `InputState`, e.g. `rg -n "set_value\|simulate_input" crates/financi/src/ui/tests | head`), click add, wait idle; assert a `flags:group:rule:Big purchase` group paints. Add `duplicate_flag_name_shows_error` for the error path.
## Constraints
- ≤80 changed lines (split the amount parser into a small tested fn if it helps).
