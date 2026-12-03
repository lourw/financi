Verdict: PASS

## AC check
- AC4 (T5 scope: DB layer only; UI wiring is T4/T6): ✅
  - Table override: `selecting_a_transfer_category_overrides_the_exclusion`
    (views.rs:2794) proves a selected transfer child/parent keeps its rows
    with Include transfers off, count agrees, and no-selection / expense
    selection still exclude transfers. Break the `match` at views.rs:189 →
    the row-id assertion fails.
  - Category detail: `category_transactions_includes_children_and_skips_hidden`
    (views.rs:2849) and `category_transactions_orders_newest_first_and_caps_at_limit`
    (views.rs:2880) cover parent-includes-children, hidden exclusion,
    `posted_date DESC, id DESC` and the limit cap. Query (views.rs:408)
    reuses the page SELECT column-for-column via the new `tx_row` mapper;
    exported from lib.rs like `list_transfers` (crate root re-export).
  - Aggregates unaffected: `FilterSql::new` table arg is `None` at views.rs:684,
    so spend/summary queries keep excluding transfers; count's join guard
    (views.rs:390) still joins `categories` whenever the new condition can
    reference `c`.

Test runs: `factory test crates/financi-db/src/views.rs` PASS;
`factory gate --item 21 --task 5` PASS (fmt, clippy, full suite) on the
real 2026-12-02 wall clock — the date-rot unblock holds. The pinned-clock
tripwire `the_test_clock_keeps_the_default_range_over_the_fixture`
(date_range.rs:34) fails if the pin is dropped (Last3Months from today
starts after 2026-09-01), so it is a real tripwire, not a tautology.

## Findings
- [nit] `crates/financi/src/ui/dashboard/state.rs:647` + date_range.rs: beyond
  the packet's "~120 lines / No UI changes" (224 insertions, 5 files). It is
  cfg(test)-only (shipped `today()` unchanged) and the board records it as the
  gate-unblock fix for the 34 date-rot failures from T5's first (failed)
  attempt, so accepted — but it pins the suite's clock and only the new
  tripwire guards the invariant. Scenario: fixtures drift past the pinned
  month again → tripwire fires, suite is otherwise blind to real-clock rot.
- [nit] `crates/financi/src/ui/tests/transfers.rs:342`: `pub(super)` widening
  has no external user yet (grep: only the in-file call at :405); it is T6
  prep sitting in T5's commit.
- [nit] No test calls `list_category_transactions` on a transfer-kind category;
  the doc's "transfers included" claim holds trivially (no kind predicate)
  but a future regression adding one would not be caught.

None blocking: AC4's DB-layer behavior is proven by falsifiable tests, gate
green, no leftover debug code, exports follow the T1 pattern.
