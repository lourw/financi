## Problem
In the Categories detail panel the Rules section and the Transactions section split the remaining height equally (both `flex_1`), and the Rules half first spends ~100 px on the two-line add-rule form (a "Pattern" label over a full-width input, then a controls line). The rules list itself is left with only a row or two of space.
## Acceptance criteria
- **AC1**: The add-rule form (`cat:add-rule-row`) is one line: the pattern input (placeholder "Pattern", no label above it) flexes, followed by the regex switch, the subcategory picker when a parent is selected, and **Add rule**, all vertically centred (each control's centre within 1 px of the `cat:add-rule-btn:add` centre); the row's height is ≤ 56 px. The "Matches N transactions · M would move here" summary shows on its own line under the row only while a pattern is typed.
- **AC2**: With the Transactions region shown, the Rules section gets the larger share: `cat:rules-section` height ≥ 1.4 × `cat:txns-section` height.
## Out of scope
- The in-row rule editor (Edit) keeps its two-line shape.
- The Rules page's own add form.
## Assumptions
- Existing selectors (`cat:pattern-input:add`, `cat:switch:add`, `cat:add-rule-btn:add`, `cat:add-rule-preview`) are kept so the existing tests keep working; tests asserting the old two-line geometry are updated.
- `docs/ui-conventions.md` *Categories* is updated (it currently says the add form mirrors the editor's two-line shape).
