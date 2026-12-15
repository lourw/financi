Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/dashboard/dock.rs`: `apply_row_resize` non-drag branch now raises every row to at least its `subtree_min` (`max(cur, mins)`) instead of adopting measured sizes as-is, so a content drop that stacks panels in a row grows the row and the page instead of overlapping (032). Unmeasured (`None`) sizes no longer early-return: with saved heights the split is materialized from them, and with a changed row count from the viewport share (`dock_scroll.bounds().size.height / rows`), so the minimums apply before base measures. Startup / layout-reset flex state (no saved heights) is left untouched. `clamp_min_sizes` needed no change — it conserved the root total, which now already satisfies every min.
- `crates/financi/src/ui/tests/dashboard/dock.rs`: new regression test (see below).
- `docs/ui-conventions.md`: one line in the Dashboard dock paragraph — a content drop that stacks panels in a row grows the row to fit them.

## Tests
- `stacking_a_panel_in_a_row_grows_the_row` in `crates/financi/src/ui/tests/dashboard/dock.rs`: at 1200×720, drops the Summary title on the Chart content's bottom half; asserts AC1 (pairwise `panel:*` frame intersection ≤ 1 px and every panel height ≥ `panel_min` + ring) and AC2 (top row ≥ the two panels' summed minimum frame heights, scroll-content total grew by the difference, `panel:table` and the rows below keep their heights). Confirmed it fails against the unfixed code (pre-fix the first post-drop `apply_row_resize` saw `cur=[212.6, 212.8, 212.6]` vs `mins=[344, 212, 172]`) and passes with the fix.
- Full `tests/dashboard/dock.rs` and `dock_layout.rs` files pass (`475 passed; 0 failed`), and the full gate passes.

## Follow-ups
- None. Drop rules and indicator rendering untouched; non-test diff is 46 lines (≤80).
