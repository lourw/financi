## Goal
No O(N) rebuild per scroll frame; perf-guard the page.
## Read first (only these; use the line ranges)
- `crates/financi/src/ui/queue.rs:544-640`: render setup — the summary `format!` at 575-582 (its `map(|g| g.count).sum()` is the O(N) walk) and the `items: Vec<DataItem>` rebuilt every frame at 608-617; `DataList::new(...)` at 629.
- `crates/financi/src/ui/queue.rs:141`, `:453`, `:489`: the three `groups` mutations — `apply` load, categorize remove, failed-write undo insert.
- `crates/financi/src/ui/widgets.rs:345-394`: `DataListCache` (merged, 008) — `get_or_build(fp: u64, build) -> (Rc<Vec<DataItem>>, Rc<Vec<Size<Pixels>>>)`; pair it with `DataList::sizes()` at 527-535. `queue.rs` already imports `widgets::*` (line 8).
- `crates/financi/src/ui/tests/queue.rs:503-543`: `seed_queue_thousands`, `queue_len` (both private today).
- `crates/financi/src/ui/tests/perf.rs:268-287`: `perf_rules_page_scrolls_at_1000` — the scroll perf template (12 wheels, timed `draw_frame`, `report`).
- `crates/financi/src/ui/tests/widgets.rs:1113-1165`: `datalist_cache_skips_rebuild_on_scroll` — the build-counter pattern (`DATALIST_SIZES_BUILT`).
## Do
- Add a `DataListCache` field and a `u64` groups generation to `QueuePage`; bump the generation at all three mutation sites (141, 453, 489). In render, build the `DataItem`s inside `get_or_build(gen, ...)` and hand the pair to the list: `DataList::new(cx.entity(), columns, items).sizes(sizes)`. Do not touch the column list at 618-627 (006 T1's untitled Categorize column stays; Transactions/Dates/Rule columns are gone).
- Cache the summary string the same way (rebuild only when the generation changes): keep the exact `"{} transactions · {} merchants"` text and the `queue:summary:{summary}` debug selector (575-582).
- `perf_queue_scrolls_at_scale` in perf.rs (`#[ignore]`, release-suite tag like the template): seed `seed_queue_thousands(conn, 5_000)` plus 300 categories (30 parents × 10 children — the `create_parent`/`create_child` loop at `crates/financi/src/ui/tests/category_picker.rs:69-79`) in one `open_shell` seed closure; widen `seed_queue_thousands` to `pub(super)` (precedent: `seed_600_picker_world`). Wait for the queue to load, `go_page(Page::ToCategorize)`, then 12 wheels + timed frames per the template (268-287) and `report(..., FRAME)`.
## Verify
- Add test `queue_scroll_does_not_rebuild_items` (tests/queue.rs): seed ~2 000 groups, open the page, draw one frame, then wheel + draw frames; assert `crate::ui::widgets::DATALIST_SIZES_BUILT` grew exactly once (first frame) and nothing on the scroll frames — items and sizes are built only inside `get_or_build`, so the size counter is the item build counter. Pattern: widgets.rs:1113-1165.
- Full gate.
## Constraints
- ~100 changed lines.
