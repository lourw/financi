## Goal
Saving a rule can flag existing transactions; the list knows each custom flag's rule.
## Read first (only these)
- `crates/financi-db/src/flags.rs (candidates_where, detect_custom, FlagRow, list_flags)`.
- `crates/financi/src/ui/catalog.rs` and `crates/financi/src/ui/tests/catalog.rs`: grep `FlagRow {` — any struct literal must gain the new field.
## Do
1. `pub fn rescan_flag_rule(conn, rule_id) -> Result<usize>`: load the rule (error `DbError::InvalidFlagRule` if missing), `candidates_where(conn, "1 = ?1", params![1])` (all flaggable rows), run `detect_custom` with just that rule (even if it is disabled? No — return 0 when disabled).
2. `FlagRow` gains `pub rule_name: Option<String>`; `list_flags` LEFT JOINs `flag_rules r ON r.id = f.rule_id` and selects `r.name`.
3. Re-export `rescan_flag_rule` in `lib.rs`; fix every `FlagRow { .. }` literal (`rg -n "FlagRow \{" crates`).
## Verify
- In `custom_tests.rs`: `rescan_flags_history_once` (rows before the rule existed get flagged; second rescan returns 0), `rescan_skips_dismissed` (dismiss the flag, rescan, still one flag with status dismissed), `list_flags_names_the_rule`.
## Constraints
- ≤80 changed lines.
