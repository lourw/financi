## Problem
The Flags page groups only the three built-in kinds (`KINDS` in `crates/financi/src/ui/flags.rs`), so custom flags (item 035) would never show, and the collapsible *Flag thresholds* section has no way to switch a built-in kind off.
## Acceptance criteria
- **AC1**: Open custom flags appear in the list grouped by their rule name (one group per rule, header = rule name, selector `flags:group:rule:<rule_name>`), after the three built-in groups, rules ordered by name; Dismiss / Looks right work on them like on built-in rows.
- **AC2**: The collapsible section is renamed *Flag rules* (selector stays `flags:thresholds`); it lists the three built-ins as rows — name, a short description, an on/off `Switch` (`flags:builtin:<kind>`) — with "Large multiple" inline on the Unusually large row and "Fee keywords" on the FX and fees row, and one **Save**. Turning a switch off and saving writes `set_builtin_flag_enabled(kind, false)`; reopening the page shows it off.
## Out of scope
- Creating/editing custom rules (item 037).
## Assumptions
- Descriptions: "More than N× the merchant's usual charge", "First charge from a merchant", "Foreign currency or a fee keyword in the description".
- `docs/ui-conventions.md` *Flags* paragraph is updated.
