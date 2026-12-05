Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/export.rs`: added `export_filtered_csv(conn, filter, narrow, table_filter, path) -> Result<usize>` — runs `list_transactions_filtered` with `narrow` overriding `TxTableFilter::narrow`, renders the rows as UTF-8 CSV (header `Date,Account,Merchant,Category,Subcategory,Amount,Description`), and writes atomically. Helpers: `category_names` (per-category `(parent, child)` from one `LEFT JOIN`), `csv_field` (quotes fields containing `,` `"` `\n` `\r`, doubling quotes), `amount_text` (cents → signed `1234.56`), `write_atomic` (temp file `.financi-csv-<uuid>.tmp` beside the target + rename; temp removed on failure, mirroring the module's zip-export pattern). Module doc mentions the new export. `narrow` wins over `table_filter.narrow` since the AC names it as its own argument; hidden rows flow from `ViewNarrow::show_hidden` via the shared query.
- `crates/financi-db/tests/export_filtered_csv.rs`: new test file (4 tests, direct SQL fixtures in the style of `rules.rs` tests).
## Tests
- `rows_and_order_match_list_transactions_filtered` in `crates/financi-db/tests/export_filtered_csv.rs`: file body equals the rows of `list_transactions_filtered` in its order (default sort and amount-descending sort), returned count equals the row count; Category/Subcategory derived independently from the schema.
- `quotes_commas_and_quotes_and_keeps_amounts_signed`: commas/quotes/newlines quoted with doubled quotes; amounts `0.05` and `-123456789.01` signed, unquoted.
- `hidden_rows_only_with_show_hidden`: hidden row absent by default, present with `ViewNarrow::show_hidden`.
- `written_atomically_no_temp_leftovers`: replaces a pre-existing file, leaves only the target in the directory, and a failed write (missing dir) errors leaving nothing behind.
## Follow-ups
- UI wiring (a File-menu export with a save panel) is not part of this backend packet.
- Packet didn't dictate: header row included; `\n`/`\r` also trigger quoting (correct CSV); a top-level-categorized row exports with Category only; `csv` crate not in the workspace, so quoting is manual as the packet allowed.
- `factory fmt` does not exist in this install; I applied rustfmt's exact diff from the gate's `format.log` instead.
