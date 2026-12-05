Verdict: PASS

## AC check
- AC1: ✅ `pack_data_is_well_shaped` (154 rules, 14 parents, non-empty
  patterns), `plan_maps_pack_onto_existing_categories` (mapped rules get
  existing child ids, existing pairs not in `new_categories`, unmapped
  parents listed, `would_categorize == 2` exactly),
  `plan_skips_patterns_that_already_exist` (lowercase existing rule skips
  pack's uppercase pattern; already-categorized rows don't count).
  Preview reuses `CompiledRules::winner_ids` — same engine as
  `reapply_rules` — and fake planned ids > max(id) preserve the relative
  ordering real rowids will get, so preview/apply tie-breaks agree.
- AC2: ✅ `apply_creates_categories_and_twice_adds_nothing` (rules ==
  plan.rules.len(), rows categorized, second plan empty, stale plan
  re-apply adds nothing), `apply_never_touches_locked_rows` (locked row
  keeps (Some(coffee), 1), unlocked sibling recategorized),
  `apply_without_create_missing_skips_rules_for_missing_categories`
  (0 rules, category count unchanged, row stays NULL). Apply is one
  `unchecked_transaction`, calls `reapply_rules` once then
  `detect_recurring` before commit, matching the rules.rs:88-91
  convention; no UPDATE/DELETE on existing rules.

Gate: PASS (fmt, clippy, full test suite). Focused: PASS.

## Findings
- [nit] `crates/financi-db/tests/starter_pack.rs:120-121`: category-name
  matching is only tested with the pack's exact case; deleting `lower()`
  in the plan key (starter_pack.rs:119) would not fail any test. Add a
  `create_parent(&conn, "GROCERIES", ...)` variant.
- [nit] `crates/financi-db/src/starter_pack.rs:168`: preview counts only
  `hidden = 0` rows but `reapply_rules` (rules.rs:221) also categorizes
  hidden unlocked rows, so `would_categorize` can undercount. Documented
  in the docstring; fine for a preview, worth knowing.
- [nit] `crates/financi-db/src/starter_pack.rs` is 255 lines vs the
  packet's ~150-line estimate (much of it doc comments); AC naming says
  `StarterPack`, implementation ships `PackRule`/`StarterPlan`.

No debug leftovers; no `unwrap()` in src; data file contains all packet-
listed merchants (TIM HORTON substring covers TIM HORTONS); demo-fixture
test asserts >= 60% with real counts.
