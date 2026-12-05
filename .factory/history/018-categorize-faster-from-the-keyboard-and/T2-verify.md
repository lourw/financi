Verdict: PASS

## AC check
- AC1: ✅ `queue_arrow_keys_move_focus_scrolls_into_view` (tests/queue.rs:1966) closes the last untested clause. Non-tautological: rows are 40px (queue.rs:425 comment), the list is virtualized (`VirtualListScrollHandle`, queue.rs:119/1107) and off-screen rows build/paint nothing (proven by `the_queue_page_builds_only_the_visible_rows`). Row 50 sits ~2000px down; the 1440px test window fits ≤36 rows, so removing the `scroll_to_item(next, ScrollStrategy::Center)` line (queue.rs:629) would fail the `paints` assert.
- AC2: ✅ `queue_typing_picks_and_enter_categorizes_then_moves_on` (audited last round; implementation unchanged this commit).
- AC5: ✅ hint line (queue.rs:1157) + docs (audited last round; unchanged).

## Done-means
1. New test exists and exercises scroll-into-view — verified statically as above.
2. `factory test crates/financi/src/ui/tests/queue.rs` → PASS (39s, full financi lib binary; new test has no #[ignore]).
3. `git diff 265cd99..8470f9c --stat` = tests/queue.rs only, +36 lines; clean tree. No scroll fix was needed — move_focus already matches the show_rule pattern (rules/list.rs:363, identical call).

## Findings
- none blocking.
- [nit] tests/queue.rs:1970-1988: setup boilerplate duplicated from `queue_arrow_keys_move_focus`; acceptable given the packet's keep-diff-minimal constraint.

Constraints honored: tests-only, 36 lines, categorize_merchant / picker prune / Categorize button / type-to-pick buffer untouched.
