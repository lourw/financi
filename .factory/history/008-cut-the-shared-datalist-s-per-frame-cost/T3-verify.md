Verdict: PASS

## AC check
- AC4: ✅ `perf_datalist_scrolls_100k` (perf.rs:336, ignored) opens a `PerfListHost`
  (4 text cols + actions, 100 000 rows via `DataListCache`), wheels 12× -400 px,
  `report(.., FRAME)` asserts median < 16 ms (report at perf.rs:51-59 is a real
  median assert, not a print). `debug_frame_budgets` gains the 10 000-row wheel
  segment at `FRAME * 10` (perf.rs:424-431). `#[ignore]` text is identical to the
  template on `perf_rules_page_scrolls_at_1000`. `DataListCache::get_or_build`
  (widgets.rs:383) is the real fingerprinted cache, so the timed span measures
  per-frame list cost only; a rebuild-all-rows regression would blow the budget
  and fail the test (not tautological).

## Verification run
- `factory test crates/financi/src/ui/tests/perf.rs` → PASS (25s)
- `factory gate --item 8 --task 3` → PASS (format, lint, test)
- Could not re-run the ignored 100k test in release myself: `factory test`
  (scripts/test-focused.sh) has no `--ignored`/`--release` path and direct
  runner calls are disallowed. It compiles (gate builds all tests) and its
  assertion logic is the same `report` the passing debug segment uses.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/tests/perf.rs:325`: the wheel aims hardcoded
  (700,700) and nothing asserts the list actually scrolled (e.g. a `paints`
  check on a post-scroll row selector); if the event ever missed the list the
  test would silently measure static repaints. Copied from the existing
  `perf_rules_page_scrolls_at_1000` template and the host is `size_full`, so
  low risk — optional hardening only.
- [nit] +112/-1 vs the packet's ~80-line estimate (doc comments account for
  much of it); still tests-only per the constraint.
