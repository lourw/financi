## Goal
Run detection after imports and rule changes; keep user statuses.

## Read first (only these; use the line ranges)
- `crates/financi-db/src/import.rs:318-327` (`commit_import` tail) and `:589-598` (`undo_import` tail): both end `run_transfer_pairing` → `flags::detect_flags` → `tx.commit` — the v1.2 sites to follow.
- `crates/financi-db/src/rules.rs:79-90` (`add_rule`: runs `apply_new_rule` at :87, **not** `reapply_rules_with_use` — 017 made adds incremental), `:122-141` (`update_rule_with_use`), `:150-157` (`delete_rule_with_use`), `:169-190` (`move_rules_with_use`): the latter three each call `reapply_rules_with_use(&tx)?` immediately before `tx.commit()`.
- `detect_recurring` (T1, merged): `crates/financi-db/src/recurring.rs:55` — takes `&Connection`, opens its own `unchecked_transaction` (a savepoint inside an open tx, so it joins the caller's), upserts by merchant keeping non-auto `status`.
- Test pattern for driving a real import: `crates/financi-db/src/flags/tests.rs:118-139` (`csv()` + `import()` helpers around `commit_import`).

## Do
- Call `crate::recurring::detect_recurring(&tx)?` right after the `detect_flags` line at both import-commit sites (`import.rs:326`, `:597`), each with a one-line comment like the v1.2 ones (undo finds nothing; restored rows were detected on their own import).
- Call `detect_recurring(&tx)?` just before `tx.commit()` at the four rule-write sites: `add_rule` (after `apply_new_rule`), `update_rule_with_use`, `delete_rule_with_use`, `move_rules_with_use`. Do NOT hook `reapply_rules_with_use` itself — `reapply_rules` is a standalone utility used by perf benches too; detection belongs to rule writes.

## Verify
- Tests in `crates/financi-db/src/recurring/tests.rs`: `ignored_series_stays_ignored_after_import` (import ≥3 monthly charges, set the series `status='ignored'`, import again, assert status still `ignored` and members rebuilt), `rule_change_reruns_detection` (a rule write makes a recurring merchant's rows appear in `recurring_series` with no direct `detect_recurring` call).
- `scripts/test-focused.sh crates/financi-db/src/recurring.rs` and the full gate.

## Constraints
- ~60 changed lines; ignore `detect_recurring`'s return at the hook sites (as `detect_flags` does); no signature changes.
