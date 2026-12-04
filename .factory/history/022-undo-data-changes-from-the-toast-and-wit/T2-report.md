Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/undo.rs`: added two TEMP triggers to `INSTALL` for `transfer_reviews` — AFTER INSERT (inverse `DELETE ... WHERE transaction_id=`) and AFTER DELETE (inverse full-row `INSERT` with `quote(OLD.*)`), both guarded by `_undo_active` like the rest. No UPDATE trigger: the pairing engine only deletes and re-inserts review rows (0003 comment + code), noted in a comment. This fixes the [blocking] finding: pair/unpair/Not-a-transfer rewrite `transfer_reviews` (resolve deletes the review, `run_transfer_pairing` recomputes from scratch), and those changes are now journaled so undo restores the table exactly.
- `crates/financi/src/ui/widgets.rs`: fixed the [nit] in `on_db_undoable` — after `f` commits, an `end_action` error (I/O-only edge) is ignored instead of returned, so the UI no longer treats a persisted write as failed (the next `begin_action` re-clears `_undo_active`, so a stale flag can't bleed into a later action).
- `crates/financi-db/tests/undo.rs`: `dump()` now includes `transfer_reviews` and orders by `rowid` (the table's PK is `transaction_id`, no `id` column; rowid==id for the other three, so their dump output is unchanged). Split `add_review_ids` out of `add_review` for explicit candidate lists.

## Tests
- `pair_restores_reviews_the_engine_rewrote` in `crates/financi-db/tests/undo.rs`: new regression test for the verifier's scenario — two Card-Payment card rows and three matching chequing debits, reviews offering all three; pairing c2/h1 makes the engine DELETE c2's review, DELETE-all and re-INSERT c1's review narrowed to h2,h3 (INSERT trigger exercised inside an action). Undo must delete the narrowed row and restore both originals; failed before the trigger fix.
- `pair_transfer_round_trips`, `not_a_transfer_round_trips` in `crates/financi-db/tests/undo.rs`: strengthened by the dump now covering `transfer_reviews` — both failed before the fix (restored dump was missing the review row) and pass after. The other 12 dump tests still pass unchanged.

## Follow-ups
- FK-cascade nuance (not AC2, not tested): deleting a transaction inside an action cascades to its `transfer_reviews` row, and FK actions do not fire triggers with the default `recursive_triggers=OFF`, so such a cascade would not be journaled. No AC2 action deletes transactions; if a future undoable action does, its review row would need explicit journaling (or a seq-ordered replay fix).
