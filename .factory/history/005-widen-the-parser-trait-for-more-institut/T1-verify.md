Verdict: PASS

## AC check
- AC1: ✅ `detect(&self, file: &RawFile) -> Option<usize>` on the trait (financi-core/src/lib.rs:220-225); `RawFile::rows()` (raw.rs:108) exposes header + every record row; `financi_parsers::detect(&RawFile)` (parsers lib.rs:15). `registry.rs:detect_skips_preamble_rows` reads the new two-preamble-line fixture, the test-only `Preamble` parser reports header index 2, maps the two following rows (dates, -450/-150000 cents, merchant), and asserts no production parser claims the file. Test passes; it fails if `rows()`/`read_raw_file` drops rows or detect can't see past row 0.
- AC3: ✅ Existing amex/simplii/fixture_hashes/real_samples test edits are call-site adaptations only (`detect(&file.header)` → `detect(&file)`); `fixture_hashes.rs` expected digests unchanged; Amex/Simplii `row_hash` impls and record/raw_fields inputs untouched. `factory gate --item 5 --task 1`: fmt, clippy -D warnings, full test suite all PASS.

## Findings
- [nit] `crates/financi-parsers/tests/registry.rs:145-148`: the "hashes its own identity columns" assertion compares `Preamble.row_hash(...)` against the identical call, so it can never fail and proves nothing about the identity columns (a broken row_hash still passes). Scenario: row_hash drops the account key or hashes nothing → test still green. Fix: compare against a hash of explicit field bytes, or against a different record to assert inequality.

Notes (not findings): `rows()` indices are row-sequence positions, not file line numbers when blank lines exist (blank lines are skipped, raw.rs:16); the trait doc anchors on `rows()` so this is self-consistent, and no consumer interprets the index as a file line yet. Change size (196+/36-) exceeds the ~140 estimate, but the bulk is the packet-mandated test-only parser and fixture; no scope creep — every production-parser detect still answers `Some(0)` from the first row.
