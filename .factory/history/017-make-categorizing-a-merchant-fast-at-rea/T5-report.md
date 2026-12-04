Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/tests/reloads.rs`: added `five_consecutive_categorizes_reload_only_the_queue_each`, the AC4 burst test (the packet's 6 implementation files were found ALREADY COMMITTED at HEAD in 98a3584 — the "uncommitted" work had landed under the T4 fix commit; nothing was rewritten, per the packet's "finish, don't restart").
## Tests
- `five_consecutive_categorizes_reload_only_the_queue_each` in `crates/financi/src/ui/tests/reloads.rs`: five Categorize clicks in a row; each click's toast is asserted to land with its own write before the next click, the logged queries across the burst are exactly five `uncategorized_by_merchant` (no reload storm: no other section runs between clicks), all five writes' counts ride the writes into the snapshot (sum 10), and the deferred catch-up on the next Rules visit is a single pass (`rule_use_stats` once) that never repeats the queue query and moves the sidebar pill to 0.
- Pre-existing AC4 tests re-run green: `categorize_reloads_only_the_queue_and_counts` (exact query log after one categorize; deferred sidebar pill pinned until catch-up; catch-up never repeats the queue query), `the_queue_categorize_reload_takes_the_counts_from_the_write` (counts from the write, no `rule_use_stats`, no `list_rules` until a page is shown), and the rollback/undo paths (`categorize_removes_the_group_in_the_click_frame_and_rolls_back`, the undo-toast test) — the error arm still emits the plain `Changed(RULES_TX)` reload.
- `factory test` on `ui/tests/reloads.rs` and `ui/tests/queue.rs`: PASS. `factory gate --item 17 --task 5`: PASS (all three checks).
## Follow-ups
- The visible sidebar pill stays at its pre-categorize count until the next page shown — the packet floated deriving it from the reloaded queue snapshot, but the committed tests (`categorize_reloads_only_the_queue_and_counts`) explicitly pin the deferred pill as the accepted behavior, so changing it would rewrite settled work; left as-is. If AC4's reader considers a momentarily stale pill a bug, deriving the uncategorized count from `snap.queue` is the small follow-up.
- AC4's "within 100 ms" is pinned structurally (toast emitted in the same update as the write's completion, one query per click), not as a wall-clock bound — consistent with how the suite pins responsiveness elsewhere.
- `factory fmt` does not exist in this build; formatting was fixed by applying the gate's reported rustfmt diff.
## Blocker
- none. Note for the scheduler: the T4 fix commit (98a3584) already carries this task's 6 implementation files; the only uncommitted change is the added burst test, left unstaged for the scheduler commit (no commit per builder rules).
