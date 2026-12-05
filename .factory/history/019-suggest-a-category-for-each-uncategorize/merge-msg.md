The queue now suggests a category for each uncategorized merchant by
weighted token similarity to the categorized ones (store numbers and
digit tokens dropped, 0.5 threshold, deterministic tie-break), shown as
a muted italic sparkle overlay in the row's picker with a "Suggested
from …" tooltip; Categorize/Enter accepts it and picking overrides.
"Accept N suggestions" categorizes every suggested row through a new
categorize_merchants bulk path — one transaction, one toast, one undo —
confirmed by the two-click arm, and suggestions recompute with every
queue reload on the worker.
