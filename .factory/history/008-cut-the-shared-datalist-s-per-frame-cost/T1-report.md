Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/widgets.rs`:
  - `DataList::new` takes `impl Into<Rc<Vec<DataItem>>` (plain `Vec`s still compile via std's `From<T> for Rc<T>`) and builds **no** size table.
  - `DataList::sizes` now takes a caller-supplied `Rc<Vec<Size<Pixels>>>` without recomputing; the old closure form lives on as `DataList::row_heights(f)` (computes the table once).
  - `render` uses the handed-in table, else computes the default table once per render — never two tables per render (old `new` + `.sizes(f)` built two).
  - Added `DataListCache { fp: Option<u64>, items, sizes }` with `get_or_build(fp, || items) -> (Rc<Vec<DataItem>>, Rc<Vec<Size<Pixels>>>)` (fingerprinted, copying the Rules page's `rules_items_mut` pattern); `#[allow(dead_code)]` until a page adopts it.
  - Added `#[cfg(test)]` thread_local counter `DATALIST_SIZES_BUILT`, bumped by `build_sizes` whenever a table is computed from items.
- `crates/financi/src/ui/rules/rows.rs`, `crates/financi/src/ui/rules/render.rs`: `.sizes(|item| …)` → `.row_heights(|item| …)` (one-word renames; height logic unchanged).
- `crates/financi/src/ui/tests/widgets.rs`: `CachedHost` (a `Render` view holding a `DataListCache`) + the new test.
## Tests
- `datalist_cache_skips_rebuild_on_scroll` in `crates/financi/src/ui/tests/widgets.rs`: first frame computes the size table exactly once; a forced re-render (host renders counter proves the tree rebuilt) and a wheel scroll (scroll handle offset proves the list moved) leave `DATALIST_SIZES_BUILT` unchanged.
- AC5: full suite green via the gate (397+ tests); no selectors changed, all existing list tests pass.
## Follow-ups
- Packet deviation: `DataListCache.fp` is `Option<u64>`, not bare `u64` — with a bare u64 sentinel a first call carrying the sentinel fingerprint would skip the build; `Option` mirrors the Rules page's `rules_items_fp`.
- No page migrated to `DataListCache` yet (packet's Do listed the mechanism only). The real-app win comes when pages fingerprint their item building (Rules first — its items carry edit/focus/selection state, so its fingerprint is a design task of its own); `#[allow(dead_code)]` on the cache covers the interim.
- Observed: a wheel frame re-renders the host more than once per `draw_frame` (renders counter hit 4); the test asserts `>= 2` re-renders rather than an exact count, and the counter stayed at 1 throughout.
