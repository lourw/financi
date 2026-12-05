Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/migrations/0008_recurring.sql`: new migration (next free number) creating `recurring_series` (id, merchant UNIQUE, cadence_days, amount_cents, first_seen, last_seen, status CHECK IN ('auto','confirmed','ignored')) and `recurring_members` (series_id, transaction_id, composite PRIMARY KEY, both FKs ON DELETE CASCADE).
- `crates/financi-db/src/lib.rs`: registered migration 0008 in `MIGRATIONS`; added `pub mod recurring;` with `pub use` of `detect_recurring` and `RecurringSeries`.
- `crates/financi-db/src/recurring.rs`: `detect_recurring(conn)` — loads expense rows (`amount_cents < 0`, `hidden = 0`), groups by cleaned merchant (`financi_core::parse::merchant`, empty skipped), sorts by (date, id); per cadence 7/30/91/365 builds the longest greedy chain with gaps within ±20 % (inclusive), requires ≥ 3 occurrences and all amounts within ±15 % of the chain median (signed-cents absolute comparison, so a single price step stays in one series); upserts by merchant keeping a non-'auto' `status`, rebuilds members, all writes in one `unchecked_transaction`; returns the stored rows of detected merchants sorted by merchant.
- `crates/financi-db/src/recurring/tests.rs`: test module (sibling file per convention).
## Tests
- `detects_monthly_series`: 5 first-of-month rows → cadence 30, median amount, first/last seen, status 'auto', 5 members.
- `detects_yearly_series`: 365/366-day gaps → cadence 365, 3 members.
- `detects_weekly_series`: 4 weekly rows → cadence 7, 4 members (also exercises merchant cleaning: "COFFEE SHOP  VANCOUVER" → "COFFEE SHOP").
- `jittered_dates_still_match`: gaps 24/36/25/36 (inclusive ±20 % bounds) → one 5-member monthly series.
- `price_change_stays_in_one_series`: 3×10.00 then 2×11.50 (exactly 15 % off median) → still one series, 5 members, table holds exactly one row.
- `irregular_merchant_is_not_a_series`: scattered dates yield nothing; positive-amount (income) rows never form a series.
- `rerun_keeps_non_auto_status`: status set to 'confirmed', re-detect with a new row → status kept, last_seen and members updated.
All via `factory test crates/financi-db/src/recurring/tests.rs` (7 pass), then `factory gate --item 3 --task 1` PASS.
## Follow-ups
- Merchants that stop forming a series keep their old `recurring_series` row and members; pruning/stale handling was not specified — left to the UI task.
- If several cadences tie on occurrence count the shorter cadence wins (packet didn't dictate); documented in `best_series`.
- Amount check applies to the final chain only (median of the chain); a merchant whose chain mixes two very different price tiers is rejected wholesale rather than split — matches "irregular merchants are not series".
- `factory fmt` does not exist in this factory build (gate format failed, `cargo fmt` not permitted); applied the two rustfmt hunks from the gate log by hand. Worth noting for the skill/aliases.
