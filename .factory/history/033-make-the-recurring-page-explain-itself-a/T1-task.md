## Goal
Explain the page in its empty state and above the list.
## Read first (only these)
- `crates/financi/src/ui/recurring.rs (Render for RecurringPage)`: the empty-state branch and the body.
- `crates/financi/src/ui/tests/recurring.rs:1-60,158-232`: `insert_txn`, `seed_recurring`, `open_recurring`, `rows_and_total_match`.
## Do
1. In the empty branch, make the centred block a `v_flex().items_center().gap_1()` with the existing "No subscriptions yet." (keep `recurring:empty` on the outer element) and the `recurring:empty-help` line (`text_sm`, muted, `max_w(px(420.))`, centred text).
2. When `series` is non-empty, render the `recurring:hint` line (`text_sm`, muted) between the header and the list panel.
3. Update the *Recurring* paragraph of `docs/ui-conventions.md`.
## Verify
- Add `#[gpui::test] fn empty_state_explains_detection` (no seed: assert `recurring:empty` and `recurring:empty-help` paint) and `#[gpui::test] fn list_shows_the_hint` (with `seed_recurring`: `recurring:hint` paints) in `crates/financi/src/ui/tests/recurring.rs`.
## Constraints
- ≤50 changed lines.
