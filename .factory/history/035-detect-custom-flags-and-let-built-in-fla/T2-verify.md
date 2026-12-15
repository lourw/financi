Verdict: PASS

## AC check
- AC2: ✅ `rescan_flag_rule` (flags.rs:373) loads the rule, errors `DbError::InvalidFlagRule` on unknown id, returns 0 when disabled, then runs `detect_custom` over `candidates_where(conn, "1 = ?1", params![1])` — same FLAGABLE predicate as `detect_all_flags`, so "every flaggable transaction" holds. Proven by `rescan_flags_history_once` (pre-rule rows flagged: first rescan == 1, second == 0, disabled == 0, unknown id errors — each assert fails if the respective behavior breaks). Dismissed-never-recreated: unique index `flags_unique ON flags(transaction_id, kind, IFNULL(rule_id,0))` (0010_flag_rules.sql:33) has no status filter and `insert_rule_flag` uses `ON CONFLICT DO NOTHING`; `rescan_skips_dismissed` asserts rescan-after-dismiss returns 0 and exactly one flag remains with status `dismissed` — a partial (open-only) conflict key would make the count 2 and fail it. `list_flags_names_the_rule` proves `rule_name == Some("rule-50000-any")` for the custom row and `None` for built-ins via the LEFT JOIN. Re-export confirmed in lib.rs.

## Notes
- Focused tests PASS; full gate (fmt, clippy -D warnings, test suite) PASS.
- Scope: diff is exactly packet items 1–3; no FlagRow literals elsewhere (`rg "FlagRow \{" crates` finds only the struct and its single constructor); no debug code.
- Constraint ≤80 changed lines: implementation diff is 26 lines (flags.rs 23 + lib.rs 3); the packet's three mandated tests add 72, so the constraint is read as non-test and is met.

## Findings
- [nit] `crates/financi-db/src/flags/custom_tests.rs:155` (`list_flags_names_the_rule`): the built-in assertion is `rows.iter().filter(kind != custom).all(rule_name.is_none())` — vacuously true if built-in rows were dropped from `list_flags` entirely (e.g. LEFT JOIN → JOIN). Mitigated: pre-existing tests in `flags/tests.rs:628-670` exercise `list_flags` with only built-in flags and would fail such a regression, so no blocking risk. Fix: add `assert!(rows.iter().any(|r| r.kind != "custom"));`.
