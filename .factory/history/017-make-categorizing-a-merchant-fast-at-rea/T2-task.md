## Read first (only these; use the line ranges)
- `crates/financi-db/src/queue.rs:29-60`, `:100-180`: groups, `categorize_group`, `pattern_matches_group`
- `crates/financi-db/src/worker.rs` (grep `categorize_group`, `RuleUse`)
## Do
- `pattern_matches_group`: pre-filter in SQL (`category_id IS NULL AND hidden = 0 AND instr(lower(description_raw), lower(?merchant_hint))`) when the merchant is a substring of the raw description; fall back to the scan otherwise. Keep semantics.
- New `categorize_group_with_use` returning `(rule_id, HashMap<i64, RuleUse>)`; `categorize_group` delegates.
- Tests: existing queue tests; add `categorize_group_with_use_matches_rule_use_stats`.
## Constraints
- ~100 changed lines.
