Status: done
Gate: PASS (format, lint, test)
## Changed
Finished the interrupted attempt (its code matched the packet; the only failure was 5 rustfmt violations, fixed per the gate's own format diff — `factory fmt` does not exist in this CLI build and `cargo` is blocked in the builder shell, so the edits were applied manually).
- `crates/financi/src/ui/mod.rs`: import `Suggestion`, `suggest_categories` in the `financi_db::queue` block.
- `crates/financi/src/ui/catalog.rs`: `Snapshot::suggestions: HashMap<String, Suggestion>` after `queue`; `load_sections` S_QUEUE block records `suggest_categories` and loads it right after `uncategorized_by_merchant`; `Catalog::merge` copies it beside `queue` — so every S_QUEUE reload (every categorize, every Transactions change) recomputes suggestions on the worker (AC5).
- `crates/financi/src/ui/queue.rs`: `suggestions` field cloned from the snapshot in `apply` (same snapshot as the groups — always fresh, no cache); cleared in `reset_after_restore`; row render overlays the picker cell (`.relative()`) with a listener-free `.absolute()` `h_flex` — `IconName::Sparkles` + the suggested category's "Parent › Child" label muted/italic, `.tooltip("Suggested from <because>")`, debug selector `queue:suggestion:<merchant>` — shown only while the picker has no pick; `picked` is true when a suggestion exists so Categorize enables; `categorize_merchant` falls back to the suggestion's `category_id` with no pick (banner error kept when there is neither); `categorize_focused` (Enter) accepts the suggestion only when `pick_query` is empty, preserving 018's nonsense-query behavior.
- `crates/financi/src/ui/tests/queue.rs`: `seed_coffee_rows`/`open_coffee_queue` helpers plus the two new tests (below).
- `crates/financi/src/ui/tests/reloads.rs`: the two exact-sequence query-log pins updated to the new two-query S_QUEUE section (`uncategorized_by_merchant` + `suggest_categories`) — mandated by the packet.
## Tests
- `queue_suggestion_prefills_and_categorize_accepts` in `crates/financi/src/ui/tests/queue.rs`: suggestion overlay paints for `COFFEE SHOP A #12`, its Categorize is enabled with no pick, a no-look-alike merchant (`Mystery Vendor`) keeps no suggestion and a disabled button; the button path accepts the suggestion and both rows land in Groceries after the reload (AC3, AC5).
- `queue_picking_overrides_suggestion` in the same file: picking Bus hides the overlay, and the rows land in Bus — Groceries untouched (override half of AC3).
- The updated `reloads.rs` pins prove suggestions recompute with every queue-section reload and nothing else reloads.
- Stay-green without edits, as the packet required: `the_queue_categorize_button_waits_for_its_picker` and the error-banner half of `escape_on_the_queue_page_clears_the_error_then_propagates` pass (their seeders have no categorized look-alikes, so those rows have no suggestion).
## Follow-ups
- Tooling gap, not code: the brief's `factory fmt` is absent from this build; the fix path was to apply the gate log's rustfmt diff by hand. Worth wiring a real fmt escape for builders.
- Tooltip on the content-sized overlay may swallow clicks over the suggestion text itself — accepted by the packet's DECIDED (picker stays clickable elsewhere; verified by the override test).
- Bulk acceptance of suggestions is T3; the bulk path (`bulk_target`, `bulk_categorize`, `checked`) was not touched.
