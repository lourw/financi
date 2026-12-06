## Goal
Parsers supply their display name; `flow::institution_label` goes away.
## Read first (only these; use the line ranges)
- `crates/financi/src/flow.rs:100-120`, `:295-310`: `institution_label` and its test
- `crates/financi/src/ui/imports.rs:245-260`: where the label shows
- `crates/financi-core/src/lib.rs:210-220`
## Do
- `fn display_name(&self) -> &'static str` on the trait; Amex "American Express", Simplii "Simplii Financial" (match today's strings exactly); replace callers; delete the match.
## Verify
- Existing import preview label tests pass; add `display_names_come_from_parsers`.
## Constraints
- ~60 changed lines.
