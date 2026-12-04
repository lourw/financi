Status: done — gate PASS (format, lint, test).

## What T4 did
Pinned the UI test clock so date-relative demo fixtures stop rotting when the wall clock moves:

- `crates/financi/src/ui/dashboard/state.rs`: `TODAY_PIN` static + `DashboardState::pin_today` (`#[cfg(all(debug_assertions, test))]` — the extra `test` is required: clippy `-D warnings` flags it dead_code in the non-test bin build otherwise); `today()` returns the pin when set, else the real local date.
- `crates/financi/src/ui/dashboard/mod.rs`: re-export of `pin_today` in its own import group so the sort never moves it.
- `crates/financi/src/ui/tests/mod.rs`: `PINNED_TODAY = 2026-11-15` and `pin_clock()` called from all four shell helpers (`open_shell`, `open_shell_at`, `open_shell_on_file`, `open_shell_with_conn`), so every UI test opens with the pinned filter clock.
- New regression test `the_pinned_test_clock_covers_the_demo_fixtures` (`ui/tests/dashboard/date_range.rs`): asserts a fresh shell reports `PINNED_TODAY` and that the default Last3Months range seen from the pin covers the whole demo-fixture window (2026-09-01..11-06) plus the hand-written seeds (through 11-08). This is the tripwire if the pin or fixtures ever drift apart.

## Deviation from the packet
The packet said pin to 2026-10-15, but the fixtures actually span 2026-09-01..11-06 and the hand-written seeds land 2026-11-01..08; Last3Months from 10-15 would exclude all November data and broke 75 tests. 2026-11-15 covers everything (failures went 75 → 0). The pin test above locks the invariant so the choice is now checked, not tribal.

## Also fixed while getting green
- Race in `a_scrolled_queue_row_keeps_its_picker_and_can_categorize` (queue.rs): the test visited the Rules page before the categorize write landed, so the catch-up flush raced the picker. Both categorizes now wait on `snap.uses` — patched synchronously inside `Catalog::categorized()`, the same step that dirties the other pages — before the Rules visit. The second categorize captures `uses_before` and waits for the count to grow.
- rustfmt canonicalization through the 017 AC4 WIP tests (queue.rs, reloads.rs): method-chain packing, split-assert arg packing, one let-else brace. No behavior changes.
- `debug_frame_budgets` failed once (Rules page median 250ms vs 160ms) under concurrent-build load; passed focused and on the final gate run. Load flake, not a regression from this change (the pin cannot change the Rules page's row count).

## Follow-ups (not done here)
- If the spec wants the pin at exactly 2026-10-15, the fixtures/seeds must move instead; today the pin test encodes 2026-11-15.
- 017 AC4 WIP design gap: if a page switch races a categorize write, the switched-to page's deferred sections can stay stale until the next switch (the dirty flag is consumed by the visit that ran before the snapshot patched). Deeper polish is T5's.
