## Read first (only these; use the line ranges)
- `crates/financi-db/src/export.rs` (grep `fn write_atomic` or temp+rename): atomic write pattern
- `crates/financi/src/ui/imports.rs` (grep `prompt_for_new_path` or save dialog): dialog + test hook pattern
## Do
- `ui/reports/year.rs`: DataList with Δ, top merchants; Export menu (CSV, HTML via a small template string, no external deps); docs *Reports*.
- Tests: `year_review_lists_categories_with_delta`, `year_review_exports_csv`.
## Constraints
- ~150 changed lines.
