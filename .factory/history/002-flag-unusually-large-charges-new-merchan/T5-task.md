## Goal
AC8: a dashboard table row with an **open** flag shows a small Lucide `flag` icon before its merchant text, its tooltip the flag's reason. Nothing else moves: no new query, no new page, no menu change.
(Refs verified at the branch tip `344c2e3` = `18a0a9a` + T1–T4. `crates/financi-db/src/views.rs` and `crates/financi/src/ui/dashboard/table.rs` are byte-identical at both, so the ranges hold either way; `financi-db/src/flags.rs` and `ui/flags.rs` exist only past the item base — they are T1–T4 code.)
## Read first (only these; use the line ranges)
- `crates/financi-db/src/import.rs:966-989`: `TransactionRow` — its doc paragraph and the `transfer_pair_id` / `category_locked` fields (982-988) are the style for the new ones.
- `crates/financi-db/src/import.rs:991-1024`: `list_transactions`, the other place that builds a `TransactionRow` literal (the closure at 1009-1021) — it has to compile too.
- `crates/financi-db/src/views.rs:296-368`: `list_transactions_page` — the `SELECT` column list (311-313, ending `t.category_locked`) and the shared `tx_row` mapper both table queries go through (351-368, `r.get(0..=10)`). Since `c50d069` the row mapping is one function, not an inline closure.
- `crates/financi-db/src/views.rs:408-432`: `list_category_transactions` — its `prepare` (417-428) repeats the **same** column list and maps through the same `tx_row`, so its SELECT must grow identically or `tx_row` reads columns that are not there at runtime.
- `crates/financi/src/ui/dashboard/table.rs:365-434`: `render_td`; 415-433 is the 4.2 paired-row link glyph on the Description cell (`col_ix == 2`) — the exact shape to copy. `:116-176` for the delegate's fields, `:437-473` for `set_rows` / `append_rows` / `row_cells` (the 3.85 pre-formatted cells — the flag needs nothing there: it is a bool on the row, not text).
- `crates/financi/src/ui/categories/pickers.rs:77-105`: the `.id(…)` + `.tooltip(|window, cx| Tooltip::element(…).build(window, cx))` idiom. `Tooltip` already reaches `table.rs` through `use super::*` (as in `dashboard/panels/chart.rs:914`).
- `crates/financi/src/ui/tests/flags.rs:7-53`: `seed_flags` — account + import + `seed_txn` rows + direct `INSERT INTO flags`; the style for the new test's seed.
- `docs/ui-conventions.md:546-556`: the **Flags.** paragraph, to extend.
## Do
- `TransactionRow` (`import.rs:972-989`): add `has_open_flag: bool` and `flag_detail: Option<String>`, each doc'd as v1.2 AC8 (the row's flag icon, and the reason its tooltip shows) in the `transfer_pair_id` style.
- `views.rs`: append two correlated columns after `t.category_locked` in **both** shared SELECTs — `list_transactions_page` (311-313) and `list_category_transactions` (418-420):
  - `EXISTS(SELECT 1 FROM flags f WHERE f.transaction_id = t.id AND f.status = 'open')` → column 11
  - `(SELECT f.detail FROM flags f WHERE f.transaction_id = t.id AND f.status = 'open' ORDER BY f.id LIMIT 1)` → column 12

  and read them in `tx_row` (355-366). `flags`' `UNIQUE (transaction_id, kind)` index (`migrations/0001_init.sql:86-95`) covers the probe, so the page query keeps its paging plan. Leave `count_transactions_filtered` (377) and the `ORDER BY` / `LIMIT` building (320-341) alone.
- `import.rs:1009-1021` (`list_transactions`): pass `false` / `None` for the two fields with a one-line comment that only the dashboard table's queries populate them.
- `render_td` (`table.rs:415-433`): when `col_ix == 2 && row.has_open_flag`, paint `IconName::Flag` before the text in the same `h_flex().gap_1().items_center()` as the existing link glyph, so a paired **and** flagged row shows both glyphs and keeps the hidden/income `color` handling. Wrap only the icon in a `div().id(SharedString::from(format!("flag-{txn}")))` carrying `.debug_selector(|| format!("dashboard:row-flag:{txn}:{}", "icons/flag.svg"))` and `.tooltip(…)` whose text is `flag_detail` (fallback `"Flagged"` — `flags.detail` is nullable).
- `docs/ui-conventions.md`: one sentence at the end of the **Flags.** paragraph — a dashboard row with an open flag carries a small Lucide `flag` left of its description, tooltip = the flag's reason.
## Verify
- `flagged_row_shows_icon` in `crates/financi/src/ui/tests/dashboard/table.rs` (append at the end; every helper arrives with `use super::*`). Local seed: one account + import + two rows dated `2026-11-05` (the clock is pinned to 2026-11-15, `ui/tests/mod.rs:79`, so both land in the default range), an `open` flag with a `detail` on one and a **dismissed** flag on the other (direct `INSERT INTO flags`, `ui/tests/flags.rs:41-46` style). Then: `wait_until` both rows are in `table_rows(&shell, cx)` and read their ids from there, `draw_frame(cx, handle)`, and assert `paints(cx, handle, leaked(format!("dashboard:row-flag:{flagged}:icons/flag.svg")))` and `!paints(cx, handle, leaked(format!("dashboard:row-flag:{plain}:icons/flag.svg")))` — the negative half is what pins `status = 'open'`.
- `crates/financi/src/ui/tests/dashboard/row_menu.rs:9-23` builds a `TransactionRow` literal; grow it (any values) so the test bin compiles.
- Full gate (`factory gate`).
## Constraints
- ~70 changed lines.
- One query: the flag rides the row query the table already runs. No `DbWorker` call, no snapshot mirror, and no `Domain::Flags` in the dashboard's `DEPENDS` (`dashboard/state.rs:621-625`) — a flag dismissed on the Flags page legitimately keeps its icon until the table's next load.
- Out of scope: the row context menu (`row_menu_items`, 41-54), the Flags page and sidebar pill (T4), column widths (the Description column is flex; the 4.2 link glyph set that precedent), `count_transactions_filtered`.
- New `.debug_selector` literals are validated by the walk at `ui/tests/mod.rs:440-479` against `page:thing[:id]` with the namespaces listed at `:487-505`; `dashboard` is already registered, so nothing to add there.
## Assumptions
- DECIDED: the reason text rides the same row query as `flag_detail` instead of mirroring T4's `Snapshot.flags` — the dashboard does not reload on `Domain::Flags`, so icon and tooltip must come from one load, and `TransactionRow` already carries the menu-driving `hidden` / `transfer_pair_id` / `category_locked`.
- DECIDED: the icon goes in the Description cell (`col_ix == 2`) left of the text — the table has no Merchant column, the description is the exported merchant text, and that is where 4.2's link glyph already lives.
- DECIDED: tooltip falls back to `"Flagged"` when `detail` is `NULL`; AC8 only requires the icon.
