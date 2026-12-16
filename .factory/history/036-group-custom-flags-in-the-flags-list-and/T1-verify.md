Verdict: PASS

## AC check
- AC1: ✅ `custom_flags_group_by_rule` asserts `flags:group:rule:Big purchase` and
  `flags:row:<id>` paint, and orders by y-coordinate (`fx_fee` group above the
  custom group). Removing the new block (flags.rs:391-424) makes the group
  selector never paint → test fails; breaking ordering fails the y assert.
  Header = rule name, selector matches spec, id = KINDS.len() + i per packet.
  Dismiss / Looks right: custom rows go through the identical `shown`-indexed
  actions closure (flags.rs:463+), the same code built-in rows use; dismiss on
  a custom row itself is only covered indirectly (see nit).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/flags.rs:404`: collapse state is keyed by the
  positional id `KINDS.len() + i`, so if all flags of an earlier rule vanish,
  later rules shift down an id and inherit/lose collapse state. Scenario:
  collapse "Big purchase" (id 4), dismiss the only "Alpha" flag → "Big
  purchase" becomes i=0 (id 3) and re-expands. This is exactly what the
  packet prescribed (`id KINDS.len() + i`), so not a deviation; a name-keyed
  set would be sturdier if this ever bothers.

Notes: `FlagRow.rule_name` is populated via the `LEFT JOIN flag_rules`
(financi-db/src/flags.rs:451), so direct-insert test rows group correctly.
Case-insensitive sort is safe: `create_flag_rule` rejects duplicate
lower(name) (financi-db/src/flag_rules.rs:47). `dedup()` after the
ci-sort is case-sensitive but unreachable given the DB constraint.
Constraint (≤50 impl lines): flags.rs churn is 40 lines; tests/docs
separate. `factory test crates/financi/src/ui/tests/flags.rs` PASS;
`factory gate --item 36 --task 1` PASS (fmt, lint, test).
