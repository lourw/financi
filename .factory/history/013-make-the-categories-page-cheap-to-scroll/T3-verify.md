Verdict: PASS

## AC check
- AC2: ✅ Row closure (`render.rs:893-940`) reads the Rules page entity once per list build (`let page = rule_page.read(cx)`, line 899); editor/error/preview state enter the closure as plain data captured from the once-per-frame read at `render.rs:144-149`; rows are built via the shared free functions `rule_row`/`rule_editor_row` (`rules/rows.rs:26,389`). `rg -n 'update\(cx' render.rs` yields only two hits (1011, 1033), both in the Escape action handler, not the row closure. All `update(cx)` calls in `rows.rs` (120, 141, 447, 475, 489) are inside `.on_click` callbacks — zero build-time updates. Regression guard: a reintroduced per-row `Shell`/page write-lock in the render pass double-borrows under GPUI and panics every categories test that draws rows; `rule_row_actions_are_built_only_for_visible_rows` (tests/rules.rs:1513) additionally pins the windowed row build via the `rule_rows_built` counter.
- AC4: ✅ `factory gate --item 13 --task 3` PASS (format, lint, test) on this exact tree (cached; T3's two commits are empty, so the tree equals the gate-verified T2 tip — consistent with the packet's HEAD NOTE).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/tests/mod.rs:156`: `wait_until`'s 10 s wall-clock deadline makes the full UI bin suite (409 tests, parallel) fail with "timed out waiting for: import" under heavy machine load — reproduced 35/409 twice on an loaded box, spread over queue/dashboard/categories-tree tests, all failing at the harness import wait before any categories-rules assertion. Pre-existing and environmental (T3 diff is empty), out of scope here; T4's perf work may want a load-tolerant deadline.

Constraints honored: both T3 commits empty; `perf.rs` and `seed.rs` untouched.
