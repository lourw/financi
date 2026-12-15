## Goal
`detect_flags` creates `custom` flags per matching enabled rule.
## Read first (only these)
- `crates/financi-db/src/flags.rs:60-160`: `Candidate`, `FLAGABLE`, `detect_flags`, `candidates_where`.
- `crates/financi-db/src/flags.rs (detect_kinds, insert_flag)`.
- `crates/financi-db/src/flag_rules.rs` (`FlagRule`, `list_flag_rules`).
- `crates/financi-db/src/flags/tests.rs:1-140`: `setup`, `add_import`, `add_txn`, `kinds` helpers.
## Do
1. Add `fn insert_rule_flag(conn, transaction_id, rule_id, detail) -> Result<usize>`: `INSERT INTO flags (transaction_id, kind, rule_id, detail) VALUES (?1, 'custom', ?2, ?3) ON CONFLICT DO NOTHING`.
2. Add `fn rule_matches(conn, rule: &FlagRule, row: &Candidate) -> Result<bool>`: amount check; category check = `row.category_id == Some(cat)` or the row's category has `parent_id = cat` (one query `SELECT 1 FROM categories WHERE id = ?1 AND (id = ?2 OR parent_id = ?2)`); merchant check on `row.merchant.unwrap_or(row.description)` lowercased `contains`; account check needs the row's account id — add `account_id` to `Candidate` and its SELECT.
3. Add `fn detect_custom(conn, candidates, rules: &[FlagRule]) -> Result<usize>` looping enabled rules × candidates; detail `format!("Over {}", units(rule.min_amount_cents))` with a local `units` (cents → `500.00`).
4. Call it from `detect_flags` after `detect_kinds` (sum the counts). Not from `detect_all_flags`.
## Verify
- New test file `crates/financi-db/src/flags/custom_tests.rs` (declare `#[cfg(test)] mod custom_tests;` in `flags.rs`; reuse helpers by making them `pub(super)` in `tests.rs` or copying the two you need): `custom_rule_flags_matching_import_rows` (rule > $500 in Dining: a -600 Dining row flagged, -400 Dining and -600 Groceries not), `disabled_rule_flags_nothing`, `merchant_pattern_is_case_insensitive`.
## Constraints
- ≤80 changed lines in `flags.rs` (tests extra but keep them short).
