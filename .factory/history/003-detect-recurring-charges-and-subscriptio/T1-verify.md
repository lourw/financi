Verdict: PASS

## AC check
- AC1: ✅ migration 0008_recurring.sql adds recurring_series (id, merchant UNIQUE, cadence_days, amount_cents, first_seen, last_seen, status CHECK auto/confirmed/ignored) and recurring_members (series_id, transaction_id, PK both); registered in MIGRATIONS (lib.rs:184). SCHEMA_VERSION derives from MIGRATIONS.len(), so nothing is hard-pinned. 0001..0007 untouched.
- AC2: ✅ recurring/tests.rs covers monthly, yearly, weekly, jittered (24/36-day gaps at the inclusive ±20 % boundary), price change (exactly −15 % from median stays one series, asserts count == 1), irregular merchant + income not a series, and rerun keeps 'confirmed' status. Tests are behavior-sensitive, not tautological. Focused tests PASS; full gate (fmt/clippy/test) PASS.

## Findings
- [nit] crates/financi-db/src/recurring.rs:27 — quarterly (91-day) cadence is in CADENCES but has no test; the packet's Verify list omitted it, so AC2's quarterly branch is proven only by inspection (band computes to 73..109 days, correct).
- [nit] constraint "~150 changed lines" exceeded: ~421 added (recurring.rs 211, tests.rs 186, migration 21, lib.rs 3). Much is doc comments and the explicitly requested tests, but it is ~3x the budget.
- [nit] crates/financi-db/src/recurring.rs:169 — the ±15 % amount check is applied only to the longest chain; a single extreme outlier amount disqualifies the whole merchant even if a valid sub-chain exists. Matches the packet's chain-based wording, noted for future tuning.

No blocking findings: merchant cleaning reuses financi_core::parse::merchant (same as categorize queue), hidden=0 and amount<0 filters match schema, upsert preserves non-auto status via CASE, members rebuilt per detected series, median never called on an empty slice (short-circuit at recurring.rs:168).
