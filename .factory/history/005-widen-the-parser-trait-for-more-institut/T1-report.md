Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-core/src/lib.rs`: `StatementParser::detect` is now `fn detect(&self, file: &RawFile) -> Option<usize>`, returning the header row's index in the file's row sequence (row 0 = first row of file).
- `crates/financi-core/src/raw.rs`: added `RawFile::rows()` — every row's fields in file order (row 0 is `header`, row `i` is `records[i-1]`), so a parser can pick its header below preamble lines. `read_raw_file` needed no change: it already keeps every row (`header` + `records`); `rows()` exposes them as one index space. Also added `RawFile::header_only()` for callers that only sniffed a first line.
- `crates/financi-parsers/src/lib.rs`: `financi_parsers::detect(&RawFile)` (was `&[String]`).
- `crates/financi-parsers/src/amex.rs`, `simplii.rs`: `detect` matches row 0 and returns `Some(0)`/`None`; header comparison and all row_hash inputs untouched.
- `crates/financi/src/flow.rs`: `detect(&raw)`; the unclosed-quote fallback detects on `RawFile::header_only(sniffed_header)`.
- `crates/financi-parsers/tests/{amex_fixtures,simplii_fixtures,fixture_hashes,real_samples}.rs`: mechanical `detect(&file.header)` → `detect(&file)`; assertions unchanged.
- `crates/financi-parsers/tests/registry.rs`: test-only `Preamble` parser + new test.
- `crates/financi-parsers/tests/fixtures/preamble/export.csv`: fixture with two preamble lines above the header.
## Tests
- `detect_skips_preamble_rows` in `crates/financi-parsers/tests/registry.rs`: the two-preamble fixture is detected by the test-only parser at header row 2, its rows after the header map (dates, sign-flipped cents, merchant), its `row_hash` works, and no production parser claims the file.
- `fixture_hashes` (pinned digests for all fixtures) passes unchanged — AC3: Amex/Simplii row_hash inputs did not move. `amex_fixtures`, `simplii_fixtures`, unit tests in amex/simplii (detect now asserts `Some(0)`) and the full gate suite pass.
## Follow-ups
- The chosen header index is not yet carried into the import pipeline: `financi_parsers::detect` drops it and `flow.rs`/`financi-db::import` still iterate `raw.header`/`raw.records` from row 0. Fine while every registered parser answers 0; when a real preamble institution lands, thread the index through `LoadedFile`/import (and decide what `imports.header_raw` stores).
- `financi_parsers::detect` still returns only the parser; if callers need the index, return `(parser, header_row)` then.
- `factory fmt` (named by the brief) does not exist in this build; applied the gate's rustfmt diff by hand instead.
