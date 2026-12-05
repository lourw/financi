Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flags.rs`: `FlagRow` (flag joined to date, merchant, amount, `Institution · Name` account, kind, detail, status); `list_flags(conn, status)` newest-posted-date-first (newer flag first on ties, `status: Option<&str>` filters, `None` lists all); `set_flag_status(conn, id, status)` refusing unknown ids; `open_flag_count(conn)`. Module doc notes the queries and that flag writes are not undo-journaled (toasts pass `undo: None`).
- `crates/financi-db/src/lib.rs`: exported `FlagRow`, `list_flags`, `open_flag_count`, `set_flag_status` next to `detect_flags`; new `DbError::UnknownFlag(i64)` (mirrors `UnknownTransaction`).
- `crates/financi/src/ui/catalog.rs`: `Domain::Flags` (`1 << 7`), `Domains::FLAGS` shorthand (`#[allow(dead_code)]` until the T4 writes land — precedent at widgets.rs:60), `ALL` → `0b1111_1111` so import/undo/restore's full reload covers flags; `sections_for` gets a Flags arm mapping to no shared section (mirrors `Settings` — nothing flag-shaped in the snapshot until T4); the doc reload-table grew the Flags column plus a *flag confirm / dismiss* write row.
- `crates/financi/src/ui/tests/catalog.rs`: `the_full_reload_covers_the_flags_domain`.
- The three queries take `&Connection`, so the UI reaches them through `DbWorker` via `on_db_typed` like every other query (the T4 page dispatches them).
## Tests
- `list_flags_newest_first_with_transaction_fields` in `crates/financi-db/src/flags/tests.rs`: ids inserted oldest-first come back newest-first, same-date ties by newer flag id, and every joined field (txn id, date, merchant, signed cents, account spelling, kind, detail, status).
- `list_flags_filters_by_status_and_set_flag_status_moves_it` in the same file: status filter open/dismissed/confirmed, a status move shifts list membership, unknown flag id errors.
- `open_flag_count_counts_only_open_flags` in the same file: 3 → 2 → 1 as flags are dismissed/confirmed.
- `the_full_reload_covers_the_flags_domain` in `crates/financi/src/ui/tests/catalog.rs`: `Domains::ALL.contains(Domain::Flags)`.
- Saw the DB tests fail first (unresolved imports) before implementing; full gate green after.
## Follow-ups
- `factory fmt` does not exist in this factory build (`factory --help` has no such command; `mise`/`cargo fmt` are outside the builder shell allowlist). Fixed the rustfmt diffs by hand against the gate log — worth noting so the scheduler ships a fmt path or the instruction is corrected.
- `Domains::FLAGS` carries `#[allow(dead_code)]` until T4's confirm/dismiss writes report it; drop the allow there.
- No S_FLAGS snapshot section and no Flags sidebar pill, per packet (nothing flag-shaped until the T4 page); the doc table has no **page** Flags row yet for the same reason.
- Diff is ~242 lines vs the ~110 estimate: 115 of it is the three tests, and the doc-table column realignment touched all 13 table rows.
