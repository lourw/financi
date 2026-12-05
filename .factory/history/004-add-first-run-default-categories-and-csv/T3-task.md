## Goal
`export_filtered_csv` backend.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/views.rs:100-150`, `:255-355`: `TxTableFilter`, `list_transactions_filtered`
- `crates/financi-db/src/export.rs` (grep `rename`/`tmp`): atomic write pattern
## Do
- `export_filtered_csv(conn, filter, narrow, table, path) -> Result<usize>` using `list_transactions_filtered` order; `csv` crate if already a dependency (check `Cargo.toml`), else manual quoting; amount `1234.56` signed; temp file + rename.
## Verify
- Tests: rows/order equal the list, quoting commas/quotes, hidden only with show hidden.
## Constraints
- ~90 changed lines.
