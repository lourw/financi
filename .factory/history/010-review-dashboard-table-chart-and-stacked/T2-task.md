## Goal
No per-frame load-more task churn; paging at LARGE scale stays within frame budget.
## Read first (only these; use the line ranges)
- `crates/financi/src/ui/dashboard/table.rs:173-200`: delegate `load_more` trigger
- `crates/financi/src/ui/dashboard/load.rs:184-190`, `:340-401`: first page, `load_more`, `finish_load_more`
- `crates/financi/src/ui/tests/perf.rs:167-244`: wheel-table and scroll templates
## Do
- In the delegate's `has_more`/`load_more`, return early (no task) while `loading_more` or when `rows.len() >= total`; record a `#[cfg(test)]` load-more spawn counter.
- Add `perf_table_pages_at_scale` (ignored): LARGE seed, wheel the table until 3 pages loaded (600+ rows), measure every frame.
## Verify
- Add test `table_load_more_spawns_once_per_page` in `crates/financi/src/ui/tests/dashboard/table.rs`.
- Full gate.
## Constraints
- ~110 changed lines.
