## Read first (only these; use line ranges)
- `crates/financi/src/ui/categories/render.rs:596-650`: the detail panel's Rules section — the new region goes under it
- `crates/financi/src/ui/categories/mod.rs`: page state, selection handling, and where a selection change fires a worker load (grep `select`, `on_db`, `Task`)
- `crates/financi/src/ui/rules/list.rs:444-631`: the 3.85 matches-panel pattern to copy: `matches_columns` (`:446-453`), items built **once per load** as `Rc<Vec<DataItem>>`, `DataList::with_items(...).hide_heading()`, a stable `.selector(...)`, row `id` = index into the rows vec so the cells callback is O(1). Never rebuild items per frame.
- `crates/financi/src/ui/tests/categories/tree.rs`: categories-page test patterns (open_shell, selecting a category, wait_until)
- `docs/ui-conventions.md`: grep `Categories` for the *Categories* section
## Do
- When a category (parent or child) is selected on the Categories page, load `list_category_transactions(conn, id, 200)` (T5) through the same `DbWorker` path the page already uses.
- Render a "Transactions" region under Rules: a `DataList` of Date, Merchant, Account, Amount (money format as in the other lists), following the matches-panel pattern exactly: cache the loaded rows and the `Rc<Vec<DataItem>>` on the page state, rebuild items only when the rows change, row `id`s index the rows vec, selector follows the `page:thing` id convention (copy the matches panel's shape).
- Omit the region entirely when the list is empty (DECIDED: no empty-state row; the Rules section already fills the detail).
- Test `categories_detail_lists_transactions` in `crates/financi/src/ui/tests/categories/` (tree.rs or a sibling): seed a parent with one child, transactions on both plus one hidden row; select the parent, assert the detail lists the non-hidden rows of parent and child (Date/Merchant/Account/Amount) and not the hidden one; select the child, assert only its rows remain.
- Update `docs/ui-conventions.md` *Categories*: the detail panel is Rules, then Transactions (columns; newest first, 200-row cap; hidden excluded; omitted when empty).
## Constraints
- ~150 changed lines. If it grows much past that, finish the region + test and report the overflow rather than cutting the test.
