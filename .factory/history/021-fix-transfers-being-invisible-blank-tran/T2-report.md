Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/catalog.rs`: added `transfers: Vec<TransferPair>` to the `Snapshot`; `load_sections` fetches `list_transfers` alongside `list_transfer_reviews` on the `S_TRANSFERS` domain, and the two apply sites copy it into `self.snap` next to reviews.
- `crates/financi/src/ui/mod.rs`: import `TransferPair` and `list_transfers` from `financi_db`.
- `crates/financi/src/ui/transfers.rs`: page carries `transfers: Vec<TransferPair>` (populated in `apply` from the snapshot) with its own `pairs_scroll` handle; `render` now shows reviews-then-transfers — the empty state ("No transfers yet.") only when both are empty; the review rendering is extracted verbatim into `reviews_section` (unchanged behaviour) and a new `pairs_section` renders the "Transfers" `DataList` (Date, From → To, Amount, Kind) with a hover-revealed `row_action_button` (IconName::X, tooltip "Unpair") on each pair, wired to the existing `unpair_row`/`unpair_transaction`.
- `docs/ui-conventions.md` → *Transfers*: documents reviews-first then the Transfers list, columns, Unpair action, pill counting only reviews, and the "No transfers yet." empty state.
## Tests
- `transfers_page_lists_paired_transfers_without_reviews` in `crates/financi/src/ui/tests/transfers.rs`: seeded paired between-accounts transfer + card-payment pair with no open reviews; asserts both pairs paint, the list paints, the empty state is gone, and the review list stayed empty.
- `unpair_from_transfers_page` in `crates/financi/src/ui/tests/transfers.rs`: hovers a pair row, clicks Unpair, asserts the "Unpaired transaction." toast, the row leaves the list, and with both sections empty the empty state paints.
## Follow-ups
- AC5's *Categories* doc update is in T3's packet ("Update docs/ui-conventions.md *Categories*") — T2 only owns *Transfers*.
- transfers.rs churn is ~360/119 vs the ~150 budget; the bulk is the pure move of the existing review list into `reviews_section` plus the two AC-mandated regression tests and seed helper.
- The dashboard-table half of AC1 (filtering to the Transfers category) is T3's `selecting_transfers_filters_table_without_include_transfers` test.
