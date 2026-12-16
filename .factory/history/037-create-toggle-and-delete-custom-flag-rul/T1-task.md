## Goal
Show, toggle and delete custom rules in the Flag rules section.
## Read first (only these)
- `crates/financi/src/ui/flags.rs (thresholds_section, toggle_thresholds, set_status)` after item 036: section layout, the settings load, the `on_db` write + `PageEvent::Changed(Domains::FLAGS)` pattern.
- `crates/financi-db/src/flag_rules.rs` (`list_flag_rules`, `set_flag_rule_enabled`, `delete_flag_rule`, `FlagRule`).
- `crates/financi/src/ui/categories/render.rs (confirm_label)`: the two-click delete wording ("Click again to delete").
- `crates/financi/src/ui/tests/flags.rs` (open/seed helpers).
## Do
1. Page state `rules: Vec<FlagRule>`, `armed_delete: Option<i64>`; load `list_flag_rules` together with the settings when the section opens, and reload after each rule write.
2. Render one row per rule after the built-ins: `Switch` (`flags:rule-switch:{id}`) → `set_flag_rule_enabled`; name; muted summary (amount via `flow::money(-cents)` absolute or a plain `$` format; category name looked up from the page's catalog snapshot if available, else omit; merchant pattern quoted); `Button` Delete ghost xsmall (`flags:rule-delete:{id}`), first click arms ("Click again to delete"), second calls `delete_flag_rule` and emits `Changed(Domains::FLAGS)`.
## Verify
- Add `#[gpui::test] fn custom_rule_toggles_and_deletes` in `crates/financi/src/ui/tests/flags.rs`: seed a rule with `create_flag_rule`, open the section, assert `flags:rule:<id>` paints; click the switch, wait idle, assert disabled in the DB; click delete twice, wait idle, assert the rule is gone.
## Constraints
- ≤80 changed lines.
