Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/queue.rs`: added `categorize_groups(conn, merchants, category_id) -> Result<usize>` beside `categorize_group` — one `unchecked_transaction`; target validated once with `ensure_assignable`; one merchant-name substring rule per merchant (`is_regex = 0`), skipping merchants that already have the identical rule; `apply_new_rule(&tx, id)` after each insert (017 incremental apply, no full reapply); `detect_recurring(&tx)` before commit. Empty/whitespace merchant → `EmptyRulePattern`, consistent with `add_rule`.
- `crates/financi-db/src/rules.rs`: `apply_new_rule` widened to `pub(crate)` (one word).
- `crates/financi-db/src/lib.rs`: re-exported `categorize_groups` alongside the other queue actions.
## Tests
- `categorize_groups_categorizes_three_merchants_in_one_call` in `queue.rs`: three merchants categorized in one call, one substring rule each named after its own merchant, unchecked merchant untouched.
- `categorize_groups_skips_identical_rules` in `queue.rs`: re-running with a merchant that has the identical rule creates nothing; same pattern for a different category is a new rule.
- `categorize_groups_refusal_rolls_back_everything` in `queue.rs`: parent target refuses with `ParentCategoryNotAssignable`, no rules written, no rows categorized, database usable afterwards.
## Follow-ups
- `factory fmt` does not exist in this factory build (and `cargo` is not on the builder's allow-list); I applied the rustfmt diff from the gate's format log by hand. Whoever owns the shell rules may want `factory fmt` added or the lesson updated.
- Return value is the number of rules *created* (identical-rule skips are not counted); T2's toast should use it as N — checked merchants whose rule already existed are effectively no-ops.
- Merchants are trimmed before INSERT, matching `add_rule`/`validate_rule` trimming; the queue never emits empty merchants anyway.
