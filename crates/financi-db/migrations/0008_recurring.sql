-- 023 recurring detection (v1.3): one row per detected recurring merchant
-- (`detect_recurring`), plus the transactions that make up each series.
-- `status` starts at 'auto'; the UI can confirm or ignore a series and
-- re-running detection keeps a non-'auto' status. 0001..0007 are frozen.

CREATE TABLE recurring_series (
  id           INTEGER PRIMARY KEY,
  merchant     TEXT    NOT NULL UNIQUE,
  cadence_days INTEGER NOT NULL,
  amount_cents INTEGER NOT NULL,
  first_seen   TEXT    NOT NULL,
  last_seen    TEXT    NOT NULL,
  status       TEXT    NOT NULL DEFAULT 'auto'
               CHECK (status IN ('auto', 'confirmed', 'ignored'))
);

CREATE TABLE recurring_members (
  series_id      INTEGER NOT NULL REFERENCES recurring_series(id) ON DELETE CASCADE,
  transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
  PRIMARY KEY (series_id, transaction_id)
);
