Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/categories/mod.rs`: `remove_node_optimistically` bumps `self.data_gen` after a real removal (after the `dead.is_empty()` early return) and `reparent_optimistically` bumps it once the child is lifted out — the 3.54 optimistic edits move the same mirror `apply` covers, so the tree/rule item-cache fingerprints (`(data_gen, selected…)`) must move with them; updated the `data_gen` doc comment.
- `crates/financi/src/ui/categories/mutations.rs`: bump `data_gen` in both failure-path rollbacks (move `Err` arm restoring the tree snapshot, delete `Err` arm restoring tree/counts/rules) — once the optimistic edit bumped the generation, the restored state must not be answered from the cache the optimistic frame built.
- `crates/financi/src/ui/tests/categories/tree.rs`: two regression tests for the blocking finding + the nit on the scroll test.
## Tests
- `an_optimistic_delete_repaints_without_the_deleted_rows` in `crates/financi/src/ui/tests/categories/tree.rs`: with the delete write still in flight (`cat_pending == Some(Delete)` after the frame), the next frame rebuilds both caches (counters grow) and the deleted node's `cat:tree-row` and the re-pointed rule's `cat:rule-row` stop painting — the exact stale-render scenario from the finding. Failed pre-fix (counters unchanged, rows stayed painted).
- `an_optimistic_move_repaints_the_node_under_its_new_parent` in the same file: after the optimistic move, with the write still in flight, the tree items rebuild and the moved node paints below its still-under-Drinks sibling (alphabetical parents ⇒ position proves the repaint) — 3.54's "re-parents at once" now becomes visible. Failed pre-fix.
- `categories_scroll_does_not_rebuild` (strengthened, nit): after the new selection, asserts `tree_items_built` grew as well as `rule_items_built`.
- Verified red on the two new tests before the fix (`factory test` on the file: 400 passed, the 2 new failed); focused file and full gate green after.
## Follow-ups
- The rollback bumps regenerate cost one extra cache rebuild on the failure path even though the emitted `Changed` refresh will `apply()` shortly after; chosen for self-consistency (the verifier's "rollback is self-consistent" only held while the optimistic edit bumped nothing).
- Packet's "~130 changed lines" is still exceeded cumulatively (this round adds ~135 test + ~20 impl lines); the impl remains the 3.85-pattern shape.
