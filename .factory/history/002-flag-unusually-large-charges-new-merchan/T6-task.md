## Goal
*Flag thresholds* settings section on the Flags page.
## Read first (only these; use the line ranges)
- `crates/financi/src/ui/flags.rs` (T4)
- `crates/financi-db/src/flags.rs` (threshold settings keys)
- grep `InlineForm` in `crates/financi/src/ui/widgets.rs`
## Do
- Collapsible section with Large multiple (number input) and Fee keywords (comma list); save writes settings; applies to future imports only (no re-run).
## Verify
- Test `threshold_change_applies_to_next_import`.
## Constraints
- ~90 changed lines.
