Verdict: PASS

## AC check
- AC1: ✅ `stacking_a_panel_in_a_row_grows_the_row` (tests/dashboard/dock.rs:421) drags summary's title to the chart content's bottom half at 1200×720, then asserts pairwise ≤1 px intersection over all five `panel:*` frames and each height ≥ panel_min + 2·DOCK_GUTTER − 1. Without the fix the test fails: if the root split is unmeasured the old early-return leaves `dock_row_heights` empty (`assert_eq!(heights.len(), 3)` fails); if measured, the old branch adopts `cur` unchanged and `clamp_min_sizes` pays for row 0 out of rows 1–2, breaking the `heights[1] >= share - 1` / table-height asserts (or frames overlap, breaking AC1).
- AC2: ✅ Same test asserts heights[0] ≥ 2·(160 + 12) − 1 (both stacked minimums incl. rings), rows below ≥ viewport/3 − 1, table frame height unchanged within 2 px, and total ≥ viewport + (min_stack − share) — scroll content is exactly Σ dock_row_heights (render.rs:353), so this proves the page grew by the difference.
- Packet step 3 (clamp doesn't shrink back): verified — after `apply_row_resize` writes [max..], `clamp_min_sizes` finds every min satisfied and is a no-op on the root; the inner chart/summary split is clamped up to their minimums, which is why AC1's per-panel floors hold.
- Packet step 4 (docs): ✅ one-sentence addition to the Dashboard dock paragraph.
- Gate: `factory gate --item 32 --task 1` PASS (format, lint, test); dock.rs and dock_layout.rs focused runs PASS.

## Findings
- [nit] `crates/financi/src/ui/dashboard/dock.rs:781`: deviates from the packet's literal instruction (viewport share for any `None` size) by returning early when `saved.is_empty()`. Justified (020 AC3 startup flex) and the drop scenario still applies minimums, but the `saved.len() != cur.len()` viewport-share path (dock.rs:786-793) is exercised by no test — untested branch.
- [nit] `crates/financi/src/ui/dashboard/dock.rs:757`: new comment says "flex halves" though the default stack is three rows (inherited wording).

Constraints honored: 48 non-test changed lines (≤80); no drop-rule or indicator-rendering changes; no debug leftovers.
