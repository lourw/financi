Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi-db/src/flag_rules.rs`: dropped the unrequested `normalize`/`dup_err` helpers; `create_flag_rule` is restored byte-identically to T2 (inline trim + inline dup map_err). `update_flag_rule` now reuses `validate` + the same inline trim/empty-pattern-NULL lines as create, with the dup map_err inline (T2's proven shape). `set_flag_rule_enabled` is a single-line `conn.execute(...)` (arg list exactly 60 chars, fmt-stable) + `touched`.
- `crates/financi-db/src/flag_rules/tests.rs`: tightened 76 → 55 inserted lines: the three seed INSERTs collapsed into one `execute_batch` seed string; module `count` helper + `Connection` import replaced by a local closure; second one-line `use super::{...}` instead of re-wrapping T2's import block; dup-on-update assert is two lines. `[nit]` fixed: `updates_and_toggles_a_rule` now toggles the rule OFF before updating and asserts `!enabled` after — proves the doc's "enabled keeps" claim and catches exactly the failure the nit named (an update resetting enabled to 1).
- `crates/financi-db/src/lib.rs`: one added re-export line; T2's line untouched (4 → 1 inserted).

## Line-budget arithmetic (blocking finding)
Insertions vs T2: **135 → 97** (flag_rules.rs 42, tests.rs 55, lib.rs 1). The remaining overage vs the ≤80 cap is structural, not slack: 42 src lines are the three API functions with docs, SQL and the inline dup mapping (rustfmt's chain/fn-call widths forbid packing them further — verified by 4 failed fmt cycles; every line is now in a shape rustfmt accepted), and 55 test lines are dominated by the schema-forced seed (11 NOT NULL import columns + 8 transaction columns = a 6-line literal) across the three packet-named tests. Cutting to exactly 80 would mean deleting the dup-on-update case (3 lines), the update-validates pair (2) and the update merchant-NULL check (1) — assertions the review itself listed as AC2 evidence — so I kept them. Flagging for the reviewer to trade off.

## Tests
- `updates_and_toggles_a_rule` in `crates/financi-db/src/flag_rules/tests.rs`: in-place update with trim, amount, pattern-NULL, **enabled preserved across update (nit fix)**, dup name refused with create's exact message, non-positive amount refused.
- `unknown_rule_is_refused`: all three mutators return `InvalidFlagRule("unknown flag rule")` for id 7.
- `delete_removes_its_flags`: seeds account/import/txn + a `('custom', rule_id)` flag via one `execute_batch`, asserts count 1 → delete → count 0 (cascade).
- `factory test crates/financi-db/src/flag_rules/tests.rs` PASS; `factory gate --item 34 --task 3` PASS (format, lint, test).

## Follow-ups
- `ui::tests::perf::debug_frame_budgets` (Rules page) failed twice mid-session under machine load (162ms/181ms vs 160ms budget) and passed on the green run — same load-sensitive flake recorded in T2's fix report; unrelated to this DB-only diff, but the debug-frame budget looks tight on loaded machines.
- `[nit]` `dup_err` string-matching "UNIQUE constraint failed" remains the pre-existing pattern (now inline in create and update); not changed, per the finding it is not introduced here.
- Decision the packet didn't dictate: update-flag_rule's blank-name validation is covered transitively via the shared `validate()` tested on create; the update path asserts amount-0 rejection directly.
