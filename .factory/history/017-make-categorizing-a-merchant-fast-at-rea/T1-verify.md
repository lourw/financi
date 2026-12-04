Verdict: PASS

## AC check
- AC1: ✅ `incremental_apply_matches_full_reapply` (rules.rs:1705, dev-seed) adds 7 patterns
  (substring, case-variant, accented, two regexes, two no-matches) over the seeded demo via
  the real `add_rule` path, then asserts a full `reapply_rules` changes nothing (idempotent,
  so equality proves the narrow apply hit every row the wide one would); `changed_any`
  guards against vacuous no-op adds; locked rows re-asserted each round. Non-tautological:
  misses, mis-writes, wrong winners or touched locked rows all fail it. Focused run passes.
- AC3: ✅ non-ignored `apply_new_rule_touches_only_matching_rows` (rules.rs:1655) asserts the
  scope counter is exactly the 3 pattern-matching rows (locked, non-matching ASCII and
  admitted-but-non-matching non-ASCII rows excluded) — fails if scope widens. Ignored
  `perf_categorize_group_at_scale` (perf_scale.rs:238) runs the real `categorize_group` on
  LARGE shape (asserted 1 000 rules / 100 000 rows), 5 timed passes + warm-up, median < 50 ms;
  `debug_budgets` mirrors it at ×10 in CI. Release ignored run not reproducible in my sandbox
  (cargo blocked); builder reports tests run at this commit, gate PASS (cached).

## Findings
- [nit] `crates/financi-db/src/rules.rs:268`: doc claims the pre-filter is "a superset, never
  a miss", but both SQL branches exclude a pure-ASCII row while the pattern is non-ASCII:
  for a pattern whose Unicode lowercase is ASCII (Kelvin `K`→`k`, `ﬀ`→`ff` — the exact case
  core handles at financi-core/src/rules.rs:82,98-103), `instr(lower(ascii_desc), lower(pat))`
  is 0 and the byte-length fallback is false, so e.g. rule `K`(U+212A) leaves "MILK STORE"
  uncategorized until the next full reapply (import/edit), diverging from core semantics.
  Exotic patterns only, and the AC's own prescribed pre-filter shares the hole; fix by
  skipping the instr branch when `pattern.to_lowercase()` is ASCII but the pattern isn't.
- [nit] `crates/financi-db/src/rules.rs:104-105`: `add_rule_with_use` now derives counts from
  `rule_use_stats` after the tx commits (was inside the tx via `reapply_rules_with_use`).
  Safe here (writer-thread serialization; `reapply_rules_with_use_matches_rule_use_stats`,
  rules.rs:1094, pins the two maps equal on an applied DB) but the doc could note the
  counts reflect post-commit state.

No scope creep (only the two packet files; `reapply_rules` semantics untouched), no leftover
debug code, `categorize_group` stays incremental (no count pass), packet's follow-up
(incremental counts) correctly documented rather than half-done.
