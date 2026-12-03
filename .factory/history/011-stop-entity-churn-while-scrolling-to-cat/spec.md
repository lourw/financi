## Problem
Scrolling To categorize creates and destroys entities continuously: each newly visible row
builds a `SelectState` cloning the whole category list and an `InputState` with
subscriptions (`crates/financi/src/ui/queue.rs:238-345`), and `prune_visible`
(`queue.rs:380-410`) runs once per built row, building a HashSet and retaining 5 maps.
Per frame the page also rebuilds an items Vec and a summary sum over all groups
(`queue.rs:570-620`). With hundreds of categories coming, the per-row category clone gets
worse.

## Acceptance criteria
- **AC1**: per-row pickers share one category list (`Rc`) instead of cloning it per `SelectState`; the menu width is computed once per category change, not per frame
- **AC2**: pruning runs once per frame (not per row), and scrolling back and forth over the same rows creates no new entities when they're within the keep margin (entity-creation counter test)
- **AC3**: the items Vec and summary totals are cached and rebuilt only when the groups change; a pure scroll rebuilds neither (build counter)
- **AC4**: an ignored perf test `perf_queue_scrolls_at_scale` wheels a 5 000-merchant queue with 300 categories and asserts the median frame under `FRAME`
- **AC5**: existing queue tests pass (pick, categorize, rule pattern, Enter)

## Out of scope
- The page's column layout (item 6 changes it; build on whatever is merged)
