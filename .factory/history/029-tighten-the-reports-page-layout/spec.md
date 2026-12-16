## Problem
The Reports page wastes space. On *Monthly review* the four cards stack full width, one per row, each holding a few short lines, so the page is mostly empty space and needs scrolling. On *Year in review* the grid panel is `flex_1`: with a handful of categories it stretches to fill the page, leaving a big empty box above the Top merchants card.
## Acceptance criteria
- **AC1**: Monthly review: the Totals card spans the full width with its four stats as larger values (`text_lg` semibold, muted `text_xs` label); *Biggest changes* and *New merchants* sit side by side in one row (same top y, `reports:changes` left of `reports:new-merchants`, each about half the width), with *Largest expenses* full width below.
- **AC2**: Year in review: the grid panel is only as tall as its rows (with 2 categories, the `reports:year-merchants` card's top is within 24 px of the `reports:year-grid` bottom), and the tab body scrolls when grid + merchants exceed the viewport.
## Out of scope
- New report content, charts, or query changes.
- The Monthly picker (item 028).
## Assumptions
- Side-by-side cards stack back to one column below ~900 px of body width is not required; a fixed two-column row is fine at the app's minimum window size.
- `docs/ui-conventions.md` *Reports* is updated to describe the new layout.
