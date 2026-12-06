Verdict: PASS

## AC check
- AC1: ✅ `monthly_review_totals_changes_merchants_and_top_expenses` pins spend/income/net (31500/100000/68500), avg6=30000 (window size pinned: a 5- or 7-month trailing window yields a different avg), spend_vs_avg, and per-category change amounts and %; `..._keeps_biggest_changes_...` pins the 5-cap and the empty-month zeroes. Transfer and hidden rows proven excluded. LIMIT 10 on top_expenses is only exercised below the cap (≤7 rows seeded) — ordering/exclusions tested, the cap itself is not.
- AC2: ✅ `year_review_grid_merchants_and_previous_year` pins the 12-month grid, parent row (Food 35000) with child (Groceries 30000) immediately following, Income row per-month values, Spend/Net year totals, top-20-of-22 merchants with total+count (M02 dropped, MARKET first with count 2), and identical previous-year totals for Δ.

Cross-checked against views.rs: `?1` is indeed FilterSql's first arg (window `from`), defaults exclude transfers/hidden, month_grid zero-fills every month in a ≤1200-month range so `mi`/avg indexing is exact, and pseudo rows (id None) can't collide with real categories (id Some). `factory test` and `factory gate --item 24 --task 1` both pass.

## Findings
- [nit] `crates/financi-db/src/reports.rs:128`: `category_changes` keeps every grid row with an id, including children alongside their parents, so a parent and its only child can occupy two of the five slots with identical changes. Scenario: Food{Groceries} spiking shows "Food +X" and "Groceries +X" together. AC1 doesn't fix granularity; tests seed parents only, so no test covers this. Fix: consider filtering to parent-level rows (or document the choice).
- [nit] `crates/financi-db/src/reports.rs:186`: no test seeds >10 expense rows, so the top-10 LIMIT is unproven (the merchant LIMIT 20 and 5-change caps are proven). Fix: add >10 expenses to a fixture and assert len 10.
- [nit] `crates/financi-db/src/reports.rs:170`: NOT EXISTS excludes only `transfer` prior rows, so a merchant first seen on an income row (e.g. PAYROLL refund) is never "new"; outer query excludes income. Defensible, but asymmetric and untested.
- [nit] Packet constraint "~150 changed lines" vs ~512 (280 impl + 228 tests + 4 lib.rs). Tests are AC-mandated and impl size is reasonable, but the estimate was badly off.

No leftover debug code; `BadMonth` variant wired and used; no scope creep beyond the packet (no UI touched).
