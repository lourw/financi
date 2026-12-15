Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flags.rs`: `Candidate` + its SELECT gain `account_id`;
  `detect_flags` now loads `flag_rules` after `detect_kinds` and adds the
  `detect_custom` count (`detect_all_flags` untouched, per packet); new
  `insert_rule_flag` (`ON CONFLICT DO NOTHING` on the 0010 unique index
  incl. `rule_id`), `rule_matches` (|amount| over min; rule category or
  direct subcategory; merchant-or-raw-description case-insensitive
  `contains`; account), `detect_custom` (enabled rules × candidates, detail
  `Over $500.00` via local `units`); module doc lists the `custom` kind.
  73+/3− (≤80 constraint).
- `crates/financi-db/src/flags/tests.rs`: `setup`, `add_import`, `add_txn`
  made `pub(super)` for reuse.
- `crates/financi-db/src/flags/custom_tests.rs` (new, declared in `flags.rs`):
  the three packet tests.
## Tests
- `custom_rule_flags_matching_import_rows` in `flags/custom_tests.rs`: rule
  > $500 in Dining flags the -600 Dining row (detail `Over $500.00`,
  `rule_id` recorded) and a direct-subcategory row; -400 Dining and -600
  Groceries are not; `detect_flags`'s return count includes custom flags.
- `disabled_rule_flags_nothing`: disabled rule + matching -900 row ⇒ zero
  custom flags.
- `merchant_pattern_is_case_insensitive`: "cafe" matches "CAFE LUNA"
  merchant, falls back to raw description when merchant is NULL, rejects
  "Books".
- Failed first (0 custom flags) before the implementation; full suite green
  after.
## Follow-ups
- The packet's `units` (cents → `500.00`) contradicted AC1's `Over $500.00`;
  resolved as `units(cents) -> "$500.00"` so detail matches the AC text.
  No thousands separators (UI `flow::money` is unavailable from the DB
  crate); revisit if rule amounts grow large.
- Amount predicate implemented literally per AC1 (|amount| > min), so
  income rows above the minimum can also match; the packet didn't say.
- Category match covers the rule's category + direct children only (the
  packet's one-level `parent_id` query); deeper nesting is not matched.
- `factory fmt` has no `format_fix` configured; formatting was fixed by
  hand against the gate's diff log.
