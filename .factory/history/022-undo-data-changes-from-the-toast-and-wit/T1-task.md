## Goal
Generic undo journal using SQLite triggers (the sqlite.org undo/redo pattern).
## Read first (only these; use the line ranges)
- `crates/financi-db/src/lib.rs:163-248`: `open`, `migrate` (register the new migration; triggers can be TEMP triggers created in `open`)
- `crates/financi-db/migrations/0001_init.sql`: `transactions`, `categories` columns
- `crates/financi-db/migrations/0002_categorize.sql`: `category_rules`
## Do
- Next free numbered migration (`0007_undo.sql` unless taken — check the directory): `undo_actions`, `undo_log`.
- `src/undo.rs`: on `begin_action`, set an `active` flag (a one-row temp table the triggers check with `WHEN`), triggers `AFTER INSERT/UPDATE/DELETE` write inverse SQL (`DELETE ... WHERE rowid=`, `UPDATE ... SET col=old WHERE rowid=`, `INSERT ... VALUES(old...)`) with the current action id; `end_action` clears the flag and trims to 20; `undo_action` replays in reverse seq and deletes the entries; `clear_undo` at startup.
- Tests in `src/undo/tests.rs`: insert/update/delete round-trips per table; cap at 20; inactive changes not logged.
## Constraints
- ~150 changed lines. No UI.
