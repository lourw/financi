## Goal
`add_rule_with_use` re-evaluates only rows the new pattern matches.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/rules.rs:60-135`: `add_rule`, `add_rule_with_use`, `update_rule_with_use`
- `crates/financi-db/src/rules.rs:175-260`: `reapply_rules_with_use`, `RuleUse`, `rule_use_stats`
- `crates/financi-core/src/rules.rs:380-480`: `CompiledRules::winning`/`winner_ids`, `winning_rule`, `pattern_matches`
- `crates/financi-db/src/rules.rs:880-910`: `reapply_rules_over_many_rows_and_regex_rules_is_fast` test pattern
- `crates/financi-db/tests/perf_scale.rs:1-60`: scale perf test pattern
## Do
- New `apply_new_rule(tx, rule_id) -> Result<()>`: select unlocked rows whose description matches the new pattern (SQL `instr(lower(..))` for substring; for regex, iterate rows with the compiled regex), compute `winner_ids` with all rules for just those rows, update changed ones.
- `add_rule_with_use` uses it, then computes use counts incrementally: start from cached-free `rule_use_stats`-equivalent only for affected rules? Simpler and still correct: keep a full count pass but only via a single `SELECT category rule` aggregate — if that's not possible, return counts by calling `rule_use_stats` (document the cost) and leave the faster counts to a follow-up. Correctness first.
- Test `incremental_apply_matches_full_reapply` (random patterns over seeded rows: both paths yield identical `category_id` per row).
- Ignored perf test `perf_categorize_group_at_scale` (LARGE seed, < 50 ms).
## Verify
- `factory test crates/financi-db/src/rules.rs`, then the full gate.
## Constraints
- ~140 changed lines. Don't change `reapply_rules` semantics (still used by imports and rule edits/deletes).
