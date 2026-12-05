## Problem
Categorizing on To categorize takes too many steps per merchant: mouse to the picker,
search, pick, then click Categorize, one merchant at a time. The user wants a faster flow.

## Acceptance criteria
- **AC1**: the queue has a focused row (highlighted, `queue:row-focus:<m>`), starting on the first row when the page opens; ↑/↓ (and j/k) move it and keep it scrolled into view
- **AC2**: typing a letter (or pressing Enter/Space) on the focused row opens that row's category picker with the typed text as its search; choosing a category with Enter categorizes the row immediately and focus moves to the next row
- **AC3**: each row has a checkbox; with rows checked the heading row is replaced by a bulk bar ("N selected", a category picker, Categorize, Clear) like the Rules page Move bar; Categorize applies one rule per merchant (each merchant's own name) in a single DB call and shows one toast "Categorized N merchants"
- **AC4**: Shift+↑/↓ extends the checked selection from the focused row; Escape clears it
- **AC5**: keyboard shortcuts are listed in the page's empty-state/hint line and `docs/ui-conventions.md` → *To categorize*

## Out of scope
- Suggestions (separate item); undo of a bulk categorize beyond the existing behaviour
## Assumptions
- Builds on the slimmed layout from the To categorize item (6); bulk categorize reuses `categorize_group` per merchant inside one transaction.
