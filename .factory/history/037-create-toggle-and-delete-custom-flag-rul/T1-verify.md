Verdict: PASS

## AC check
- AC1: ✅ `custom_rule_toggles_and_deletes` (ui/tests/flags.rs) proves every clause:
  `flags:rule:<id>` paints and sits below `flags:builtin:fx_fee` (y-order assert); the
  switch click writes `set_flag_rule_enabled(false)` (rules start enabled per
  flag_rules.rs:17, DB read via `list_flag_rules` proves the write); first delete
  click leaves the row; second removes it from the DB, the row unpaints, the
  cascaded flag's group (`flags:group:rule:Big purchase`) unpaints and the pill
  drops 4→3. Cascade is schema-level (`flags.rule_id … ON DELETE CASCADE`,
  0010_flag_rules.sql:26). Summary renders "Over $500.00" via `flow::money`
  (positive cents → no sign), category/merchant parts conditional. Section-open
  loads `list_flag_rules` with the settings (SectionLoad); every write refetches
  the list; `Changed(Domains::FLAGS)` is emitted only on delete.
- Focused suite (`factory test crates/financi/src/ui/tests/flags.rs`): green on the
  full run (484 passed; the one `queue::categorizing_a_queue_group…` failure in the
  first run did not reproduce and is a pre-existing flaky 3px scroll assert on an
  unrelated page).

## Findings
- [nit] `crates/financi/src/ui/flags.rs` (+156/−15): exceeds the packet's ≤80
  changed-lines budget. Scenario: none — the diff implements exactly the packet's
  Do list (no scope creep); 036's T1 set the same precedent (~208 lines). Fix:
  none needed; note the budget underestimated the row + write-through plumbing.
- [nit] `crates/financi/src/ui/tests/flags.rs:492`: after the first delete click the
  test asserts only that the row paints, not the "Click again to delete" label or
  that the DB still has the rule; two-click semantics are proven only indirectly
  (a no-op first click would fail the final `left == 0`). Fix: assert the armed
  button's label after the first click.
