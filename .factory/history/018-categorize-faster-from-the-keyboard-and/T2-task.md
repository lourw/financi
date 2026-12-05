## Context (read this first)
The AC1/AC2/AC5 implementation is ALREADY committed in this worktree
(commits b2df23e and 265cd99: actions + bindings in ui/mod.rs:241-247,
`focused`/`pick_query` in ui/queue.rs, focus selector, hint line, both
tests in ui/tests/queue.rs:1921+). A previous round ran the full gate
PASS and its findings were PASS on every AC; the task is blocked only
because that verifier's report was cut off before its VERDICT block.
Do NOT re-implement or reformat anything; keep the diff minimal.

## Do (one deliverable)
- Close AC1's only untested clause, "keep it scrolled into view": add
  `queue_arrow_keys_move_focus_scrolls_into_view` to
  `crates/financi/src/ui/tests/queue.rs`. Pattern: the existing
  `queue_arrow_keys_move_focus` (tests/queue.rs:1921-1964) — seed with
  `seed_queue_thousands(conn, 200)`, go to the page, `wait_until` applied,
  collect the merchant vec `m` from `groups`, focus the page root, press
  `down` 50 times (`cx.simulate_keystrokes(handle, "down")`), then
  `draw_frame` and assert `paints(cx, handle, format!("queue:row-focus:{}", m[50]))`.
  Rows outside the viewport are virtualized away and paint no selectors,
  so this passes only because `move_focus` scrolls — no bounds math.
- If the test passes, touch nothing else. Only if it fails, fix the
  `scroll_to_item` call in `move_focus` (queue.rs:629; pattern is
  `show_rule`, rules/list.rs:363).

## Done means (verifier: check exactly these, then emit the VERDICT block)
1. The new test exists and exercises scroll-into-view (it would fail if
   the `scroll_to_item` line in `move_focus` were removed).
2. `factory test crates/financi/src/ui/tests/queue.rs` PASS.
3. The 265cd99 implementation is unchanged (or only a scroll fix per
   above). AC1/AC2/AC5 code was fully audited last round — including the
   gpui-pre dispatch order — do not re-audit internals.

## Constraints
- ~40 changed lines, tests only unless the new test fails.
- Do not touch `categorize_merchant`, the picker prune, the row's
  Categorize button, or the type-to-pick buffer.
