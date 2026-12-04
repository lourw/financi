## Problem
Categorizing on To categorize feels really slow. The row leaves at once (3.84 optimistic),
but each Categorize runs `categorize_group` (`crates/financi-db/src/queue.rs:116-150`),
which first scans every uncategorized row parsing its merchant (`pattern_matches_group`,
`queue.rs:152-175`), then `add_rule` → `reapply_rules_with_use`
(`crates/financi-db/src/rules.rs:79-95, 197-235`) re-evaluates every unlocked transaction
(100 000 at real scale) for one new rule. Then `Domains::RULES_TX` reloads the pages,
including a separate full `rule_use_stats` pass. Several quick categorizations queue up
behind each other on the single DB worker, so toasts and later rows lag.

## Acceptance criteria
- **AC1**: adding a rule re-evaluates only the rows the new rule's pattern matches (a substring rule pre-filters with `instr(lower(description_raw), lower(?))` / a regex rule by compiled match), giving exactly the same stored categories as a full `reapply_rules` (property-style test over the demo + seeded data comparing both paths)
- **AC2**: `categorize_group` checks the group match with one SQL-filtered query instead of parsing every uncategorized row, and returns the fresh rule-use counts (`add_rule_with_use`-style) so the UI skips its separate `rule_use_stats` pass after a categorize
- **AC3**: at LARGE scale (100 000 rows, 1 000 rules) `categorize_group` completes in under 50 ms in release (ignored perf test in `crates/financi-db/tests/perf_scale.rs`); a non-ignored test asserts it touches only matching rows (counter or `changes()`)
- **AC4**: five Categorize clicks in a row each show their toast within 100 ms of the DB finishing their own write (no reload storm): after a categorize the queue page reloads only the queue groups and the rule counts, and other pages reload lazily when shown (UI test with the debug query log `QueryLog` in `worker.rs`)

## Out of scope
- Changing matcher semantics or rule precedence
