## Goal
`financi_db::flag_rules` module with create and list (update/enable/delete follow in T3).
## Read first (only these)
- `crates/financi-db/src/flags.rs:295-376`: `FlagRow`, `list_flags`, `set_flag_status` (style, `DbError::UnknownFlag`).
- `crates/financi-db/src/lib.rs:20-40`: module list and re-exports; the `DbError` enum (`rg -n "pub enum DbError" -A40 crates/financi-db/src`).
## Do
1. New `crates/financi-db/src/flag_rules.rs` with `#[cfg(test)] mod tests;` and `src/flag_rules/tests.rs`.
2. `pub struct FlagRule { id, name, min_amount_cents, category_id: Option<i64>, merchant_pattern: Option<String>, account_id: Option<i64>, enabled: bool }` and `pub struct NewFlagRule` (same minus id/enabled).
3. `create_flag_rule(conn, &NewFlagRule) -> Result<i64>` and `list_flag_rules(conn) -> Result<Vec<FlagRule>>` ordered by `lower(name)`. Trim the name; empty name, `min_amount_cents <= 0`, or a duplicate (unique index violation on `lower(name)`) → new `DbError::InvalidFlagRule(String)` with a readable message ("A flag named X already exists"). Store an empty `merchant_pattern` as NULL. Put the validation in a private `fn validate(&NewFlagRule) -> Result<()>` that T3 reuses.
4. `pub mod flag_rules;` and re-export in `lib.rs`.
## Verify
- Tests in `src/flag_rules/tests.rs`: `creates_and_lists_rules_by_name`, `refuses_duplicate_name_any_case`, `refuses_non_positive_amount`.
## Constraints
- ≤135 lines including tests (amended in T2 fix round 1 — the original ≤80 was
  arithmetically infeasible: the two mandated structs plus `validate` plus the
  three named Verify tests exceed it before any logic, and rusqlite 0.37 has no
  `FromRow` derive. Delivered 82 + 49 = 131 rustfmt-stable lines.)
