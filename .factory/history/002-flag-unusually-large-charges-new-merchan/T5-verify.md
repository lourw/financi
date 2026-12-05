Verdict: PASS

## AC check
- AC8: ✅ `flagged_row_shows_icon` (ui/tests/dashboard/table.rs:686) seeds an open flag (with detail) on one row and a *dismissed* flag on another, then asserts `paints(…dashboard:row-flag:{flagged}:icons/flag.svg)` and `!paints(…:{plain}:…)`. The negative half genuinely pins `status='open'`: if the SQL filter dropped, the dismissed row's div would build and register debug bounds, failing the assert; if `render_td` dropped the icon, the positive half fails. Verified live: `test ui::tests::dashboard::table::flagged_row_shows_icon ... ok` (443 passed in binary); `selectors_follow_the_page_thing_id_pattern ... ok` (the `{}` second-literal trick passes `selector_ok`); `factory gate --item 2 --task 5` → GATE: PASS.

## Packet conformance
- Both shared SELECTs carry the two correlated columns after `t.category_locked`; `tx_row` reads cols 11/12; its only two call sites are the two updated queries (rg views.rs:352,443). `count_transactions_filtered` and ORDER BY/LIMIT untouched.
- `list_transactions` passes `false`/`None` with the directed comment (import.rs:1028-1031).
- `render_td`: flag icon painted before text in the same `h_flex().gap_1().items_center()` as the link glyph; paired+flagged rows get both; hidden/income `text_color` still wraps the whole cell. Icon-only wrapper div with `id`, `debug_selector`, `tooltip` (fallback `"Flagged"`), exactly as specced; `IconName::Flag` and `Tooltip::element` match existing repo usage (sidebar.rs:167, queue.rs:816).
- Docs sentence appended to the Flags. paragraph. No DEPENDS/DbWorker/menu changes; diff confined to the six packet files.

## Findings
- [nit] `crates/financi/src/ui/tests/dashboard/table.rs:686`: the seeded tooltip detail (`3.4× the usual $42.10`) is never asserted, so a wrong tooltip text (or a broken fallback) would pass. AC8 only requires the icon, so not blocking; a follow-up could hover the icon and assert the tooltip text.
