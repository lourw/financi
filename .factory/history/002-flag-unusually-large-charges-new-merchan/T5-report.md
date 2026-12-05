Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/import.rs`: `TransactionRow` gains `has_open_flag: bool` and `flag_detail: Option<String>` (each doc'd as AC8 in the `transfer_pair_id` style); `list_transactions`' literal passes `false` / `None` with a one-line comment that only the dashboard table's queries populate them.
- `crates/financi-db/src/views.rs`: appended the two correlated flag columns (EXISTS open flag → col 11, first open flag's `detail` ORDER BY id → col 12) to both shared SELECTs (`list_transactions_page`, `list_category_transactions`) and read them in `tx_row`; grew its doc from "eleven" to "thirteen columns". `count_transactions_filtered` and the ORDER BY / LIMIT building untouched; the `flags UNIQUE (transaction_id, kind)` index covers the probe.
- `crates/financi/src/ui/dashboard/table.rs`: `render_td`'s `col_ix == 2` branch now fires on paired **or** flagged; a flagged row paints `IconName::Flag` before the text in the same `h_flex().gap_1().items_center()` as the 4.2 link glyph (so a paired+flagged row shows both) with the hidden/income `color` still carried through. Only the icon is wrapped in `div().id("flag-{txn}")` carrying `.debug_selector(|| "dashboard:row-flag:{txn}:icons/flag.svg")` and a `.tooltip` whose text is `flag_detail` (fallback `"Flagged"`).
- `docs/ui-conventions.md`: extended the **Flags.** paragraph with the dashboard flag-icon convention.
## Tests
- `flagged_row_shows_icon` in `crates/financi/src/ui/tests/dashboard/table.rs`: seeds one account + import + two rows dated `2026-11-05` (in the default range, clock pinned to 2026-11-15), an `open` flag with a `detail` on one and a `dismissed` flag on the other (direct `INSERT INTO flags`); waits for both rows, `draw_frame`s, then asserts the open-flagged row paints `dashboard:row-flag:{flagged}:icons/flag.svg` and the dismissed-only row does not — the negative half pins `status = 'open'`.
- Grew the `browse_row` literal in `crates/financi/src/ui/tests/dashboard/row_menu.rs` with the two new fields so the test bin compiles.
## Follow-ups
- none: stayed within the packet's scope (no context-menu, column-width, Flags-page or `Domain::Flags` change; the flag rides the row query the table already runs, no new `DbWorker` call or snapshot mirror).
- `factory fmt` is not a subcommand in this factory build; applied the exact `cargo fmt` wraps the format check reported (long `seed_txn`/`paints` calls split, `flag_detail` chain collapsed) and re-ran the gate to green.
