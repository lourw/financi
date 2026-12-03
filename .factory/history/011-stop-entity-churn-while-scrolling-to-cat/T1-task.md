## Goal
Make creating a row picker cheap and stop the per-row prune.

## Landed upstream — do not redo
This packet's first two steps shipped in 014 T1 (e175c21). `SubChoices` (`category_picker.rs:85-125`) is now an `Rc`-backed delegate: every picker — queue, Rules and Categories — wraps the `Rc<Vec<SelectGroup<SubChoice>>>` from `Catalog::cat_choices` (queue: `picker_for_row` 252-253, the re-set loop 554-564), so picker creation already costs an `Rc` clone, not a deep clone. The menu width is cached in the `Catalog` with the grouped items (`catalog.rs:280-283`, computed 519-520, accessor 337-338) and `render` reads it once per frame (queue.rs 567). Do NOT add a `SharedSubChoices` type or a per-page `Option<Pixels>` field — both are obsolete. The remaining work is the per-row prune and the test counter.

## Read first (only these; use the line ranges)
- `crates/financi/src/ui/queue.rs:29-107`: `QUEUE_PICKER_MARGIN` (29-32) and the `QueuePage` state fields — `pickers` (63), `picker_items` (67), `pickers_need_items` (87), `painted_lo`/`painted_hi` (96-97), the `#[cfg(test)]` counters `range`/`rows_built` (98-106)
- `crates/financi/src/ui/queue.rs:136-176` and `219-229`: `apply`'s catalog-change test (`Rc::ptr_eq` on `picker_items`, 168-175) and `reset_after_restore` (clears `picker_items`, 225)
- `crates/financi/src/ui/queue.rs:237-262` and `303-346`: `picker_for_row` (its `cx.new` at 252-253) and `input_for_row` (its `cx.new` at 313); the test accessors `queue_picker`/`queue_input` (277-296)
- `crates/financi/src/ui/queue.rs:356-405`: `note_paint_pass` (356-364) and `prune_visible` (377-405), incl. its doc comment (368-376)
- `crates/financi/src/ui/queue.rs:544-672`: `render` — the `focus_pending` block (547-551), the `set_items` loop (554-564), the `cat_menu_width` read (567), the `DataList` build with `.on_pass` (629-633), and the cells closure with the lazy picker/input creation and the per-row prune (639-672); `.menu_width(picker_menu_w)` rides at 780
- `crates/financi/src/ui/widgets.rs:807-835`: the list's row closure — the `measuring` flag (828) and why the per-frame row-0 measure call is never reported to `on_pass` (832-835)
- `crates/financi/src/ui/category_picker.rs:85-125`: the `SubChoices` delegate — context for why no shared-list work remains; do not touch it

## Do
1. **Prune once per frame.** Drop the per-row `if !measuring { this.prune_visible(cx); }` (670-672) and call `self.prune_visible(cx)` once near the top of `render` (after the `pickers_need_items` block, 554-564). No new `Cell` is needed: `DataList::on_pass` (633) already writes `painted_lo`/`painted_hi` through `note_paint_pass` (356-364) before the rows build, and the list's per-frame row-0 measure call is never reported to `on_pass` (3.105 — widgets.rs 807-835), so the Cells always hold a real paint range. The prune now uses the previous frame's range; `QUEUE_PICKER_MARGIN` (29-32, one screenful) already absorbs that lag. Update the comments that describe the old per-row prune: `prune_visible`'s doc (368-376, "the prune runs there too, once per built row"), the cells-closure comment (634-638, "it is also where the prune runs"), and the 3.105 comment's "must not create entities or prune" clause (645-656) — the `measuring` flag stays, it still guards the lazy picker/input creation (657-669).
2. **Test counter.** Add `#[cfg(test)] pub(super) queue_entities_created: std::cell::Cell<usize>` in the style of `rows_built` (field block 102-106, initialized 212-213), incremented at both `cx.new` sites in the row path — the picker (`picker_for_row`, 252-253) and the input (`input_for_row`, 313).

## Verify
- Add test `queue_scroll_back_and_forth_reuses_pickers` in `crates/financi/src/ui/tests/queue.rs`, copying the setup of `the_queue_prunes_pickers_as_its_window_moves` (791-887): seed 2 000 groups, go to To categorize, `draw_frame`. Then: one warm-up cycle down ~10 rows (`scroll.set_offset(point(px(0.), px(-400.)))`, `draw_frame`) and back (`set_offset(Point::default())`, `draw_frame`) — a few rows, well inside `QUEUE_PICKER_MARGIN`; snapshot `queue_entities_created` and the first visible row's picker entity (`p.picker("QUEUE MERCHANT 0000")`); run the measured cycle down and back with a `draw_frame` each; assert the counter did not move (no picker or input rebuilt), `p.picker(...)` still hands back the same entity handle, and `picker_count()` is still bounded (`< 100`).
- The existing prune tests must stay green untouched: `the_queue_prunes_pickers_as_its_window_moves` (791+), `a_scrolled_queue_row_keeps_its_picker_and_can_categorize` (898+), `exact_page_scrolls_move_the_window_instead_of_growing_it` (1018+), and `a_pass_that_continues_the_ids_still_moves_the_window`, which drives `note_paint_pass` + `prune_visible` directly (1073, calls at 1092-1093).
- Full gate.

## Constraints
- ~80 changed lines (the shared-list and menu-width steps landed upstream, shrinking this task). Keep selectors and test accessors (`queue_picker`, `has_picker`, `picker_count`).
- `note_paint_pass` (356) and `prune_visible` (377) keep their `pub(super)` signatures — tests call them directly.
- Don't touch `Catalog::cat_choices`/`cat_menu_width` (catalog.rs 331-338 — already hands out the `Rc` and the cached width), `SubChoices` or the Rules/Categories pickers (they share the `Rc` already), or gpui-kit itself.
