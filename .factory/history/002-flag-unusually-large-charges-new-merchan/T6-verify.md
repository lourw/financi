Verdict: PASS

## AC check
- AC9: ✅ `threshold_change_applies_to_next_import` (ui/tests/flags.rs). Section exists
  (chevron row `flags:thresholds` over an InlineForm: 120px Large-multiple input, flex
  Fee-keywords input, Save — matches the ui-conventions text updated in the same commit).
  Save writes settings: test asserts `flags.large_multiple`="10" and
  `flags.fee_keywords`="late fee" read straight from the DB. Future-imports-only:
  `detect_flags` calls `thresholds()` per run (financi-db/src/flags.rs:50-66,89) and
  `save_thresholds` (ui/flags.rs:249) only writes the two rows. The fx assertion is
  discriminating: default keywords include "interest", so if settings were not read,
  "INTEREST CHARGE" would flag and fx would be 2, failing the test. Focused run PASS
  (38s, full lib binary incl. the new test); `factory gate --item 2 --task 6` PASS
  (fmt, clippy, tests).

## Findings
- [nit] `crates/financi/src/ui/tests/flags.rs:319`: the `large == 1` assertion does not
  discriminate the multiple setting. Scenario: the new $70 COFFEE row's prior-merchant
  pool is {10,20,30,70} → median 2500¢ → 7000/2500 = 2.8, under the *default* 3.0 too,
  so it would not flag even if the multiple were never read. AC9 still holds via the
  fx-keyword and db_setting assertions. Fix: drop the seeded $70 row from the pool
  (or seed one fewer COFFEE row) so the default would flag it.
- [nit] `crates/financi/src/ui/tests/flags.rs:275`: the no-rerun count assertion is
  weak — a hypothetical rerun at save time would add nothing anyway (ON CONFLICT DO
  NOTHING, no fee keywords in the seeded COFFEE descriptions). Code inspection of
  save_thresholds confirms no detect call.
- [nit] Scope: ~187 non-test changed lines vs the packet's ~90 (flags.rs +177/-7);
  no feature creep — heavy doc comments and the read-on-first-open machinery.

No blocking issues: validation rejects non-positive/non-finite multiples with a toast,
failed seed reads retry on reopen, no leftover debug code (debug_selectors are the
house test-hook pattern).
