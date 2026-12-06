Verdict: PASS

## AC check
- AC2: ✅ `display_name()` is a required trait method (no default) on `StatementParser` (crates/financi-core/src/lib.rs:219); Amex returns "American Express", Simplii "Simplii Financial" — exact strings of the deleted match and of the `institutions` seed (0001_init.sql:11-12). `flow::institution_label` and its match are deleted; `rg institution_label` finds only a doc comment. Both callers updated (flow.rs:291,295; ui/imports.rs:343). `display_names_come_from_parsers` (tests/registry.rs:59) asserts exact strings via `by_id` plus non-empty for every registered parser — would fail if a parser returned a wrong/empty name.
- AC3: ✅ No mapping or hash-input code touched (diff only adds methods + retargets callers); no fixture files changed. Full gate (fmt, clippy -D warnings, full test suite incl. Amex/Simplii fixture-hash tests) PASS at 23476b69; focused registry and flow suites also pass.

## Findings
- [nit] `crates/financi-core/src/lib.rs:217-218`: doc says the display name is "what the import preview and the account picker show"; the account picker lists `Account::display_name` from the DB, not the parser method (strings coincide only because both mirror the seed). Wording only.

Scope: 38+/16- across 6 files, within the ~60-line budget; no leftovers or creep.
