Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/queue.rs` (test module only): strengthened `categorize_group_with_use_matches_rule_use_stats` per the [nit] — dropped the near-tautological `rule_use == rule_use_stats(conn)` equality for hand-written expectations: the new rule's entry is exactly {count: 2, total_cents: -300} (refund nets in), the older rule's entry is exactly {count: 1, total_cents: -3000}, and the map holds exactly two entries. A stale (pre-categorize) map, a new-rule-only map, or extra entries each fail loudly now.
- `crates/financi/src/ui/tests/queue.rs`: added `the_queue_categorize_reload_takes_the_counts_from_the_write` (debug-only, like the Rules-page twin at rules.rs) closing the [nit] that no query-log test pinned the *queue* path — after clearing the log it categorizes a queue group and asserts (a) `list_rules` ran, so the rules section reload is real and the skip below is not vacuous, (b) `rule_use_stats` never ran, and (c) the carried counts landed: `catalog.snap.uses` holds 2 for the new rule. Reverting the queue write to `Changed(RULES_TX)` fails (b); dropping the carried map fails (c).
- No production code changed: the [nit] on `pattern_matches_group` (always-filter vs the packet's conditional) was verified sound unconditionally by the verifier; the doc comment carrying the superset proof is untouched.
## Tests
- `categorize_group_with_use_matches_rule_use_stats` in `crates/financi-db/src/queue.rs`: proves the returned counts are fresh and complete for both rules, from expectations derived independently of the impl.
- `the_queue_categorize_reload_takes_the_counts_from_the_write` in `crates/financi/src/ui/tests/queue.rs`: proves the queue categorize reload skips the `rule_use_stats` scan while the counts still reach the snapshot (AC2's UI half on the queue path).
- `factory test crates/financi-db/src/queue.rs` PASS (190 passed); `factory test crates/financi/src/ui/tests/queue.rs` PASS (401 passed, new test confirmed `... ok` in the log); `factory gate --item 17 --task 2` PASS.
## Follow-ups
- None new. Unchanged from T1: `add_rule_with_use`'s full `rule_use_stats` pass on the Rules-editor path (incremental counts) remains the open cost.
