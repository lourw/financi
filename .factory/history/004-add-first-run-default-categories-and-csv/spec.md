## Problem
Two parts. (1) Categorizing a large history by hand is slow; a curated starter pack of
rules for common Canadian merchants (e.g. `LOBLAWS` → Groceries, `PRESTO` → Transit) would
categorize many rows at once. User decision (2026-11-28): not first-run only — a
load-on-demand command that works on the user's existing database, mapping onto their
categories by name. (2) There's no way to get the rows the dashboard shows out as a file.
(Old tasks 9.1–9.3, reworked.)

## Acceptance criteria
- **AC1**: a curated data file in `financi-db` (about 15 parent categories with subcategories and about 150 substring rules for common Canadian merchants) is parsed into a `StarterPack`; `plan_starter_pack(conn) -> StarterPlan` maps each pack category onto an existing category by case-insensitive name (parent › child), lists the categories that would be created, skips rules whose pattern already exists, and counts how many currently uncategorized transactions the new rules would categorize
- **AC2**: `apply_starter_pack(conn, plan, create_missing: bool)` adds the planned rules in one transaction (creating missing categories only when `create_missing`; rules targeting a missing category are skipped otherwise), re-applies rules once, and never changes locked rows or existing rules; applying twice adds nothing the second time
- **AC3**: *File ▸ Load starter rules…* and a button on the Categories page open a confirm dialog showing "N rules · M new categories · categorizes K transactions", with a "Create missing categories" checkbox (on by default); confirming applies and toasts "Added N rules · categorized K transactions"
- **AC4**: `export_filtered_csv(conn, filter, narrow, table_filter, path)` writes the rows the dashboard table shows, in the same order as `list_transactions_filtered`, as UTF-8 CSV with Date, Account, Merchant, Category, Subcategory, Amount (signed, `1234.56`), Description; commas and quotes are quoted; hidden rows only with Show hidden; written atomically (temp file + rename)
- **AC5**: *File > Export table as CSV…* and a Lucide `download` icon button (tooltip "Export these rows as CSV") at the right of the transactions panel's title write the shown rows to the chosen path (save dialog defaulting to `financi-<from>-<to>.csv`; tests use a hook instead of the dialog) and show a toast with the row count

## Out of scope
- Editing the starter pack from the UI; other export formats; first-run auto-loading

## Assumptions
- The pack's merchant patterns are written from general knowledge of Canadian merchants (grocers, transit, telecom, utilities, gas, pharmacies, streaming); they're synthetic data, no real bank data.
