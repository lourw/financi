Verdict: PASS

## AC check
- AC4: ✅ `five_consecutive_categorizes_reload_only_the_queue_each` (reloads.rs:537, in this commit) seeds 5 groups, categorizes each with its own write, and asserts: each click's toast lands before the next click; the whole burst's query log is exactly `["uncategorized_by_merchant"; 5]` (no reload storm, no `rule_use_stats`); `snap.uses` sums to 10 (all five writes' counts rode the writes); the next page shown runs the deferred catch-up exactly once (`rule_use_stats` count == 1) and never repeats the queue query; sidebar pill reaches 0. Exact-list asserts fail on any regression to broad reloads. Complements the pre-existing single-categorize test (`categorize_reloads_only_the_queue_and_counts`) which pins the exact catch-up query set. Confirmed the burst test ran by name in the focused log (404 passed).
- Gate: `factory gate --item 17 --task 5` → PASS (format, lint, test).

## Findings
- [nit] `crates/financi/src/ui/queue.rs:482`: AC4's "toast within 100 ms of the DB finishing its write" is structural, not measured — the toast emits in the write-completion block before `PageEvent::Categorized`, and the test approximates it (toast required before the next click). Acceptable for gpui tests; no action.
- [nit] `crates/financi/src/ui/tests/reloads.rs:468`: the packet suggested deriving the sidebar uncategorized count from the reloaded queue snapshot; the builder kept deferred `S_SIDEBAR`, so the pill stays stale until the next `go_page` (codified by the test). Packet says "prefer", AC text ("other pages reload lazily when shown") is satisfied; bounded staleness.
- [nit] Commit hygiene: the implementation rode the parent commit 98a3584 labeled "T4 (fix 1)"; 814bda5 contains only the burst test. No behavioral impact.

Constraints held: commit is test-only (100 added lines), no `today()`/T4-pin or financi-db changes, existing implementation untouched, no debug code.
