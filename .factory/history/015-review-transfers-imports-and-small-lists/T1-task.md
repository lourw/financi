## Read first (only these; use the line ranges)
- `crates/financi/src/ui/transfers.rs:12-45` (the page struct — 21 T2 added `transfers` and `pairs_scroll` since this packet was written; `collapsed` at :39-40 and `toggle_review` at :176-183 matter to the fingerprint), `:74-79` (`apply` clones both catalog lists), `:224-338` (`reviews_section`: the per-render items loop :236-258, the `review_amounts` Vec :260-263, the O(N) `.find` per group header :292-296), `:451-454` (`render`'s per-render deep clones)
- `crates/financi/src/ui/queue.rs:693-706`: the fingerprinted items-cache pattern to copy (`DataListCache::get_or_build(gen, ..)` — a scroll frame shares the `Rc`s)
- `crates/financi/src/ui/tests/transfers.rs:87-125`: `seed_transfer_ties(conn, n)` seeds `n` open reviews (one per tie); it is private — make it `pub(super)` like `seed_queue_thousands` (`tests/queue.rs:539`) so perf can call it
- `crates/financi/src/ui/tests/perf.rs:270-287`: the page-scroll perf-test shape (wheel, `draw_frame`, `report(.., FRAME)`)
- `crates/financi/src/ui/tests/perf.rs:584-625`: `perf_queue_scrolls_at_scale`, the closest template for the new test: seed via the `open_shell(cx, |conn| ..)` closure, `wait_until` on a catalog snapshot count, `go_page`, 12 wheels, report under `FRAME`
## Do
- `Rc` the reviews, fingerprinted items cache, `HashMap` for amounts; perf test with 2 000 seeded reviews (`super::transfers::seed_transfer_ties(conn, 2_000)`, wait on `snap.reviews.len() == 2_000`, ignored like the other `perf_*` tests).
- Out of scope: the 21 T2 transfers list (`transfers`, `pairs_scroll`, `pairs_section`) — leave it and its `render` clone (`:453`) unchanged.
## Constraints
- ~120 changed lines.
