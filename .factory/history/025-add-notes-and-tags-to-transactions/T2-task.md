## Read first (only these; use the line ranges)
- `crates/financi-db/src/views.rs:103-249`: `ViewNarrow` (:110), `FilterSql::new` (:163; search block at :206-219). Note the 21 T3 transfer-exclusion hunk (:178-205) now sits before the search — match its `push_arg`/`push_sql` pattern.
- `crates/financi-db/src/views.rs:2008`: `search_is_case_insensitive_on_description_and_merchant` — the test to extend for note/tag matching.
- `crates/financi-db/src/tags.rs` (grep `pub fn`) and `migrations/0009_notes_tags.sql` (T1, on this branch): `transactions.note`, `tags`, `transaction_tags`, `list_tags_with_totals(conn, filter)`.
- `crates/financi/src/ui/dashboard_filters.rs:187-309`: accounts popover pattern (:187-238) and options popover (:239-309, now four checkboxes incl. 024 T4's vs-last-year).
## Do
- Search: OR note LIKE / EXISTS tag match; `#tag` terms become tag filters; `ViewNarrow.tags: Vec<i64>`; a Tags popover; tag totals rows in Summary when toggled.
- Tests in `views.rs` tests and `ui/tests/dashboard/search.rs`.
## Constraints
- ~150 changed lines.
