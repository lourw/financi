Verdict: PASS

## AC check
- AC2: ✅ All five fns exist in `flag_rules.rs` and are re-exported (`lib.rs:27-28`).
  - dup name any case → `DbError::InvalidFlagRule`: `refuses_duplicate_name_any_case` (tests.rs:33) + UNIQUE index on `lower(name)` (0010_flag_rules.sql:16); fails if constraint or error-mapping removed.
  - non-positive amount → `DbError`: `refuses_non_positive_amount` (tests.rs:43) against `validate` (flag_rules.rs:33).
  - update/toggle semantics: `updates_and_toggles_a_rule` (tests.rs:55) checks in-place update, trim, empty pattern NULL, `enabled` preserved, dup-on-update refused, validate on update.
  - unknown id → "unknown flag rule": `unknown_rule_is_refused` (tests.rs:75) covers update/set/delete via `touched()`.
  - delete cascades flags: `delete_removes_its_flags` (tests.rs:87) seeds account/import/transaction + `('custom', rule_id)` flag, `open_in_memory` sets `foreign_keys=ON` (lib.rs:267), schema has `ON DELETE CASCADE` (0010:26); test fails if cascade dropped. Not tautological.
- Focused tests: PASS. Gate (`--item 34 --task 3`): fmt/lint/test PASS.

## Findings
- [nit] `crates/financi-db/src/flag_rules.rs:59-64`: the 6-line UNIQUE→`InvalidFlagRule` match is now duplicated verbatim in create and update (81-86); the `dup_err` helper this commit deleted expressed it once. Scenario: a future change to the dup error must be edited in two places and can silently diverge. Fix: restore a shared `dup_err(&name)` helper.
- [nit] Task diff is +97/-1 lines (92 non-blank) vs the packet's ≤80 budget. All lines are in-scope (three fns, re-export, the three named tests); no scope creep, but the inlined dup-mapping above accounts for ~12 of the overage.

No correctness bugs found: create/update validate before touching the DB (single atomic statement), same-value toggles still count as changed rows in SQLite, FK/other SQL errors pass through unmapped.
