## Goal
Remove the per-render O(N) work inside `DataList` and let pages pass cached items.

## Read first (only these; use the line ranges)
- `crates/financi/src/ui/widgets.rs:136-210`: row heights, `Col`, `DataCol`
- `crates/financi/src/ui/widgets.rs:286-470`: `DataItem`, `DataList` struct, `new`, `sizes`, `cells`
- `crates/financi/src/ui/widgets.rs:611-700`: `RenderOnce` start, measure pass, virtual list setup
- `crates/financi/src/ui/rules/list.rs:176-203`: an existing fingerprinted items cache to copy

## Do
- Store items as `Rc<Vec<DataItem>>` and sizes as `Rc<Vec<Size<Pixels>>>`; `new` takes `impl Into<Rc<Vec<DataItem>>>` and computes sizes once (or takes them from `.sizes(Rc<...>)` without recomputing).
- Add a small helper `DataListCache { fp: u64, items: Rc<Vec<DataItem>>, sizes: Rc<Vec<Size<Pixels>>> }` with `get_or_build(fp, || items)` pages can hold.
- Add `#[cfg(test)]` counter `DATALIST_SIZES_BUILT` (thread_local Cell) incremented when sizes are computed.

## Verify
- Add test `datalist_cache_skips_rebuild_on_scroll` in `crates/financi/src/ui/tests/widgets.rs`: host with a cache, draw, wheel, draw; counter unchanged after the wheel.
- `factory test crates/financi/src/ui/tests/widgets.rs`, then the full gate.

## Constraints
- ~140 changed lines; callers keep compiling (Vec → Rc via `Into`). Don't change rendering output or selectors.
