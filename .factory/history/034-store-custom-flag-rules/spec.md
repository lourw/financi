## Problem
Flags come in three fixed kinds (`large`, `new_merchant`, `fx_fee`), enforced by a `CHECK` on `flags.kind` in the frozen `0001_init.sql`, with two global thresholds in `settings`. Users want their own named flags with their own thresholds ("Big purchase: any expense over $500", "Dining over $80", "Amazon over $100"). This item adds the storage and CRUD API; detection and UI follow in later items.
## Acceptance criteria
- **AC1**: A new migration adds a `flag_rules` table (`id`, `name` unique case-insensitively, `min_amount_cents` > 0, optional `category_id` → categories ON DELETE CASCADE, optional `merchant_pattern`, optional `account_id` → accounts ON DELETE CASCADE, `enabled` default 1) and rebuilds `flags` so `kind` also accepts `'custom'` with a nullable `rule_id` → flag_rules ON DELETE CASCADE, uniqueness on `(transaction_id, kind, IFNULL(rule_id, 0))`; every existing flag row (id, kind, detail, status) survives the migration.
- **AC2**: `financi_db::flag_rules` offers `create_flag_rule`, `update_flag_rule`, `set_flag_rule_enabled`, `delete_flag_rule` and `list_flag_rules` (by name); a duplicate name (any case) or a non-positive amount is refused with a `DbError`, and deleting a rule deletes its flags.
## Out of scope
- Detecting custom flags, the UI, built-in on/off switches.
## Assumptions
- Conditions are AND-ed: expense with |amount| > min, and (if set) in the category or one of its subcategories, merchant contains the pattern (case-insensitive), on the account.
- The migration number is the next free one in `crates/financi-db/migrations/` at build time (another in-flight item may take 0010).
