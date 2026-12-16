Relayout the Reports page so it reads as one dense view instead of
stretched panels.

- Monthly review: Totals becomes a full-width stat strip (text_lg
  semibold values), with Biggest changes and New merchants side by
  side in equal columns and Largest expenses full width below.
- Year in review: the category grid is sized exactly to its rows
  (flex_none + computed height) and the tab body scrolls when grid
  and merchants exceed the viewport, removing the empty band under
  the rows.

Adds bounds tests for both layouts and updates ui-conventions.
