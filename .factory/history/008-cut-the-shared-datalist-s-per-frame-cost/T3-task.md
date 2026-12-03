## Goal
Guard DataList scroll cost with a frame-budget test.

## Read first (only these; use the line ranges)
- `crates/financi/src/ui/tests/perf.rs:1-75`: run instructions, `open_shell_scaled`, `report`, `frame_times`, `FRAME`
- `crates/financi/src/ui/tests/perf.rs:225-242`: `perf_rules_page_scrolls_at_1000` (template)
- `crates/financi/src/ui/tests/perf.rs:397-434`: `debug_frame_budgets`
- `crates/financi/src/ui/tests/widgets.rs`: grep `struct .*Host` for an existing DataList test host

## Do
- Add `perf_datalist_scrolls_100k` (ignored, same attribute text as the template): a host view with 100 000 rows × 4 text columns + actions, 12 wheels of -400 px, `report(.., FRAME)`.
- Add a 10 000-row variant to `debug_frame_budgets` at `FRAME * 10`.

## Verify
- Run the ignored test in release locally once and paste the median in the report.
## Constraints
- ~80 changed lines, tests only.
