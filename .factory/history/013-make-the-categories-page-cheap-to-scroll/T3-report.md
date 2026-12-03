Status: done
Gate: PASS (format, lint, test)
## Changed
- nothing: HEAD already implemented the packet (commit 25e5e95, as the HEAD NOTE predicted). Verified and recorded an empty commit (aea6ddf) per the packet.
## Tests
- No new tests (zero-change task). AC2 verified by inspection: the rule-list row closure in `crates/financi/src/ui/categories/render.rs` (893-940) reads the Rules page entity once per list build (`let page = rule_page.read(cx)`, line 899) and builds every row via the shared free functions `rule_row`/`rule_editor_row` (`crates/financi/src/ui/rules/rows.rs:26/:389`, re-exported at `crates/financi/src/ui/rules/mod.rs:646`); no `Shell` or page-entity `update` inside the closure. The only `update(cx` hits in the file (1011, 1033) are in the Escape key handler, outside the closure.
- AC4: full gate (fmt, clippy -D warnings, whole test suite incl. categories + rules tests) PASS.
## Follow-ups
- none; the 500-category seed shape and perf test are T4's scope per the packet constraints (untouched).
