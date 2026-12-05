Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/import.rs`: `detect_recurring(&tx)?` after `detect_flags` at both import-commit sites (`commit_import`, `undo_import`), in the same transaction, with v1.2-style comments; return ignored.
- `crates/financi-db/src/rules.rs`: `detect_recurring(&tx)?` before `tx.commit()` in `add_rule` (after `apply_new_rule`), `update_rule_with_use`, `delete_rule_with_use`, `move_rules_with_use`. `reapply_rules` itself is NOT hooked (benches use it standalone); comment at the `add_rule` hook says why.
- `crates/financi-db/src/recurring.rs`: two fixes the packet's premise required. (1) rusqlite 0.37's `unchecked_transaction` is a plain BEGIN — it does NOT nest as a savepoint, so calling `detect_recurring` inside the hooks failed with "cannot start a transaction within a transaction" (55 tests). It now opens its own transaction only when `conn.is_autocommit()`, and writes directly into the caller's open transaction otherwise (same pattern as `detect_flags`): atomic standalone, joins the import/rule tx when hooked. No signature change. (2) T1 shipped `recurring/tests.rs` but never declared `#[cfg(test)] mod tests;` — its 8 tests had never run; added the declaration.
- `crates/financi-db/src/recurring/tests.rs`: two new tests + `csv`/`setup_import`/`import` helpers modeled on `flags/tests.rs`; also applied the current rustfmt's reformat of three pre-existing T1 lines (5-element array literals, tuple assert_eq) to satisfy the format check.
## Tests
- `ignored_series_stays_ignored_after_import` in `crates/financi-db/src/recurring/tests.rs`: a real `commit_import` detects the series; after setting `status='ignored'`, a second import re-runs detection, rebuilds members (4, `last_seen` advances) and keeps `ignored`. Failed red before the hooks (no series after import).
- `rule_change_reruns_detection` in the same file: rows alone leave `recurring_series` empty; an `add_rule` call makes the merchant appear with correct cadence/members, with no direct `detect_recurring` call. Failed red before the hooks.
- `factory test crates/financi-db/src/recurring.rs` and full `factory gate --item 3 --task 2`: PASS (format, lint, test; 236 lib tests incl. T1's now-compiled ones).
## Follow-ups
- The packet claimed `unchecked_transaction` joins an open tx as a savepoint; false for rusqlite 0.37 (savepoints need the `savepoint()` API, which takes `&mut`). Worth a lessons entry so future tasks don't assume nesting; any other helper relying on that premise will blow up when hooked.
- T1's unwired test module suggests auditing other sibling `tests.rs` files for missing `mod tests;` declarations.
- `factory fmt` does not exist in this factory build (and cargo/rustfmt aren't in the builder's allow-list); formatting had to be derived from the gate's format.log and applied by hand.
