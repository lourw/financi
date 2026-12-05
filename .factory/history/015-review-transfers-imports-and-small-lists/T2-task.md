## Read first (only these; use the line ranges)
- `crates/financi/src/ui/imports.rs:99-139`, `:580-655`, `:1495-1509`
- `crates/financi/src/ui/dashboard/table.rs:468-499`: pre-format pattern
## Do
- Store `SharedString` cells when history loads; near-matches over 50 go through `DataList`.
## Verify
- Full gate; existing `ui/tests/imports/` pass.
## Constraints
- ~130 changed lines.
