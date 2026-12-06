Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/export.rs`: `notes_and_tags` now looks ids up in batches instead of one `IN (?,?,…)` list per query — chunk size is the connection's `SQLITE_LIMIT_VARIABLE_NUMBER` clamped to a new `MAX_IDS_PER_NOTE_TAG_QUERY` (1 000), fixing the [blocking] "too many SQL variables" failure when exporting more rows than SQLite's per-statement variable cap (100k scale fixture, dashboard "All time" → File ▸ Export table as CSV).
- `Cargo.toml`: enabled rusqlite's `limits` feature (workspace dep was `bundled, backup`) so the chunk size can read the live limit and the test can lower it; no lockfile change.
- `crates/financi-db/tests/export_filtered_csv.rs`: regression test + import.
## Tests
- `exports_many_rows_under_a_low_variable_limit` in `crates/financi-db/tests/export_filtered_csv.rs`: 60 rows with notes and two tags each, `set_limit(SQLITE_LIMIT_VARIABLE_NUMBER, 16)`, then `export_filtered_csv`; asserts all 60 rows export with correct Note/Tags cells. Verified red on the old code with the exact reported error (`too many SQL variables` on the note query), green after the fix.
- Focused: `factory test crates/financi-db/tests/export_filtered_csv.rs` PASS; `factory test crates/financi-db/tests/notes_tags.rs` PASS; full gate `factory gate --item 25 --task 1` PASS (format, lint, test).
## Follow-ups
- Chunking adapts to the connection cap rather than a fixed 1 000 (the finding allowed either); this is what lets the regression test trigger the old failure cheaply instead of inserting 32 767+ rows. If adding a rusqlite feature was unwanted, the fallback is a hard 1 000 chunk size plus a heavy 33k-row test.
- Prior-round [nit] on "~150 changed lines" persists (this fix adds ~45 non-test lines incl. docs); the blocking fix required the new code path.
- `factory fmt` from the brief doesn't exist in this factory build (no `fmt` subcommand); applied the two rustfmt diffs by hand and re-gated.
