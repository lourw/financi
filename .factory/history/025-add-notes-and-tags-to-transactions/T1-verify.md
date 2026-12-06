Verdict: PASS

## AC check
- AC1: ✅ `0009_notes_tags.sql` is the next free number; note TEXT nullable, tags UNIQUE COLLATE NOCASE, compound PK. `migration_adds_note_column_and_tag_tables` asserts case-insensitive uniqueness, duplicate-pair rejection, cascade. API `set_note`/`add_tag`/`remove_tag`/`list_tags_with_totals(conn, filter)` re-exported and covered (`set_note_round_trip_and_clear`, `add_and_remove_tag_is_case_insensitive_and_prunes`, `list_tags_with_totals_respects_filter` — period, account and hidden-row filters). `reimport_keeps_notes_and_tags_and_hash_unchanged` re-commits the file through `commit_import` and asserts no duplicate row, note kept, `row_hash` byte-equal, tag link intact — it fails if notes/tags ever feed the hash or the import clobbers them.
- AC5: ✅ `export_and_restore_round_trips_notes_and_tags` exports a real zip, wipes note/links, restores, asserts both back. CSV: `note_and_tags_columns` checks the header, quoting of a note with commas/quotes, `"; "` join in NOCASE order, empty cells; UI test header updated. `docs/ui-conventions.md` documents the column list.

Fix-2 (this commit): batching is correct — per-chunk queries keep per-transaction tag order, each id lands in exactly one chunk, `clamp(1, 1000)` honors a lower connection limit and cannot loop forever. Regression test sets `SQLITE_LIMIT_VARIABLE_NUMBER=16` with 60 rows: the old single `IN (…)` fails to prepare, so it is not tautological. `limits` rusqlite feature added at the workspace dep.

Ran: `factory test crates/financi-db/tests/notes_tags.rs` PASS, `factory test crates/financi-db/tests/export_filtered_csv.rs` PASS, `factory gate --item 25 --task 1` PASS (fmt, clippy, full suite).

## Findings
- [nit] `crates/financi-db/src/tags.rs:73`: `remove_tag` prunes every orphaned tag globally on each call, not just the one detached — an O(|tags|) scan per remove and it deletes rows beyond the call's subject. Harmless at this scale and consistent with the documented invariant; scope the DELETE to `name = ?2` if it ever matters.
- [nit] Task total is ~722 changed lines against the packet's ~150; the fix-2 delta alone is 100 and the bulk is the AC-mandated tests (notes_tags.rs 395, export_filtered_csv.rs +108). Not scope creep — every added file is in the packet's "Do" — but future packets should budget test lines separately.
