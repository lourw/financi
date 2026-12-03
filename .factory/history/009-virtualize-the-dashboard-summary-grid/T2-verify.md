Verdict: PASS

## AC check
- AC1: ✅ Row window verified by code: `filter_map` early-returns for rows
  outside `[first_row, last_row]` before any month cell is built
  (summary.rs:480-485 at commit), so out-of-window rows never reach the
  3.102 cell counter. Overscan 2 each side, clamped. The 80x240
  counter-proving test is T4's per the packet; T2's bar (window exists,
  rows outside never built) is met.
- AC2: ✅ `factory test summary_scroll.rs` and `factory test summary.rs`
  both PASS. Diff touches only the two allowed files; sticky name column,
  shared `summary_scroll`, `restrict_scroll_to_axis`, both scrollbar
  overlays and all selectors are byte-identical (row markup only
  re-indented into `Some(..)`). Spacer math is exact:
  top_spacer + windowed rows + bottom_spacer = body_h, so scrollbar
  extent/thumb is unchanged; the header-in-scroller offset (~26.5 px) is
  covered by the ~61 px overscan, and the clamp makes max-scroll plan the
  true bottom. `row_h` matches the markup's `is_income` height choice.

## Findings
- [nit] `summary.rs:444` (commit): the row window plans off the raw
  `summary_rows_scroll` offset while the header + gap_1 (~26.5 px) sits
  above row 0 inside the same scroller; correctness relies on overscan
  (2 rows, ~61 px) covering that. Documented in the comment, but silently
  breaks if the header grows past ~61 px or overscan shrinks. Consider
  subtracting the header block height from `scroll_y` in T4's refactor.
- [nit] No existing test pins the windowed content height exactly (the
  40-row test only asserts `max_offset > 0`), so a few-px spacer drift
  would stay green. T4 should assert `summary_rows_scroll.max_offset()`
  equals the unwindowed value.
- [nit] `60590a336cc7` ("fix 1") is an empty commit; the change lives in
  e0e31b7. Harmless, but squash will keep a misleading message.

Notes: viewport_h = 0 pre-measurement builds rows 0..2 only — same
transient pattern as T1's column window; probe settles within the
`settle()` frame pumps the tests use. No debug leftovers. ~188 touched
lines (packet said ~120) — inflation is mechanical re-indent.
