Journaled undo for data changes: TEMP triggers on transactions,
categories, category_rules and transfer_reviews capture inverse SQL per
row change into a per-session journal (cleared at startup, capped at 20
actions); undo replays them in reverse and refuses stale overwrites.
Every categorize, hide, transfer, rule and category write now runs as a
named undo action, surfaced as an Undo button on its success toast, on
Ctrl+Z/Cmd+Z, and as Edit > Undo <label>. Imports and restores keep
their own Undo import.
