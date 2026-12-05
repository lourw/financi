## Goal
Flag queries/actions through `DbWorker` with a FLAGS change domain.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/flags.rs:1-40`: T1/T2 module (detection lives here; the new queries go below it) — flag `status` is `'open'|'dismissed'|'confirmed'` per `crates/financi-db/migrations/0001_init.sql:86-95`
- `crates/financi/src/ui/catalog.rs:15-125`: `Domain`, `Domains` (u8 with 7 bits used; `ALL` = `0b0111_1111` must grow to include the new bit)
- `crates/financi/src/ui/page.rs:46-89`: `PageEvent`, page `DEPENDS` (022 grew the enum: `Toast` now carries `undo: Option<(i64, SharedString)>` — flag writes are not undo-journaled, so flag toasts pass `None`)
## Do
- In `crates/financi-db/src/flags.rs`: `list_flags(conn, status) -> Vec<FlagRow>` (flag + date, merchant, amount, account, kind, detail; newest first), `set_flag_status(conn, id, status)`, `open_flag_count(conn)`; export them next to `detect_flags` at `crates/financi-db/src/lib.rs:26-27`.
- `Domain::Flags` (`1 << 7`, catalog.rs:62-71); `Domains::FLAGS` shorthand; `ALL` = `0b0111_1111` → `0b1111_1111` (catalog.rs:87) so imports' `ALL` reload covers it. `sections_for` (catalog.rs:154-184) maps `Flags` to no shared section yet (nothing flag-shaped is in the snapshot until the T4 page; mirror the `Settings` arm).
## Verify
- DB tests in `crates/financi-db/src/flags/tests.rs`: order, status change, count. UI catalog test (`crates/financi/src/ui/tests/catalog.rs`) that `Domains::ALL` contains FLAGS.
## Constraints
- ~110 changed lines.
