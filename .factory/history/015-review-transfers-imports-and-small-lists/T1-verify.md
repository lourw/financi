Verdict: PASS

## AC check
- AC1: ✅ `transfers_scroll_does_not_rebuild_items` (passes in 38s focused run): after showing the page `DATALIST_SIZES_BUILT` is +1 exactly, and a wheel + `cx.notify()` repaint frame add 0 — and the test asserts the offset actually went negative, so a scroll that did nothing can't fake the pass. Implementation matches: `items_cache: DataListCache::get_or_build(self.items_gen, …)` rebuilds only when gen moves (`apply`/`toggle_review`), `transfer_reviews` is `Rc<Vec<…>>` so `render`'s clone is an Rc bump, and group amounts are a `HashMap` lookup (`amounts.get(id)`) replacing the per-header Vec scan.
- AC4: ✅ structurally — `perf_transfers_scrolls_at_scale` is `#[ignore]`d like its `perf_*` siblings, seeds via `super::transfers::seed_transfer_ties(conn, 2_000)`, waits on `snap.reviews.len() == 2_000`, wheels 12x and `report(…, FRAME)` asserts median < 16 ms. It compiles (same bin test target as the passing focused run). The release+`--ignored` timing run itself is not reachable through `factory test`/`factory gate`, so the 16 ms assertion was not observed executing; the no-rebuild-per-scroll mechanism that carries it is pinned by the AC1 counter test.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/transfers.rs:95`: `apply` bumps `items_gen` on every TRANSFERS/IMPORTS-domain apply even when `snap.reviews` is unchanged (e.g. a write that only moves `snap.transfers`), costing one full items+sizes+candidates rebuild. This is exactly what the packet prescribed ("a fresh review list landing (apply)"), so no action required; a reviews-content fingerprint would tighten it later.

Notes:
- Scope clean: commit touches only `ui/transfers.rs` (+72/−46, within the ~120 budget) and the two test files; the out-of-scope 21 T2 list (`transfers`, `pairs_scroll`, `pairs_section`, the `:453` pairs clone) is untouched.
- Candidate/amounts `Rc`s are written only inside the cache build closure, so they can never desync from the cached items' row indices; no RefCell re-entrancy (outer reads are `borrow().clone()` statements).
- `factory test crates/financi/src/ui/tests/transfers.rs` → PASS; `factory gate --item 15 --task 1` → PASS (fmt, clippy, tests). No debug leftovers in the diff.
