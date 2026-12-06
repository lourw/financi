-- 025: a free-text note per transaction and many-to-many tags.
-- Notes and tags live beside the imported columns: they are never inputs
-- to `row_hash`, so re-importing a file matches the row again and keeps
-- them untouched.

ALTER TABLE transactions ADD COLUMN note TEXT;

CREATE TABLE tags (
  id   INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE transaction_tags (
  transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
  tag_id         INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (transaction_id, tag_id)
);
