Make the To categorize page keyboard-driven: one focused row moved with
↑/↓ or j/k (scrolled into view), type-to-pick a category, Enter/Space
categorizes and advances focus. Add row checkboxes and a Rules-style bulk
bar that categorizes the checked merchants with one rule per merchant via
a new categorize_groups DB call — a single transaction, one undo step,
one toast. Shift+↑/↓ extends the selection; Escape clears it.
