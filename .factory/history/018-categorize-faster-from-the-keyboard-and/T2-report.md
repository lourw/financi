Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/tests/queue.rs`: added `queue_arrow_keys_move_focus_scrolls_into_view` (36 lines, tests only). Seeded 200 queue groups, focused the page root, pressed `down` 50 times, then asserted `queue:row-focus:<m[50]>` paints. Rows outside the viewport are virtualized away and paint no selectors, so the assertion only holds because `move_focus`'s `scroll_to_item` (queue.rs:629) scrolls the row into view — removing that line would fail this test. No implementation files touched; 265cd99 stands unchanged.
## Tests
- `queue_arrow_keys_move_focus_scrolls_into_view` in `crates/financi/src/ui/tests/queue.rs`: proves AC1's "keep it scrolled into view" clause on a list far larger than the viewport.
- `factory test crates/financi/src/ui/tests/queue.rs`: PASS (41s).
- `factory gate --item 18 --task 2`: PASS — format, lint, test.
## Follow-ups
- None.
