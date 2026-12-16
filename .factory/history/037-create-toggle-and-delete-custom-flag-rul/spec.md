## Problem
Custom flag rules exist in the database (items 034/035) but nothing in the app creates them. Users want to add named flags with their own thresholds ("Big purchase > $500", "Dining > $80"), turn them on and off, and remove them.
## Acceptance criteria
- **AC1**: Under the built-ins in the *Flag rules* section, each custom rule is a row (`flags:rule:<id>`): enabled `Switch`, name, a muted condition summary ("Over $500.00 · Dining · merchant contains \"amzn\"" — parts only when set) and a two-click **Delete**; toggling the switch writes `set_flag_rule_enabled` at once, and Delete removes the rule and its flags (the list and sidebar pill update).
- **AC2**: A **New flag** button opens an inline form — Name, "Amount over" (dollars), optional Category (the shared sub-category picker, with "Any category"), optional "Merchant contains" — and **Add flag**; on success the rule is created, `rescan_flag_rule` runs over history, the form closes and a toast reads "Flagged N transactions"; a duplicate name or a non-positive/unparsable amount shows the error under the form and keeps the input.
## Out of scope
- Editing an existing rule (delete and re-add), per-account scoping in the UI.
## Assumptions
- Rule writes are not undo-journaled (like flag status writes); they emit `PageEvent::Changed(Domains::FLAGS)`.
- `docs/ui-conventions.md` *Flags* paragraph is updated.
