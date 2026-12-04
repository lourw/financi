Verdict: PASS

## AC check
- AC2: ✅ `pattern_matches_group` (queue.rs:185-190) pre-filters with
  `instr(lower(description_raw), lower(?1))` over uncategorized/unhidden
  rows; the Rust check still decides every candidate. Sound because
  `merchant()` (parse.rs:104-107) only trims/prefixes — its output is
  always a substring of the raw description, so the filter can never
  drop a row the old scan accepted (non-ASCII covered by
  `categorize_group_matches_non_ascii_merchant`).
  `categorize_group_with_use` returns `(rule_id, HashMap<i64, RuleUse>)`
  and `categorize_group` stays the narrow action; ui/queue.rs:489 emits
  `ChangedWithRuleUse` so the reload skips the scan (skip honored at
  catalog.rs:611-615). Proven by
  `the_queue_categorize_reload_takes_the_counts_from_the_write`: query
  log shows `list_rules` ran but `rule_use_stats` did not, and the rules
  section shows the new rule with uses == 2 — fails if the skip or the
  counts break.
- AC3: ✅ `perf_categorize_group_at_scale` (perf_scale.rs:236-254):
  ignored, LARGE fixture with `assert_large_shape` pinning 1 000 rules /
  100 000 rows, 50 ms median budget asserted in `report` (perf_scale.rs:89).
  Non-ignored `categorize_group_writes_only_matching_rows` (queue.rs:636)
  arms a BEFORE UPDATE trigger after setup and asserts exactly the two
  matching rows are written; outsider and locked rows untouched.
- Tests run: `factory test crates/financi-db/src/queue.rs` PASS;
  `factory test crates/financi/src/ui/tests/queue.rs` PASS (incl. the new
  UI pin); `factory gate --item 17 --task 2` PASS (fmt, clippy, suite).

## Findings
- [nit] `crates/financi-db/src/queue.rs:595`: the fix round dropped the
  `rule_use == rule_use_stats(&conn)` comparison (fair — it was
  same-function-same-state), but the test is still named
  `..._matches_rule_use_stats` while pinning hand-written values.
  Rename or keep; the hand-written pins (new rule {2, -300}, bistro
  {1, -3000}, len == 2) do fail on pre-categorize, partial, or stale maps.
- [nit] Cumulative T2 diff is ~211 insertions vs the packet's ~100-line
  constraint; the overrun is almost entirely the AC3-mandated tests.
- Note: the release ignored perf test could not be re-run here (direct
  `cargo` is denied in this verifier's sandbox; `factory test`/`gate`
  only run the debug suite). The test is structurally correct and was
  added green in T1; this task's change only narrows the match-check
  scan, so it cannot have regressed the write path.
