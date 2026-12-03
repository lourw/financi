Verdict: PASS

## AC check
- AC1 (T2 part): ✅ `transfers_page_lists_paired_transfers_without_reviews` (ui/tests/transfers.rs:402) seeds paired transfers + a locked card payment, no reviews; asserts page state lists 2 transfers, `transfers:empty` does NOT paint, and both `transfers:pair:{out}` rows paint. Fails if `list_transfers` stops loading (wait_until times out) or the empty state reappears. The dashboard category-filter half of AC1 is T3's per the plan.
- AC3: ✅ render puts `reviews_section` (byte-identical extraction, existing review tests still pass) before `pairs_section` (transfers.rs:469-474); pairs `DataList` has Date / From → To / Amount / Kind (transfers.rs:351-356); Unpair `row_action_button` (IconName::X, tooltip "Unpair") only when `in_id` is Some (transfers.rs:394-408), wired to `unpair_row` → `unpair_transaction`. `unpair_from_transfers_page` (tests:446) proves the full path: hover-reveals the button, clicks it, waits for the pair to leave the list, checks the toast and the "No transfers yet." empty state, which now requires both sections empty (transfers.rs:450).
- AC5: ✅ sidebar untouched — pill still `snap.reviews.len()` (sidebar.rs:137); docs/ui-conventions.md *Transfers* rewritten to describe reviews-first, the pairs list, pill semantics, and the new empty-state text. *Categories* is T3's doc duty per the plan.

Gate: `factory gate --item 21 --task 2` PASS (fmt, clippy, tests); focused `factory test crates/financi/src/ui/tests/transfers.rs` PASS (8 tests, 25s).

## Findings
- [nit] `crates/financi/src/ui/transfers.rs:469`: no test renders reviews and pairs simultaneously, so "reviews first" rests on code order plus unchanged review tests. Scenario: a future edit swaps the two `sections.push` calls and no focused test fails. Fix: extend a test with a tie seed + a paired transfer and assert `transfers:review:*` bounds sit above `transfers:pairs`.
- [nit] 410/-119 changed lines vs the packet's ~150: ~215 added lines are the pure extraction of the existing reviews `DataList` out of `render()`; net new logic (~90 lines in `pairs_section` + snapshot wiring) is in the spirit of the constraint.

No blocking issues: both new tests are behavioral (state + painted selectors + toast), non-tautological, and fail without the fix; no debug leftovers; `list_transfers` errors propagate through the catalog's existing error path.
