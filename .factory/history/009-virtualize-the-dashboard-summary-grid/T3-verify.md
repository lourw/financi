Verdict: PASS

## AC check
- AC3: ✅ `perf_summary_scrolls_twenty_years` (perf.rs:501) is `#[ignore]`d, wheels
  8× vertical on `panel:summary` + 8× horizontal on `summary:months-0` (alternating
  signs, so no wheel measures a parked no-op), and `report(..., FRAME)` asserts the
  median (report() at perf.rs:51-59 fails if median ≥ budget). Selector aiming matches
  the proven pattern in summary_scroll.rs; `bounds` panics if a selector stops painting,
  and the `months >= 239` guard stops the test silently degrading to an empty grid.
  `debug_frame_budgets` (perf.rs:569-582) adds a 1-year scroll, one wheel per
  direction/axis, `report("debug frame, summary scroll", FRAME * 10)`. Not tautological:
  breaking the windowing re-inflates the timed `draw_frame` and the median assert fires.
- Packet Verify: `factory test crates/financi/src/ui/tests/perf.rs` PASS (26s);
  `factory gate --item 9 --task 3` PASS (format, lint, test).
- The single ignored 20-year release run could NOT be executed in this slot either:
  cargo is outside the verifier's permitted commands (same limit the builder hit and
  handed forward). Budget-holding rests on T1/T2 windowing plus the green ×10 debug
  net; a human with the release toolchain should run it once before landing.

## Findings
- [nit] commit e1aad770: message `perf(dashboard): T3 Add Summary scroll perf tests`
  deviates from the instructed `test(dashboard): summary scroll frame budgets`, and
  `perf` is not in CLAUDE.md's commit-type set. Squash will fold it; fix on amend.
- [nit] perf.rs:569-582: on the 1-year seed the ×10 net would still pass if a wheel
  were a no-op (e.g. grid shorter than panel); acceptable as a CI net since the
  ignored test carries the real assertion.

Scope: diff touches only perf.rs (+79/-8, ~70 allowed); no debug leftovers; docs
updated to drop the stale "de-virtualized" wording.
