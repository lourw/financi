Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/tests/perf.rs` (only file; +79/−8):
  - New `perf_summary_scrolls_twenty_years` (`#[ignore]`, next to `perf_summary_twenty_years`, same 300-rule/100k/20-year seed): All-time range, asserts ≥239 months, then 8 vertical wheels at `viewport_centre(debug_bounds("panel:summary"))` and 8 horizontal wheels at `viewport_centre("summary:months-0")` — directions alternate per wheel so none parks at an end measuring a no-op; every wheel is followed by a timed `draw_frame`; `report("frame while scrolling 20-year summary", &times, FRAME)`.
  - `debug_frame_budgets`: added a 1-year Summary scroll (one wheel per direction on each axis, same two aim points) reporting `"debug frame, summary scroll"` at `FRAME * 10`. Placed **before** the `apply_search("cafe")` section: that search matches nothing on the YEAR seed and the grid stops painting when `summary.months` is empty (`summary.rs:776`), so `summary:months-0` no longer had bounds after it (found the hard way — first run panicked "summary:months-0 paints").
  - Refreshed the now-false "de-virtualized / not virtualized (3.100)" doc comments on the module budget list and `perf_summary_twenty_years` to match 009's windowing.

## Tests
- `debug_frame_budgets` in `crates/financi/src/ui/tests/perf.rs`: non-ignored; the new summary-scroll section passes at ×10 in the normal suite (proves the scroll path runs and lands within 160 ms/frame debug). `factory test crates/financi/src/ui/tests/perf.rs` green (413 passed, 0 failed).
- `perf_summary_scrolls_twenty_years` in `crates/financi/src/ui/tests/perf.rs`: the AC3 release-budget scroll test. **Not yet run** — see follow-ups.
- Full item gate `factory gate --item 9 --task 3`: format, lint (`-D warnings`), full workspace test suite — all green on the single full-gate run.

## Follow-ups
- **The ignored release run was impossible in this slot**: `cargo` is not in the builder shell allow-list and `factory test` forwards no `--ignored`/`--release` flags. The verifier or a maintainer should run it once: `cargo test --release -p financi --bin financi --features financi-db/dev-seed -- ui::tests::perf::perf_summary_scrolls_twenty_years --ignored --nocapture`. If the median misses `FRAME`, per the packet that is a real T1/T2 defect (do not loosen the budget). The debug ×10 scroll section passing is a weak proxy, not proof.
- Packet didn't dictate wheel directions; I alternate ±400 px vertically and ±3 000 px horizontally so every timed frame is a real window re-place.
