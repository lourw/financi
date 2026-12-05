## Goal
One-time backfill over the last 90 days: large and FX/fee only, never new-merchant.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/flags.rs` (T1)
- `crates/financi-db/src/lib.rs:232-262`: `migrate` / open path (run backfill after migrate, once)
## Do
- `detect_all_flags(conn)`: if setting `flags.backfilled` unset, run large + fx_fee detection over rows dated within 90 days of the newest transaction, then set it.
## Verify
- Tests: `backfill_runs_once`, `backfill_skips_new_merchant`, `backfill_limited_to_90_days`.
## Constraints
- ~70 changed lines.
