Verdict: PASS

## AC check
- AC2 (T2 slice): ✅ `creates_and_lists_rules_by_name` proves create + list-ordered-by-lower(name) (would fail if ORDER BY regressed to byte order); `refuses_duplicate_name_any_case` proves dup-any-case → `DbError::InvalidFlagRule` with the exact "A flag named COFFEE already exists" message and no row inserted; `refuses_non_positive_amount` covers 0 and -5 plus blank name (without `validate`, the table CHECK would raise a non-`InvalidFlagRule` error and the `matches!` would fail — not tautological). `update_flag_rule`/`set_flag_rule_enabled`/`delete_flag_rules` and flag-cascade are explicitly deferred to T3 by the packet; migration 0010 already provides `ON DELETE CASCADE` on `flags.rule_id`. Full AC2 verifiable only after T3.
- Packet Do: ✅ module + sibling tests file; both structs as specified; private `validate` (flag_rules.rs:29) for T3 reuse; name trimmed, empty/whitespace pattern stored NULL (flag_rules.rs:44-45); `pub mod` + re-export (lib.rs:26-27). All three mandated test names present.
- Constraint ≤135 lines: ✅ 82 + 49 = 131.
- Tests: focused `factory test crates/financi-db/src/flag_rules/tests.rs` PASS; `factory gate --item 34 --task 2` PASS (fmt, clippy, full suite).

## Findings
- [nit] `crates/financi-db/src/flag_rules.rs:53`: duplicate detection matches SQLite's error text via `starts_with("UNIQUE constraint failed")`. Today `flag_rules` has exactly one unique constraint so this is correct and tested; if a future unique constraint is added to the table, its violation would be misreported as a name conflict. Fix (later, optional): match on the message containing `flag_rules.lower(name)` or use the extended-error-code API.

No blocking issues: commit touches only the two packet files, no leftover debug code, no scope creep.
