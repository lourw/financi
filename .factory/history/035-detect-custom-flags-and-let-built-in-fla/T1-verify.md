Verdict: PASS

## AC check
- AC1: ✅ `detect_flags` (flags.rs:91-97) now runs `detect_custom` after `detect_kinds` and sums counts; `detect_all_flags` untouched. `rule_matches` (flags.rs:325-350) checks |amount| > min (`abs() <= min → false`), category via `SELECT 1 FROM categories WHERE id = ?1 AND (id = ?2 OR parent_id = ?2)` (own category or direct subcategory, per packet), merchant-or-`description_raw` `contains` on lowercased strings, and `rule.account_id.is_none_or(...)`. Detail is `format!("Over {}", units(min))` → `Over $500.00`, flow-independent. Disabled rules filtered out. Tests `custom_rule_flags_matching_import_rows`, `disabled_rule_flags_nothing`, `merchant_pattern_is_case_insensitive` all fail if the corresponding behavior breaks (category check removed → count 3; enabled-filter removed → count 1; case-fold removed → miss row). `factory test crates/financi-db/src/flags/custom_tests.rs` PASS; `factory gate --item 35 --task 1` PASS.

Schema supports the design: `flags_unique ON flags(transaction_id, kind, IFNULL(rule_id, 0))` (0010_flag_rules.sql:33) gives one flag per (txn, rule) and makes `ON CONFLICT DO NOTHING` idempotent per rule; the CHECK forces rule_id iff kind='custom'.

## Findings
- [nit] `crates/financi-db/src/flags/custom_tests.rs`: no test for the exact boundary (|amount| == min_amount_cents must not flag) nor for `rule.account_id` matching. Both are implemented correctly (`abs() <= min`, `is_none_or`), but a regression there would pass the suite. Packet only required the three tests, so not blocking.
- [nit] Category matching is one level deep (direct `parent_id`) — grandchild categories of a rule's category won't match. This is exactly the query the packet specified; flagging only because AC1's "or one of its subcategories" is ambiguous about depth.

Constraint check: flags.rs +73/-3 ≤ 80 changed lines; diff touches only flags.rs, flags/custom_tests.rs, and visibility changes in flags/tests.rs — no scope creep, no debug code.
