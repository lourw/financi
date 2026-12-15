-- 034 custom flag rules: user-defined `flag_rules`, and `flags` gains a
-- nullable `rule_id` so a 'custom' flag records which rule fired. `flags`
-- is rebuilt (0001 is frozen); every existing flag row survives. The
-- unique key becomes (transaction_id, kind, rule_id-or-0), so one custom
-- flag per rule per transaction and one flag per other kind.

CREATE TABLE flag_rules (
  id               INTEGER PRIMARY KEY,
  name             TEXT    NOT NULL,
  min_amount_cents INTEGER NOT NULL CHECK (min_amount_cents > 0),
  category_id      INTEGER REFERENCES categories(id) ON DELETE CASCADE,
  merchant_pattern TEXT,
  account_id       INTEGER REFERENCES accounts(id) ON DELETE CASCADE,
  enabled          INTEGER NOT NULL DEFAULT 1
);
CREATE UNIQUE INDEX flag_rules_name ON flag_rules(lower(name));

CREATE TABLE flags_new (
  id             INTEGER PRIMARY KEY,
  transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
  kind           TEXT NOT NULL
                 CHECK (kind IN ('large', 'new_merchant', 'fx_fee', 'custom')),
  detail         TEXT,
  status         TEXT NOT NULL DEFAULT 'open'
                 CHECK (status IN ('open', 'dismissed', 'confirmed')),
  rule_id        INTEGER REFERENCES flag_rules(id) ON DELETE CASCADE,
  CHECK ((kind = 'custom') = (rule_id IS NOT NULL))
);
INSERT INTO flags_new (id, transaction_id, kind, detail, status)
  SELECT id, transaction_id, kind, detail, status FROM flags;
DROP TABLE flags;
ALTER TABLE flags_new RENAME TO flags;
CREATE UNIQUE INDEX flags_unique ON flags(transaction_id, kind, IFNULL(rule_id, 0));
