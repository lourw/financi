## Goal
Schema for custom flag rules, existing flags preserved.
## Read first (only these)
- `crates/financi-db/migrations/0001_init.sql:86-95`: current `flags` table (frozen — never edit it).
- `crates/financi-db/migrations/0008_recurring.sql`: style of a recent migration.
- `crates/financi-db/src/lib.rs:196-210`: `MIGRATIONS` list (add one `include_str!` line); `:273-292` `migrate` (each migration runs in one transaction, so no `PRAGMA foreign_keys` toggling inside it).
- `crates/financi-db/src/lib.rs (tests: migrates_fresh_database_to_latest, migrate_is_idempotent)`.
## Do
1. `ls crates/financi-db/migrations` and create the next number, e.g. `0010_flag_rules.sql`.
2. `CREATE TABLE flag_rules (id INTEGER PRIMARY KEY, name TEXT NOT NULL, min_amount_cents INTEGER NOT NULL CHECK (min_amount_cents > 0), category_id INTEGER REFERENCES categories(id) ON DELETE CASCADE, merchant_pattern TEXT, account_id INTEGER REFERENCES accounts(id) ON DELETE CASCADE, enabled INTEGER NOT NULL DEFAULT 1); CREATE UNIQUE INDEX flag_rules_name ON flag_rules(lower(name));`
3. Rebuild flags: `CREATE TABLE flags_new (... same columns ..., kind TEXT NOT NULL CHECK (kind IN ('large','new_merchant','fx_fee','custom')), rule_id INTEGER REFERENCES flag_rules(id) ON DELETE CASCADE, CHECK ((kind = 'custom') = (rule_id IS NOT NULL)))`; `INSERT INTO flags_new (id, transaction_id, kind, detail, status) SELECT id, transaction_id, kind, detail, status FROM flags; DROP TABLE flags; ALTER TABLE flags_new RENAME TO flags; CREATE UNIQUE INDEX flags_unique ON flags(transaction_id, kind, IFNULL(rule_id, 0));` Recreate any index on `flags` that later migrations added (`rg -n "ON flags" crates/financi-db/migrations`).
4. `flags.rs (insert_flag)` uses `ON CONFLICT DO NOTHING` — check it still works with the new unique index (it should: an unqualified `ON CONFLICT DO NOTHING` covers any unique index); keep it compiling.
## Verify
- Add a test `flag_rules_migration_keeps_existing_flags` in `crates/financi-db/src/lib.rs` tests (or a sibling test module if one exists): open in memory, migrate to the version before yours (apply `MIGRATIONS[..n-1]` by hand as the existing tests do, or insert a flag, then run your migration's SQL), assert the flag row is unchanged and a `'custom'` flag with a `rule_id` inserts while a duplicate `(transaction_id, 'custom', rule_id)` is ignored by `ON CONFLICT DO NOTHING`.
- `cargo test -p financi-db`.
## Constraints
- ≤80 lines. Don't edit `0001_init.sql`.
