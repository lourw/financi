Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/migrations/0010_flag_rules.sql`: new migration — `flag_rules` table (name unique via `lower(name)` index, `min_amount_cents > 0` CHECK, optional `category_id`/`account_id` FKs ON DELETE CASCADE, optional `merchant_pattern`, `enabled` default 1) and rebuild of `flags` adding `'custom'` to the kind CHECK plus nullable `rule_id` → flag_rules ON DELETE CASCADE with `CHECK ((kind = 'custom') = (rule_id IS NOT NULL))`; existing rows copied (id, transaction_id, kind, detail, status), unique key recreated as `flags_unique (transaction_id, kind, IFNULL(rule_id, 0))`. No later migration had added an index on `flags` (grep confirmed), so none needed recreating.
- `crates/financi-db/src/lib.rs`: added `include_str!` line to `MIGRATIONS`; new test `flag_rules_migration_keeps_existing_flags`.
- `flags.rs` untouched: `insert_flag`'s unqualified `ON CONFLICT DO NOTHING` covers the new unique index (verified by the test's duplicate-'large' path and the custom-duplicate assertion).
## Tests
- `flag_rules_migration_keeps_existing_flags` in `crates/financi-db/src/lib.rs`: builds a v9 database by hand, inserts a 'large' flag, runs `migrate`; asserts the flag row survives unchanged (kind/detail/status, rule_id NULL), a `'custom'` flag with a `rule_id` inserts, a duplicate `(transaction_id, 'custom', rule_id)` is ignored by `ON CONFLICT DO NOTHING`, and the CHECK rejects `rule_id` on a non-custom kind. Confirmed it fails when the `include_str!` line is removed (fails on missing `flag_rules` table).
## Follow-ups
- None. `flag_rules` CRUD/evaluation and UI are later tasks of item 34.
