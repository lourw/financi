Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/transfers.rs`:
  - `transfer_reviews` is now `Rc<Vec<TransferReview>>` — `render` bumps the `Rc` instead of deep-cloning every review and candidate per frame (AC1).
  - New page fields: `items_gen` (the items fingerprint — bumped by `apply` and `toggle_review`, the only two mutators of the list's inputs), `items_cache: DataListCache` (the queue page's pattern), `candidates: RefCell<Rc<Vec<(i64, TransferCandidate)>>>` and `amounts: RefCell<Rc<HashMap<i64, i64>>>`.
  - `reviews_section`: one build pass inside `items_cache.get_or_build(items_gen, ..)` produces the items, the flat candidate list and the amounts map together; the pair is handed to `DataList` via `.sizes(..)`. Group headers look their amount up in the `HashMap` — the O(N) `.find` per header is gone. No `reviews` parameter needed anymore (reads the mirror).
  - 21 T2's transfers list (`transfers`, `pairs_scroll`, `pairs_section`) and its `render` clone untouched, per the packet.
- `crates/financi/src/ui/tests/transfers.rs`: `seed_transfer_ties` made `pub(super)` (like `seed_queue_thousands`) so perf can seed with it.
- `crates/financi/src/ui/tests/perf.rs`: added `perf_transfers_scrolls_at_scale`.
## Tests
- `transfers_scroll_does_not_rebuild_items` in `crates/financi/src/ui/tests/transfers.rs`: seeds 2 000 reviews, the first transfers frame grows `DATALIST_SIZES_BUILT` exactly once, and wheel + repaint frames grow it by zero (with an assert the wheel really moved the list) — proves AC1. Failed before the change (rebuilt 4 extra tables across scroll frames), passes after.
- `perf_transfers_scrolls_at_scale` in `crates/financi/src/ui/tests/perf.rs`: AC4 — seeds `seed_transfer_ties(conn, 2_000)`, waits on `snap.reviews.len() == 2_000`, `go_page`, 12 wheels, `report(.., FRAME)`, `#[ignore]`d like the other `perf_*` tests. Verified structurally (the lesson forbids running ignored perf tests); it compiles and is listed ignored by the gate's test run.
- Full gate suite (fmt check, clippy `-D warnings`, all tests) PASS.
## Follow-ups
- 21 T2's pairs list has the same per-render costs (deep clone in `render`, uncached items, default size table rebuilt each frame when pairs exist) — out of scope here; a follow-up can apply the same `DataListCache` pattern to `pairs_section`.
- Diff is 147 insertions / 47 deletions vs the ~120-line constraint; ~76 of the insertions are the two tests and their comments.
- The brief's `factory fmt` is not a CLI command (`unknown command`), and `cargo fmt` is outside the builder's allowed shell commands; the two rustfmt diffs were fixed by hand from the gate log and the gate then passed.
