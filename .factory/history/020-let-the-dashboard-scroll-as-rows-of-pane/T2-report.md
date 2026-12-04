Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/dashboard/dock.rs`: continued from the interrupted attempt — kept its helpers (`row_group_count`/`row_of_h_split`, `drop_to_new_row`, `prune_row_heights`, the `can_drop` row cap, the indicator suppression) and fixed its two compile errors: the private `NodeId::from_u64` (the group skin now caches its row's panel count in a `Cell<usize>` set from `content_frame`, read by `render_drop_indicator`) and the moved `frame` (`can_drop` chained fluently on the content frame).
- `crates/financi/src/ui/dashboard/render.rs`: the "Drop here for a new row" zone (`dashboard:new-row-drop`, `NEW_ROW_DROP_H` tall, pinned to the bottom of the dock container, shown while `cx.has_active_drag()` — the window refreshes on drag start and end, so it appears and goes with the drag); its `on_drop` calls `drop_to_new_row` (a `Bottom` split of the row stack's last child — `insert_beside` makes it a sibling row and halves that row's measured slot, which the deferred fold then adopts into `dock_row_heights`). Wired `prune_row_heights` into the `LayoutChanged` subscription as the first deferred task, before the row fold.
- `docs/ui-conventions.md`: dock paragraph now states the three-panel row cap, the refused edge drop, the new-row drop zone (tokens named), and that an emptied row disappears with its saved height.
## Tests
- `drag_panel_to_new_row` in `crates/financi/src/ui/tests/dashboard/dock.rs`: no zone while idle, zone paints while a panel is dragged, dropping on it puts Chart in a new row below the last, its old row keeps Stacked, the new row is tab-less, and the row heights list grows to 3.
- `row_disappears_when_emptied`: tabbing the bottom row's only panel into the top row collapses the stack to one row and truncates its `dock_row_heights` entry (len 1).
- `fourth_panel_refused`: a two-panel row offers the edge-drop indicator (and a third joins), but over a full row no indicator paints, the release moves nothing, and no row is added.
- Full `financi` bin suite passes; the gate's only failure on the first attempt was a fmt diff (fixed by hand — `factory fmt` is not a command in this CLI) and one flaky run of `ui::tests::perf::debug_frame_budgets` (Rules page, unrelated to the dock; passed on re-run and in the focused run).
## Follow-ups
- The new-row zone shows for any active window drag, not only `DragPanel` (gpui exposes no payload type on `has_active_drag`); panel drags are the only drags the dashboard starts, so this is cosmetic-by-construction.
- Implementation (dock.rs + render.rs) lands ~220 changed lines against the packet's ~150 — mostly the retained helpers from the interrupted attempt; no behavior beyond AC3 was added.
