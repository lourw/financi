Verdict: PASS

## AC check
- AC1: ✅ `new` no longer builds a size table (`sizes: None`, widgets.rs:461-477);
  `.sizes()` now takes a cached `Rc<Vec<Size<Pixels>>>` without recomputing
  (widgets.rs:495); `.row_heights()` builds once (widgets.rs:505-509);
  `DataList::new` accepts `impl Into<Rc<Vec<DataItem>>>` (widgets.rs:464);
  `DataListCache::get_or_build` reuses both `Rc`s when the fingerprint is
  unchanged (widgets.rs:380-391). Test `datalist_cache_skips_rebuild_on_scroll`
  pins `DATALIST_SIZES_BUILT` delta == 1 after the first frame, unchanged on a
  forced re-render (guarded by `renders >= 2`, so it can't pass vacuously) and
  after a wheel (guarded by offset < 0). It would fail if `new` rebuilt sizes,
  if the cache ignored `fp`, or if render recomputed a passed-in table.
- AC5: ✅ full gate PASS (format, clippy -D warnings, test); focused
  `factory test crates/financi/src/ui/tests/widgets.rs` fresh PASS (25s) —
  all pre-existing list tests in that file pass. Both closure-taking `.sizes(`
  call sites renamed to `.row_heights(` (rules/render.rs:140, rules/rows.rs:247);
  no selectors or rendering logic touched; whole lib compiles with the new
  `Into<Rc<...>>` signature (all `DataList::new` callers pass plain `Vec`s).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/widgets.rs:352`: `DataListCache` is
  `#[allow(dead_code)]` until pages adopt it (packet defers adoption); drop the
  allow in the follow-up so dead code can't hide behind it.
- [nit] `crates/financi/src/ui/widgets.rs:742-745`: a list whose page passes no
  sizes still builds one default table per render (was two with `.sizes(f)`);
  AC1's "not two" holds and the counter test covers only the cached path —
  per-page migration is the stated follow-up. Scenario: uncached page (e.g.
  queue.rs:631) still pays one O(N) table per frame. Not a violation; note for
  the follow-up.

No leftover debug code; diff matches the packet's API shape. Diff is ~239
insertions vs the packet's ~140 estimate, but the excess is doc comments and
the test — no scope creep in behavior.
