## Goal
37 suite-wide failures are NOT 017's doing: the demo fixtures (2026-09-01..10-15) fell out of the default `DateRange::default()` = `Preset(Last3Months)` window when it started Oct 1 on Dec 1, so every test using the import helpers times out on `wait_until(cx, "import", ... row_count == 67)` (`ui/tests/mod.rs:1242`, plus inline sites in `rules.rs:27`, `queue.rs:70`, `categories/tree.rs:148`, `imports/undo.rs:29,91`). Per the project lesson ("Views and seeded tests must not read the wall clock directly"), make `DashboardState::today()` pinable and pin it in the shared UI test helpers. Verified 2026-12-03: with the uncommitted 017 AC4 WIP in the tree, the ONLY failing tests are this rot (37 failed / 365 passed, all `timed out waiting for: import`), so after this task `factory gate` must be green.

## Read first (only these; use the line ranges)
- `crates/financi/src/ui/dashboard/state.rs:635-641` — `today()`, the only filter clock (load.rs:166,179 and actions.rs:64,129 all route through it).
- `crates/financi-db/src/settings.rs:56-66` — default `Last3Months` (do NOT change).
- `crates/financi-core/src/dates.rs:63-84` — `preset_range` (do NOT change).
- `crates/financi/src/ui/tests/mod.rs:100-165` — the shell-opening helpers and `wait_until`; `:1242` — the 67-row wait.
- `crates/financi/src/ui/tests/dashboard/date_range.rs:70-150` — tests reading `DashboardState::today()` directly and seeding rows with it: their reads must happen after the pin.

## Do
- In `state.rs`: add a process-wide debug-only pin — `#[cfg(debug_assertions)] static TODAY_PIN: AtomicI32` (0 = unset, else `num_days_from_ce()`) — and `#[cfg(debug_assertions)] pub(in crate::ui) fn pin_today(day: NaiveDate)`; `today()` returns the pinned date when set, else the clock. Zero release-build behavior change.
- In `crates/financi/src/ui/tests/mod.rs`: add `PINNED_TODAY` = 2026-10-15 (inside the demo fixtures; Last3Months = Aug 1 .. Oct 31 covers every fixture row) and call `pin_today(PINNED_TODAY)` first thing in every shell-creating test helper (`open_shell`, `open_shell_with_conn`, and any sibling). Idempotent — safe to call repeatedly.
- Any test that reads `DashboardState::today()` or seeds dates BEFORE opening a shell (at least `date_range.rs:78` and `:145` — check their order) calls `pin_today(PINNED_TODAY)` first, so seed dates and filters agree on the pinned clock.
- Test: one debug-only `#[gpui::test]` opening a shell and asserting `DashboardState::today() == PINNED_TODAY` and that the default filter's range covers 2026-09-01.
- Run the full suite: all 37 rot failures must pass. Do not change production date logic beyond `today()`, do not touch fixtures/`expected.json`, and do not weaken the 67-row waits.

## Verify
- `factory gate` — green is the whole point of this task.

## Constraints
- ~50 changed lines plus mechanical pin calls.
- The worktree holds the uncommitted 017 AC4 WIP (ui/catalog.rs, ui/mod.rs, ui/page.rs, ui/queue.rs, ui/tests/queue.rs, ui/tests/reloads.rs). Leave it untouched; stage only your own files when committing (`git add <paths>`, never `-A`). If — and only if — a remaining failure after the pin is inside those WIP tests (`categorize_reloads_only_the_queue_and_counts`, the rewritten categorize tests in ui/tests/queue.rs), make the minimal fix to get green; deeper polish is T5's.
