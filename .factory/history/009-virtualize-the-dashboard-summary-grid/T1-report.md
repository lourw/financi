Status: done
Gate: PASS (format, lint, test)

## Changed
- Merge commit `35c0fa9`: merged `factory` (at `dfdbbc3`, includes the pinned test clock from `c50d069`) into `factory-wip/009-virtualize-the-dashboard-summary-grid`. No conflicts — `state.rs` auto-merged cleanly with both sides kept: T1's `summary_viewport_w` field/init (state.rs:149,500) + setter (`panels/summary.rs:183`), and factory's `#[cfg(test)]` pinned `today()` = 2026-11-15 (state.rs:644-656). Zero new code; windowing code untouched.

## Tests
- `factory test crates/financi/src/ui/tests/dashboard/summary_scroll.rs` (full bin suite): PASS in 38s — the previously-failing 34–35 import tests (`timed out waiting for: import`) now pass with the pinned clock; all summary/summary_scroll tests still pass.
- `factory gate --item 9 --task 1`: PASS — format, lint, test (41s).

## Follow-ups
- None. Packet dictated merge-only; done exactly that.
