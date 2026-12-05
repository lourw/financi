Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/queue.rs`: added `categorize_merchants(conn, &[(String, i64)]) -> Result<usize>` right after `categorize_groups` — that function's transaction shape copied per pair: one `unchecked_transaction`, per pair `ensure_assignable` → trim merchant (`EmptyRulePattern` on empty) → skip-identical → INSERT → `apply_new_rule`; `detect_recurring` once before `commit`; returns rules created. `categorize_groups` untouched.
- `crates/financi-db/src/lib.rs`: re-exported `categorize_merchants` from the queue block.
- `crates/financi/src/ui/mod.rs`: imported `categorize_merchants` in the `financi_db::queue` block.
- `crates/financi/src/ui/queue.rs`:
  - State: `accept_armed: bool` (pub(super) for the test) + `accept_n: usize` beside `bulk_busy`; init `false`/`0` in `new`; `apply` recomputes `accept_n` from `groups` × `suggestions` (queue order, stale keys skipped) and disarms; `reset_after_restore` clears both with the suggestions.
  - Handler `accept_all_suggestions`, shaped on `bulk_categorize`: refuses while `writes_blocked`/`bulk_busy`; empty pairs → return; first click only arms (two-click confirm per *Destructive actions*, no modal); second click writes `on_db_undoable(&db, "categorize {n} merchants", categorize_merchants)` detached; success → one toast `Categorized {n} merchants` with undo + `Refresh`; refusal → error toast, busy cleared, re-armed for retry.
  - Header (old `Vec::new()` actions slot): `queue-accept-suggestions` button when `accept_n > 0` — label `Accept {n} suggestions`, armed label `Click again to accept {n}` with `.danger()`, `.flex_shrink_0()`, `.disabled(bulk_busy)`, debug selector `queue:accept-suggestions:{n}`; hidden at N = 0.
  - Escape chain: disarms `accept_armed` between the error-banner and checked-selection steps.
## Tests
- `categorize_merchants_categorizes_each_pair_in_one_call` in `crates/financi-db/src/queue.rs`: one call, two merchants → two different child categories; each merchant's rows get their own category; one merchant-name rule per pair in insertion order; unlisted merchants untouched.
- `categorize_merchants_refusal_rolls_back_everything` in `crates/financi-db/src/queue.rs`: a valid pair plus a parent-targeted pair → `ParentCategoryNotAssignable`, no rules written, no row categorized (all-or-nothing).
- `accept_all_suggestions_categorizes_each_row` in `crates/financi/src/ui/tests/queue.rs`: coffee fixture + `CORNER CAFE #7` → 3 groups, `queue:accept-suggestions:2` paints; click 1 arms (state true, 3 groups still, no toast); click 2 → toast `Some(("Categorized 2 merchants", false))`, 1 group left; Rules catch-up: Groceries == 4 (2 seeded + 2 accepted), Restaurants == 2; back on the queue the button paints neither at `:2` nor `:1` (N = 0 → hidden).
## Follow-ups
- The packet's UI-test expectation "Groceries == 3" is off by one for its own fixture: `seed_chart_rows` + `COFFEE SHOP A #3` already put 2 rows in Groceries, and accepting `COFFEE SHOP A #12` adds 2 → 4 (T2's `queue_suggestion_prefills_and_categorize_accepts` asserts exactly this 2→4 on the same fixture). The test asserts 4; semantics (each row into its own suggested category) unchanged.
- Refusal re-arms the button (packet said "keep armed for retry" while also clearing on click — implemented as re-arm on the error path so one click retries); no test pins this path.
- `accept_armed` made `pub(super)` (like `checked`) so the UI test can read it, as the packet's test sketch required.
