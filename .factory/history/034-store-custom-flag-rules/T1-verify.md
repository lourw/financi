Verdict: PASS

## AC check
- AC1: ✅ `flag_rules_migration_keeps_existing_flags` (crates/financi-db/src/lib.rs:370) migrates a v9 DB holding a flag (id=7, kind='large', detail, status='dismissed'), asserts the row is unchanged after 0010, that a ('custom', rule_id=1) flag inserts, a duplicate `(transaction_id,'custom',rule_id)` is ignored via unqualified `ON CONFLICT DO NOTHING`, and that the kind/rule_id CHECK rejects 'large' with a rule_id. Schema in 0010_flag_rules.sql matches every AC1 clause: min_amount_cents>0 CHECK, category_id/account_id FKs ON DELETE CASCADE, `flag_rules_name` unique on lower(name), enabled default 1, flags rebuilt with 'custom' + nullable rule_id → flag_rules ON DELETE CASCADE, unique index on (transaction_id, kind, IFNULL(rule_id,0)). `0001_init.sql` untouched; only its frozen `flags` table existed and no later migration added indexes or FK parents on `flags` (rg over migrations), so nothing else needed recreating. `insert_flag` (crates/financi-db/src/flags.rs:292) uses unqualified `ON CONFLICT DO NOTHING`, which the new unique index still satisfies for non-custom kinds (rule_id NULL → 0).

## Findings (FAIL only if at least one is blocking)
- [nit] crates/financi-db/migrations/0010_flag_rules.sql:15: no test inserts two flag_rules names differing only in case to prove the `flag_rules_name` unique index actually rejects them. Scenario: someone later drops the index and nothing fails. Packet's Verify didn't require it; add a one-line negative test in T2.
- [nit] crates/financi-db/src/lib.rs:432: negative CHECK test covers 'large' with rule_id but not 'custom' with NULL rule_id (same CHECK, so enforcement is proven transitively).

Tests: `factory test crates/financi-db/src/lib.rs` PASS; `factory gate --item 34 --task 1` PASS (fmt, clippy, full suite).
