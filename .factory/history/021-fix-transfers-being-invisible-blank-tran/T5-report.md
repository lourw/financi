Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/views.rs`: added `list_category_transactions(conn, category_id, limit)` (kept from the interrupted attempt, verified against the packet): the shared table SELECT via a new `tx_row` row-mapper extracted from `list_transactions_page`, matching the category *and its children* (`t.category_id = ?1 OR c.parent_id = ?1`), `hidden = 0`, all dates/accounts/kinds, `posted_date DESC, id DESC`, `LIMIT`. Also kept the interrupted attempt's `FilterSql` fix (labeled 21 T3): with `Include transfers` off, a *selected* transfer category (or child of one) keeps its rows via the `EXISTS` lookup on the selected id; aggregate queries (no table) keep excluding.
- `crates/financi-db/src/lib.rs`: exported `list_category_transactions` alongside the other view queries.
- `crates/financi/src/ui/dashboard/state.rs`: **fix for the blocking finding** — `DashboardState::today()` now returns a pinned 2026-11-15 under `#[cfg(test)]` (production still `Local::now()`). The 34 gate failures were date-rot, not the T5 code: the suite's fixture (`amex-sep-oct.csv`, 1 Sep – 13 Oct 2026) and hard-coded expectations (67-row import waits, `["2026-09","2026-10","2026-11"]` month grids) assume the default Last-3-months window, which on the wall clock moved its floor to 1 Oct on 2026-12-01 and hid every September row. `today()` is the dashboard's only clock seam (relative tests already read it), so pinning it restores November semantics permanently and hermetically; all hard-coded test dates are ≤ 2026-11-15.
- `crates/financi/src/ui/tests/dashboard/date_range.rs`: regression test for that invariant.
- `crates/financi/src/ui/tests/transfers.rs`: kept the `pub(super)` on `seed_paired_transfers_and_card_payment` (used in-module; the visibility is the planned T4 sharing).
## Tests
- `the_test_clock_keeps_the_default_range_over_the_fixture` in `ui/tests/dashboard/date_range.rs`: proves the blocking finding is fixed — the default preset range covers the whole demo fixture whatever day the suite runs; full gate: 392 passed, 0 failed (was 34 timeouts).
- `category_transactions_includes_children_and_skips_hidden` in `views.rs`: parent selection lists its own and its child's rows, other categories excluded, hidden excluded; child selection lists only its own.
- `category_transactions_orders_newest_first_and_caps_at_limit` in `views.rs`: `posted_date DESC` then `id DESC`, limit keeps the newest rows.
- `selecting_a_transfer_category_overrides_the_exclusion` in `views.rs`: AC4's "regardless of Include transfers" at the DB level (child and parent selection), exclusion still stands without a selection, and count agrees.
## Follow-ups
- The board suggested a separate fix item for the date-rot (T3 report); it arrived as this task's blocking gate finding, so the fix landed here. If the scheduler still wants it isolated, the state.rs + date_range.rs hunks split cleanly.
- `list_category_transactions` lists every kind the category holds (transfers included, review-pending rows too); the packet didn't dictate excluding them — T6 can filter in the UI if it wants.
- T3's verify-only pass should re-confirm the FilterSql change now that the gate is green; T4 will consume the `pub(super)` seed helper.
