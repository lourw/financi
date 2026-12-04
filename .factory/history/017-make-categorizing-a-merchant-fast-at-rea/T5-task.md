## Goal
017 AC4: after a queue Categorize, only the queue groups reload and the rule-use counts ride the write; every other page is dirtied and catches up lazily when shown. The implementation ALREADY EXISTS uncommitted in this worktree and its own tests pass (verified 2026-12-03: full suite fails only on the T4 date rot, never on these tests). Finish, verify, commit — do NOT restart or rewrite it.

## State (run `git diff` on these 6 files; that is your starting point)
- `ui/catalog.rs`: `pending` section bits; `categorized()` patches `snap.uses`/`snap.rule_totals` from the write's `RuleUse` map, defers `S_CATEGORIES|S_RULES|S_SIDEBAR`, reloads `S_QUEUE` via keyed `call_keyed`, emits `DataChanged{RULES_TX}` so hidden pages mark dirty; `changed()` clears deferred bits a broader reload covers; `has_pending()`/`flush_pending()`.
- `ui/mod.rs`: `go_page` runs `flush_pending` when a page is shown; `PageEvent::Categorized` wires to `categorized()`.
- `ui/page.rs`: `PageEvent::Categorized(HashMap<i64, RuleUse>)`.
- `ui/queue.rs`: categorize success emits `Categorized(rule_use)` (replaces T2's `ChangedWithRuleUse` there).
- `ui/tests/reloads.rs`: `categorize_reloads_only_the_queue_and_counts` (asserts the logged queries after the categorize are exactly `uncategorized_by_merchant`, and the counts are in the snapshot).
- `ui/tests/queue.rs`: T2 tests adapted to the deferred behavior.

## Read first (only these; use the line ranges)
- `git diff` of the 6 files above.
- `crates/financi/src/ui/queue.rs:453-557` (`categorize_merchant`: optimistic removal, rollback, undo paths). NOTE: the old packet's 011 `groups_gen` instruction is moot on this branch — the previous attempt verified the queue list rebuilds from `self.groups` on each render; no generation counter exists. Do not add one.
- `crates/financi-db/src/worker.rs:230-260` (`QueryLog`).

## Do
- Run the focused tests (`factory test crates/financi/src/ui/tests/reloads.rs` and `.../queue.rs`); fix anything failing.
- Confirm the AC4 story end to end: exactly one logged query after a categorize, no separate `rule_use_stats` pass, deferred sections flushed once on the next page shown, undo/rollback paths still refresh, toast still immediate.
- If a visible sidebar/uncategorized count goes stale from the deferred `S_SIDEBAR`, prefer deriving it from the reloaded queue snapshot rather than widening the immediate reload.
- Then `factory gate` and commit the 6 files (plus any test you add) as `perf(categorize): Reload only what a categorize changes`.

## Constraints
- ~80 more changed lines at most; do not rewrite what is already there.
- Do not touch `DashboardState::today()`/the T4 pin, and do not change financi-db code (T1/T2 are verified).
