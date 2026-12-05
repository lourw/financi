Verdict: PASS

## AC check
- AC4: ✅ `accept_all_suggestions_categorizes_each_row` (ui/tests/queue.rs:2410) drives the real button: `queue:accept-suggestions:2` paints with the count, first click arms (`accept_armed` true, 3 groups intact, `last_toast` None), second click yields exactly one toast "Categorized 2 merchants" (undo attached) and 1 group left; per-merchant targets proven via cat_counts Groceries==4 / Restaurants==2 (fails if one category were used for all); button hidden at N=0 (`:2` and `:1` selectors gone). Bulk path proven DB-side: `categorize_merchants_categorizes_each_pair_in_one_call` and `categorize_merchants_refusal_rolls_back_everything` (queue.rs:1066, 1100) — one call, per-pair targets, all-or-nothing on parent refusal. Handler calls `on_db_undoable` once with journal label `categorize {n} merchants`; two-click confirm (no modal) per packet DECIDED.

## Verification run
- `factory test crates/financi-db/src/queue.rs`: PASS (249 tests, both new ones executed)
- `factory test crates/financi/src/ui/tests/queue.rs`: PASS (462 tests incl. new test and the stay-green T1/T2 tests)
- `factory gate --item 19 --task 3`: PASS (format, lint, test)

## Findings
- [nit] Diff is ~377 insertions vs the packet's "~140 changed lines" estimate. The estimate was arithmetically impossible for the mandated Do list (2 DB tests + handler + render + escape + a ~135-line UI test); nothing beyond the packet was built, so judged faithful to scope, budget note only.

## Notes (checked, no issue)
- `ensure_assignable` moved inside the loop for per-pair targets — still inside the tx; rollback test proves it.
- `categorize_groups`, `bulk_categorize`, `bulk_target`, `checked` untouched (diff is pure additions beside them).
- Packet's "Groceries == 3" was a miscount; the test's 4 (GROCER STORE + COFFEE SHOP A #3 + 2 accepted) matches the fixture.
- Escape disarm sits exactly between error-banner and checked-selection steps (queue.rs:1592); armed state disarms on any `apply`/restore; error path keeps armed for retry as specified.
- No leftover debug code; `let _ = this.update_in` matches the existing bulk pattern.
