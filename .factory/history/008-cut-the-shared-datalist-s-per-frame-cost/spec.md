## Problem
Scrolling long lists is still laggy. In GPUI a scroll tick notifies the view that owns the
list, and pages are mounted uncached, so every wheel frame re-runs the page's `render()`.
The shared `DataList` (`crates/financi/src/ui/widgets.rs:349-935`) does O(N) work per
frame (`sizes` built twice over every item) and heavy per-row work (selector/id
`format!`s, tooltip closures, listeners, hover-only action buttons built for every row,
the row closure running twice per frame for measuring). Every list page uses it, so fixing
it first helps all of them.

## Acceptance criteria
- **AC1**: `DataList` computes item sizes once per item set: `new` + `sizes` no longer build two full `Vec<Size>`s per render; callers can hand in a cached `Rc<Vec<DataItem>>`/sizes reused across frames when the items didn't change (a `#[cfg(test)]` build counter proves a pure scroll rebuilds no item/size Vec)
- **AC2**: hover-only row actions are built only for the hovered/focused row (and group headers), not for every visible row; width stays reserved so columns don't shift
- **AC3**: per-row string allocation drops: row ids/selectors use `ElementId` tuples (`(name, ix)`) instead of `format!` where they're not debug selectors, and `debug_selector` closures stay lazy
- **AC4**: a new ignored perf test `perf_datalist_scrolls_100k` in `crates/financi/src/ui/tests/perf.rs` wheels a 100 000-row `DataList` (a test host view) and asserts the median frame under `FRAME`; `debug_frame_budgets` covers it at ×10
- **AC5**: every existing list test still passes (selectors unchanged)

## Out of scope
- Page-specific caching (separate per-page items), the dashboard `DataTable`
## Notes
- Perf tests: `cargo test --release -p financi --bin financi --features financi-db/dev-seed -- ui::tests::perf --ignored --nocapture`. The test platform uses a no-op text system, so text shaping isn't measured; keep wins structural.
