## Read first (only these; use the line ranges)
- `crates/financi/src/ui/transfers.rs:1-310`
- `crates/financi/src/ui/catalog.rs` (grep `transfer_reviews`): where reviews are loaded into the snapshot
- `crates/financi/src/ui/tests/transfers.rs`: tests and seed helpers
## Do
- Load `list_transfers` alongside reviews into the Catalog snapshot (same domain); render reviews section (unchanged) then a "Transfers" `DataList` with Unpair row action (`row_action_button`, `IconName::Link` crossed or `X`, tooltip "Unpair"); empty state "No transfers yet." only when both are empty.
- UI regression test `transfers_page_lists_paired_transfers_without_reviews`; `unpair_from_transfers_page`.
- Update `docs/ui-conventions.md` *Transfers*.
## Constraints
- ~150 changed lines.
