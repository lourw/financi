## Goal
Finish the `financi_db::flag_rules` API.
## Read first (only these)
- `crates/financi-db/src/flag_rules.rs` (from T2: `FlagRule`, `NewFlagRule`, `validate`, `DbError::InvalidFlagRule`).
- `crates/financi-db/src/flag_rules/tests.rs` (T2's test helpers).
## Do
1. `update_flag_rule(conn, id, &NewFlagRule) -> Result<()>` (validate; duplicate name → same error as create), `set_flag_rule_enabled(conn, id, bool) -> Result<()>`, `delete_flag_rule(conn, id) -> Result<()>`. Unknown id (0 rows changed) → `DbError::InvalidFlagRule("unknown flag rule".into())`.
2. Re-export the three in `lib.rs`.
## Verify
- Tests in `src/flag_rules/tests.rs`: `updates_and_toggles_a_rule`, `unknown_rule_is_refused`, `delete_removes_its_flags` (seed an account/import/transaction the way `crates/financi-db/src/flags/tests.rs` does, insert a `('custom', rule_id)` flag directly, delete the rule, assert the flag is gone — needs `PRAGMA foreign_keys = ON`, which `open_in_memory` sets).
## Constraints
- ≤80 lines including tests.
