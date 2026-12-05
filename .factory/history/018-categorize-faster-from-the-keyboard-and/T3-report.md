Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/queue.rs`: `checked: BTreeSet<String>` on `QueuePage` (empty in `new`; `apply` retains only merchants still in `groups`). New untitled checkbox column first (`QUEUE_SEL_W = 24.`, the Rules width); each row's cell is the Rules shape — `queue-selwrap-<m>` div with `stop_propagation` wrapping `checkbox("queue-sel-<m>")` whose `on_click` toggles `checked`. While `checked` is non-empty the heading slot holds the bulk bar (`queue:bulk-bar`, Move-bar shape): `queue:bulk-count:<n>` "N selected", searchable picker `queue:bulk-target` (built once on the bar's first render, kept in `pickers_need_items`' set-items loop, Confirm subscription mirrors the pick), `queue:bulk-categorize` (primary, disabled until the picker has a pick and `bulk_busy` is false) and `queue:bulk-clear` (ghost, empties `checked`). `bulk_categorize` collects the checked merchants in `groups` order, refuses while `writes_blocked`, and runs one `on_db_undoable("categorize N merchants", …)` calling `categorize_groups`; Ok → `Toast { "Categorized N merchants", undo }` + `Refresh` + clear `checked`/`bulk_busy`, Err → error toast, selection kept. Checked state rides on the cells callback; the items-cache fingerprint is untouched.
- `crates/financi/src/ui/mod.rs`: imported `categorize_groups` alongside `categorize_group_with_use`.
- `docs/ui-conventions.md`: extended the *To categorize* keyboard paragraph — checkbox column, the bulk bar replacing the heading while rows are checked (count + picker + Categorize + Clear), one rule per merchant in one DB call, one undo step, one toast.

## Tests
- `queue_bulk_categorize_three_merchants` in `crates/financi/src/ui/tests/queue.rs`: seeds 3 queue groups, clicks the three `checkbox:queue-sel-<m>` boxes, asserts `queue:bulk-bar` paints with count 3, sets `queue:bulk-target`'s picker to Groceries via `set_selected_value`, clicks `queue:bulk-categorize`, waits for the queue to empty, asserts the one toast "Categorized 3 merchants" and — querying `category_rules` through the seeded connection via `db.call` — exactly one rule per merchant with the merchant's own name as pattern.

## Follow-ups
- The bar's count selector is `queue:bulk-count:<n>` (a text-bearing selector like "…:3 selected" fails the `selectors_follow_the_page_thing_id_pattern` lint); the child still reads "N selected".
- `reset_after_restore` does not explicitly clear `checked`; `apply`'s retain unticks everything stale on the post-restore reload (packet scoped the prune to `apply`).
- Shift+↑/↓ and Escape deliberately not added (018 T4).
- `factory fmt` still absent in this factory build (T1 lesson); rustfmt diff applied by hand again.
