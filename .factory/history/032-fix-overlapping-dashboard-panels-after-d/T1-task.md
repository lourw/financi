## Goal
After any non-drag layout edit, raise every row in `dock_row_heights` and in the row split to at least its `subtree_min`, growing the page instead of overlapping.
## Read first (only these)
- `crates/financi/src/ui/dashboard/dock.rs:636-847`: `subtree_min`, `clamp_min_sizes`, `apply_row_resize`, `fold_row_drag`, `clamp_sizes`.
- `crates/financi/src/ui/dashboard/dock.rs:74-82`: `panel_min`.
- `crates/financi/src/ui/tests/dashboard/dock.rs:19-50` (`open`, `drag`) and `:375-418` (`dropping_a_title_on_a_panels_right_half_moves_it_there`: the content-drop pattern to copy).
- `crates/financi/src/ui/tests/dashboard/dock.rs:419-500` (`resizing_a_row_changes_only_its_height`: how row heights / scroll content are measured).
## Do
1. Write the regression test first (below) and watch it fail. If the drop at 0.5 × width / 0.8 × height doesn't produce a vertical split, try 0.5 / 0.9 and print the panel bounds to confirm the overlap.
2. In `apply_row_resize`, in the non-drag branch, use `cur.iter().zip(&mins).map(|(c, m)| (*c).max(*m)).collect()` instead of `cur`. Make sure the measured-sizes early return doesn't skip a split whose rows are still flex halves: if any size is `None`, treat it as the viewport share (`dock_scroll.bounds().size.height / rows`, as the first-drag branch does) so the min still applies.
3. Check that `clamp_min_sizes` (runs after) doesn't shrink the rows back: it conserves the root split's total, which now already satisfies every min, so it should leave the rows alone. If it doesn't, skip the root vertical split in `clamp_min_sizes` (the rows are `apply_row_resize`'s).
4. Add one line to the Dashboard dock paragraph of `docs/ui-conventions.md`: a content drop that stacks panels in a row grows the row to fit them.
## Verify
- Add `#[gpui::test] fn stacking_a_panel_in_a_row_grows_the_row` in `crates/financi/src/ui/tests/dashboard/dock.rs`: `open(cx, 1200., 720.)`, drag `dashboard:title:summary` onto the chart content's bottom half, `settle`; assert AC1 (pairwise frame intersection ≤ 1 px; heights ≥ `panel_min`) and AC2 (top row height ≥ summed minimums incl. the 12 px ring each; the `panel:stacked` frame — still in the top row — does not overlap the next row's frames).
- Run the whole `tests/dashboard/dock.rs` and `dock_layout.rs` files with `scripts/test-focused.sh`.
## Constraints
- ≤80 changed lines. Don't change drop rules or indicator rendering.
