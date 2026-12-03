Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/transfers.rs`: added `TransferPair` struct (`out_id`, `in_id`, `date`, `from_account`, `to_account`, `amount_cents`, `kind`) and `list_transfers(conn)`: one entry per paired transfer (self-join on `transfer_pair_id`, the negative leg owns the entry so legs read out → in) `UNION ALL` every unpaired transfer-kind row, both legs' `hidden = 0`, newest posted date first then id. Plus two unit tests. (Work started in an interrupted attempt; reviewed, verified against the packet and the schema, and kept.)
- `crates/financi-db/src/lib.rs`: export `TransferPair` and `list_transfers`.
## Tests
- `transfers::tests::list_transfers_lists_pairs_and_unpaired_rows_newest_first` in `crates/financi-db/src/transfers.rs`: regression (AC1) — seeds a card-payment pair, a between-accounts pair and a lone card-payment row, runs pairing so no reviews remain, asserts `list_transfers` returns all three entries newest-first with correct ids, account labels, amounts and kinds, and that `list_transactions_filtered` with the Transfers parent category and `include_transfers` returns all five legs (the dashboard-filter half of the bug at DB level).
- `transfers::tests::list_transfers_excludes_hidden_rows` in the same file: hiding either leg hides the pair; hiding an unpaired row hides it (AC2 "exclude hidden").
- Focused run: `factory test crates/financi-db/src/transfers.rs` → PASS (187 passed, both new tests listed ok in the log); `factory gate --item 21 --task 1` → PASS (format, lint, test).
## Follow-ups
- No `DbWorker` method added: the worker is closure-based (`call_read`/`call_keyed`), not a typed per-query API — the packet's condition doesn't apply; T2 calls `list_transfers` inside its catalog job.
- 218 changed lines vs the ~130 budget; the overage is test code AC1/AC2 ask for (seeding + exact-match assertions + the hidden-rows test). Rows under review appear in `list_transfers` until resolved (they are unpaired transfer rows); the packet didn't dictate excluding them and the doc comment states the behaviour — T2 can decide whether the page filters them out while showing the review.
