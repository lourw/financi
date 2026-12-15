Verdict: PASS

## AC check
- AC3: ✅ `builtin_flag_enabled`/`set_builtin_flag_enabled` at flags.rs:52-66 (key `flags.{kind}.enabled`, absent-or-not-"0" = on, unknown kinds → `DbError::InvalidFlagRule`); `detect_kinds` gates all three kinds on `Thresholds.{large,new_merchant,fx_fee}_on`, and both entry points — import (`detect_flags`) and backfill (`detect_all_flags`) — pass `thresholds()` into it. `builtin_defaults_on` proves default-on, non-"0" reads as on, round-trip, and unknown-kind refusal; `switched_off_builtin_creates_no_flags` proves off→no flags on import, on→flags again, and existing flag survives re-detect with kind off (count stays 1, so no delete and no dupe). Gate PASS (fmt, clippy, full test); focused run executed both new tests by name (275 passed, 0 filtered out).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi-db/src/flags.rs:149`: the backfill path (`detect_all_flags`) shares the gated `detect_kinds`, so behavior follows the tested import path, but no test turns a kind off and then runs the backfill specifically. Packet's Verify named only the import-path test, so not blocking.

Notes: production diff ~44 changed lines (≤60; the rest is the packet-required test file). `builtin_flag_enabled` accepts unknown kind strings without erroring (returns on) — spec only mandates refusal in the setter; no production caller passes unknown kinds. No leftover debug code, no scope creep.
