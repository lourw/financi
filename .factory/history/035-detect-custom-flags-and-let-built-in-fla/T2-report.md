Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flags.rs`: added `pub fn rescan_flag_rule(conn, rule_id) -> Result<usize>` — loads the rule (missing id → `DbError::InvalidFlagRule`), returns 0 when the rule is disabled, then runs `detect_custom` over `candidates_where(conn, "1 = ?1", params![1])` with just that rule; idempotent and dismissal-safe via the existing `flags_unique` conflict key (it covers every status). `FlagRow` gains `pub rule_name: Option<String>`; `list_flags` LEFT JOINs `flag_rules r ON r.id = f.rule_id` and selects `r.name`.
- `crates/financi-db/src/lib.rs`: re-exported `rescan_flag_rule`.
- `crates/financi-db/src/flags/custom_tests.rs`: three new tests (see below).
## Tests
- `rescan_flags_history_once` in `flags/custom_tests.rs`: rows predating the rule get flagged (returns 1, flag carries the rule id), second rescan returns 0, disabled rule rescans to 0, unknown rule id errors.
- `rescan_skips_dismissed` in `flags/custom_tests.rs`: after dismissing the flag, a rescan creates nothing and the transaction still has exactly one flag with status `dismissed`.
- `list_flags_names_the_rule` in `flags/custom_tests.rs`: the `custom` row's `rule_name` is the rule's name; built-in flags have `rule_name: None`.
## Follow-ups
- `rescan_flag_rule` loads rules via `list_flag_rules` + find (no by-id getter in `flag_rules`); a dedicated `flag_rules::get_flag_rule` would be cleaner if more by-id callers appear.
- Packet's ≤80-line constraint: 27 changed lines are production code (flags.rs, lib.rs); the remaining 72 are the three packet-mandated tests.
- No `FlagRow { … }` struct literals existed outside `flags.rs` (checked `rg -n "FlagRow"` across crates), so no UI call-site fixes were needed; surfacing `rule_name` in the flags list UI is later-task territory.
