-- 022 undo: a journal of inverse statements written by TEMP triggers that
-- `financi_db::undo` installs on the writer connection. The journal is
-- per-session: cleared at app startup and capped at the last 20 actions.
-- Imports and restores never activate the triggers (they keep their own
-- "Undo import"). 0001..0006 are frozen.

CREATE TABLE undo_actions (
  id         INTEGER PRIMARY KEY,
  label      TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE undo_log (
  seq       INTEGER PRIMARY KEY, -- replay order: undo replays DESC
  action_id INTEGER NOT NULL REFERENCES undo_actions(id) ON DELETE CASCADE,
  tbl       TEXT NOT NULL,       -- table + row the inverse statement
  row_id    INTEGER NOT NULL,    -- targets, for the stale-undo check
  inv_sql   TEXT NOT NULL        -- one statement undoing one row change
);
CREATE INDEX undo_log_action ON undo_log(action_id);
