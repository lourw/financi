## Problem
The Categories page re-filters, clones and sorts all rules every render via `visible_rules()`
(`crates/financi/src/ui/categories/mod.rs:406-432`, called at `categories/render.rs:182`),
rebuilds `rule_sizes` (`render.rs:198-216`) and the tree items (`render.rs:50-81`) each
frame, and each rule row goes through a nested Shell entity update
(`render.rs:950`). Scroll ticks re-render the whole page, so this runs on every wheel.
Hundreds of categories are coming.

## Acceptance criteria
- **AC1**: the tree items and the selected category's visible rules + sizes are cached, rebuilt only when categories, rules or the selection change; a pure scroll of either list rebuilds nothing (build counters)
- **AC2**: rule rows render without a nested `Shell` update per row
- **AC3**: an ignored perf test `perf_categories_scroll_at_scale` with 500 categories and 1 000 rules wheels the tree and the rule list, median frame under `FRAME`
- **AC4**: existing categories tests pass

## Out of scope
- Category picker dropdowns (separate item)
