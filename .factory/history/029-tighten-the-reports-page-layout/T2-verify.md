Verdict: PASS

## AC check
- AC2: ✅ `year_grid_fits_its_rows` (crates/financi/src/ui/tests/reports.rs:319) asserts
  merchants.top ≤ grid.bottom + 24 px (the AC's literal check), plus a discriminating
  height assertion `grid.size.height ≤ LIST_HEADING_HEIGHT + rows*LIST_ROW_HEIGHT + 1`
  that fails on the old `flex_1` stretch (panel would fill the viewport). Both
  `reports:year-category:*` selectors from the existing year test still asserted painting.
  Scroll clause: `.overflow_y_scroll()` on `reports-year-scroll` keeps its `id` and matches
  the Monthly tab's proven pattern (year.rs:265 vs monthly.rs:157); not directly tested,
  but the packet's Verify section did not ask for a scroll test.

## Findings
- [nit] `crates/financi/src/ui/tests/reports.rs:331`: the 24 px gap assertion alone would
  also pass with the old stretched layout (merchants always sits gap_3 below the grid); the
  height bound on line 351 is what carries the AC. Fine as-is — both are present.
- [nit] AC2's "tab body scrolls when grid + merchants exceed the viewport" has no
  automated test (would need a many-row fixture). Implementation is the standard
  scroll-container pattern with the id preserved; packet did not require the test.

Checked: implementation matches packet steps 1–3 exactly (`.flex_none().h(...)` over the
panel helper's `flex_1`, `rows = items.len().max(1)`, inner column and `Some(review)`
v_flex de-stretched, `+2.` for `border_1`); docs/ui-conventions.md Reports paragraph
updated; exports untouched; non-test diff 27 lines (≤60). `factory test` on the file:
PASS (489 passed, new test ran); `factory gate --item 29 --task 2`: PASS (fmt, lint, test).
