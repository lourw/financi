Verdict: PASS

## AC check
- AC1: ✅ `transfers::tests::list_transfers_lists_pairs_and_unpaired_rows_newest_first` seeds pairs + card payments via the real pairing engine, guards "no reviews remain", asserts `list_transfers` returns them (exact vec, so it fails if the empty-list bug regresses) and asserts `list_transactions_filtered` on the Transfers parent category returns every leg. Page-level assertion lands in T2 per plan. Ran: `factory test crates/financi-db/src/transfers.rs` PASS; `factory gate --item 21 --task 1` PASS.
- AC2: ✅ Both legs (out/in ids, date, both `Institution · account` names, amount, kind) and unpaired rows asserted with exact values; ordering (`ORDER BY 3 DESC, 1 DESC` over the whole UNION — cross-branch interleaving in the test proves it) and hidden exclusion covered by `list_transfers_excludes_hidden_rows`. Exported in `lib.rs`; DbWorker call correctly deferred to T2's snapshot.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi-db/src/transfers.rs:521`: unpaired branch lacks `AND t.transfer_excluded = 0`, unlike sibling queries at :93 and :405, and unlike the function's own doc comment (":500-501", rows appear "until it is resolved or excluded"). Scenario: review a card-side row (locked `Card Payment`), resolve "Not a transfer" → `transfer_excluded = 1` but category stays transfer-kind → `list_transfers` lists it forever as a transfer the user just disclaimed (same for the card leg after `unpair_transaction`). Packet said only "exclude hidden", so not a violation; make the T2 UI call (or add the filter + test) so the doc comment and SQL agree.
- [nit] 218 changed lines vs the ~130 constraint; the overage is test code and a second hidden-exclusion test, not scope creep (diff touches only the two packet files).

No tautological tests, no leftover debug code; paired-branch INNER JOIN on `categories` is safe because `set_category` un-pairs on manual recategorize (`overrides.rs:89-96`), so paired rows always carry a non-NULL transfer category.
