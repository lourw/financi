Verdict: PASS

## AC check
- AC4: ✅ `lists_series_with_signals` (next_expected = last+cadence, yearly = last×365/cadence, status), `price_up_signal` (+8% true, exactly +5% false, decrease false), `stopped_signal` (exactly 1.5 cadences past last → false, +1 day → true), `ignored_excluded_unless_requested` (both modes). All use a fixed `today`; none tautological — expected values are computed independently of the implementation and would fail on formula reorder, sign flip, or boundary drift. `factory test crates/financi-db/src/recurring/tests.rs` PASS; `factory gate --item 3 --task 3` PASS (fmt, clippy, tests).

Packet conformance: `RecurringRow` has all 10 specified fields and is exported from lib.rs; next/yearly/price_up/stopped match the packet formulas exactly (stopped: (today−last)×2 > cadence×3 ⇔ today > next + 0.5×cadence, strict, integer math); ignored excluded via `WHERE ?1 OR status <> 'ignored'`; corrupt last_seen and empty-member series skipped. Scope limited to recurring.rs, its tests, and the export line — no creep. No debug leftovers.

## Findings
- [nit] `crates/financi-db/src/recurring.rs:62`: doc says "no charge for more than 1.5 cadences past the expected date" but the code (correct per packet formula) measures 1.5 cadences from the last charge, i.e. 0.5 past expected. AC4's prose is ambiguous; the packet governs, but reword to match the accurate inline comment at :253 so T4's UI copy follows the right semantics.
- [nit] `crates/financi-db/src/recurring.rs:257`: `last_amount * 365 / cadence_days` panics on cadence_days = 0. Unreachable through app code (detect_recurring only writes {7,30,91,365}) but the schema has no CHECK; the corrupt-date guard next to it suggests skipping non-positive cadences too.

Constraint "~90 changed lines": impl is +104/−4 (mostly doc comments) plus the packet-required per-signal tests; acceptable.
