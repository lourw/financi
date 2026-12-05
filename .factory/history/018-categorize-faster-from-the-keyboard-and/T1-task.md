## Read first (only these; use the line ranges)
- `crates/financi-db/src/queue.rs:106-167`: `categorize_group` and 017's `categorize_group_with_use` wrapper
- `crates/financi-db/src/rules.rs:72-111`: `add_rule` / `add_rule_with_use` — since 017 a rule write is validate → INSERT → `apply_new_rule` → `detect_recurring` → commit in its own `unchecked_transaction`; it no longer runs a full `reapply_rules`
- `crates/financi-db/src/rules.rs:174-195`: `move_rules_with_use` — the multi-rule single-transaction pattern to copy (`ensure_assignable(&tx, ..)` once, raw `category_rules` writes, `detect_recurring`, commit)
- `crates/financi-db/src/rules.rs:263-319`: `apply_new_rule` — private; widen to `pub(crate)` (one word) for this task
## Do
- `categorize_groups(conn, merchants: &[String], category_id) -> Result<usize>` in `crates/financi-db/src/queue.rs` beside `categorize_group`: one `conn.unchecked_transaction()`; validate the target once with `ensure_assignable` (`crate::categories`, as `move_rules_with_use` does); one merchant-name substring rule per merchant (INSERT `category_rules` with `is_regex = 0`; skip merchants that already have an identical rule); after each inserted rule call `apply_new_rule(&tx, id)` — the incremental apply merged with 017, so there is no full `reapply_rules` (per-rule applies in id order store exactly what a reapply would); `crate::recurring::detect_recurring(&tx)` before `tx.commit()` (v1.3: every rule-write site runs it). Do not call `add_rule` inside the transaction — its `unchecked_transaction` issues `BEGIN` and nesting fails.
- Tests (inline `mod tests` in `queue.rs`; helpers `child_category`, `add_tx`, `category_of`): three merchants categorized in one call; a refusal rolls back all.
## Constraints
- ~80 changed lines.
- No `categorize_groups_with_use` variant — out of scope.
