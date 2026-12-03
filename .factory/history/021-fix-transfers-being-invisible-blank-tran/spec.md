## Repro
1. Import an Amex export and a Simplii chequing export covering the same months (or the dev seed), so card payments are paired / categorized `Transfers › Card Payment`.
2. Open the Transfers page.
3. Open the Categories page (or the dashboard with *Include transfers* on) where the Transfers category shows a count/total, and click the Transfers category or its Card Payment / Between accounts child.

## Expected
- The Transfers page lists the transfers: paired transfers (both legs: date, from account → to account, amount) and card payments, with open reviews (ambiguous pairings) on top, plus Unpair / Not a transfer actions.
- Selecting the Transfers category (or a child) shows its individual transactions.

## Actual
- The Transfers page is blank ("No transfer reviews yet.") because it only lists open `transfer_reviews`; resolved and auto-paired transfers appear nowhere.
- Selecting the Transfers category shows a total but no individual transfer rows.

## Suspected area
- `crates/financi/src/ui/transfers.rs:11-40`, `:215-240`: page state is only `transfer_reviews`; empty state at `:228-237`.
- `crates/financi-db/src/transfers.rs:399` (`list_transfer_reviews`) is the only listing; pairs are stored as `transactions.transfer_pair_id` (`migrations/0003_transfers.sql`), card payments get `Transfers › Card Payment` locked at import (`crates/financi-db/src/import.rs:424-445`).
- Categories page detail shows only the category's rules (`crates/financi/src/ui/categories/render.rs:596-640`), no transactions list.
- Dashboard: transfer rows are excluded by `COALESCE(c.kind,'expense') <> 'transfer'` unless `include_transfers` (`crates/financi-db/src/views.rs:183-185`); check that a table filtered to the Transfers category (`views.rs:364-370`, `TxTableFilter::category_id`) returns its rows even when *Include transfers* is off (selecting a transfer category must imply showing transfers).

## Acceptance criteria
- **AC1**: a regression test reproduces the bug and passes after the fix: with seeded paired transfers and card payments and no open reviews, the Transfers page lists them (not the empty state), and filtering the dashboard table to the Transfers category returns those rows
- **AC2**: `list_transfers(conn) -> Vec<TransferPair>` returns every paired transfer (both legs: ids, date, account names, amount) and every unpaired transfer-category row (card payments, between accounts), newest first; DB unit tests
- **AC3**: the Transfers page shows open reviews first (unchanged behaviour), then a "Transfers" `DataList` (Date, From → To, Amount, Kind) of AC2's rows with an Unpair row action for pairs (existing `unpair_transaction`); empty state only when both are empty: "No transfers yet."
- **AC4**: selecting the Transfers category or a transfer child on the dashboard (legend, summary row, stacked bar) filters the table to those rows regardless of *Include transfers*, and the Categories page detail for any category lists its transactions (Date, Merchant, Account, Amount) under its rules
- **AC5**: the sidebar Transfers pill still counts only open reviews; `docs/ui-conventions.md` → *Transfers* and *Categories* updated

## Out of scope
- Changing the pairing engine's matching rules
