## Goal
`detect` sees the file and parsers can skip preamble rows.
## Read first (only these; use the line ranges)
- `crates/financi-core/src/lib.rs:200-250`: `StatementParser`
- `crates/financi-core/src/raw.rs:1-80`: `RawFile`, `read_raw_file`
- `crates/financi-parsers/src/lib.rs:1-30`: `all`, `detect`, `by_id`
- `crates/financi-parsers/src/amex.rs` (grep `fn detect`), `crates/financi-parsers/src/simplii.rs` (grep `fn detect`)
- grep `detect(` in `crates/financi/src/` and `crates/financi-db/src/` for call sites
## Do
- `fn detect(&self, file: &RawFile) -> Option<usize>` returning the header row index (0 for current parsers); `read_raw_file` keeps all rows so a parser can choose the header; `financi_parsers::detect(&RawFile)`.
- Test-only parser in `crates/financi-parsers/tests/registry.rs` with a two-line-preamble fixture under `tests/fixtures/`.
## Verify
- Existing parser + `fixture_hashes` tests unchanged and passing; new preamble test.
## Constraints
- ~140 changed lines. Never change Amex/Simplii `row_hash` inputs.
