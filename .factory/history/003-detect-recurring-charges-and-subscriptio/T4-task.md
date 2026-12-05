## Goal
Verify and land the *Recurring* page. The full implementation ALREADY EXISTS as uncommitted changes in this worktree (prior attempts: implementation finished, UI tests green; they ran out of budget before the full suite and STATUS block). Do NOT restart, rewrite, or restructure anything. Finish the verification.

## Already in the worktree (uncommitted — leave as-is unless a check below fails)
- `crates/financi/src/ui/recurring.rs` (new, 537 lines): `RecurringPage` modeled on `FlagsPage`; DataList (Merchant, Cadence, Last charge, Next expected, Yearly cost), `price up`/`stopped` tags, `page_header` yearly-total summary, Ignore/Confirm optimistic ghost actions via `on_db`, row-click charges panel (rules matches-panel pattern, flex_basis children), empty state.
- `crates/financi/src/ui/tests/recurring.rs` (new): the 4 required tests `rows_and_total_match`, `tags_show`, `ignore_hides_and_survives_rerun`, `click_lists_charges`; registered in `ui/tests/mod.rs` (`mod recurring;`, PAGE_NAMESPACES, selector map).
- `crates/financi/src/ui/catalog.rs`: `Domains`/section bits widened to u16 (`ALL = 0b1_1111_1111`, `S_ALL = 0x1FF`), `Domain::Recurring = 1<<8`, `Snapshot.recurring`, `sections_for`/merge/loader branches using the `DashboardState::today()` clock seam, `fresh()` loop covers the new bit.
- `crates/financi-db/src/recurring.rs`: `set_recurring_status` added; re-exported from `lib.rs`.
- `crates/financi-db/src/seed.rs`: monthly + yearly subscription merchants; `detect_recurring` called at the end of `seed()`; test `seed_detects_the_two_subscriptions` (seed.rs, ~:845).
- Sidebar nav item under *Organize* (no pill), `Page::Recurring` + `"page-recurring"`, Shell field/match arm/construction/`set_visible`.
- `docs/ui-conventions.md`: **Recurring** paragraph (v1.3) + Recurring in the *Organize* list.

## Do (in order)
1. `cargo fmt --all` (there is no `factory fmt` in this build).
2. Focused: `factory test crates/financi/src/ui/tests/recurring.rs` and `factory test crates/financi-db/src/recurring.rs` — all pass, including the 4 test names above.
3. `factory gate` (full suite with dev-seed). This has NEVER been run against this tree — likely fallout: catalog tests the widening trips (e.g. `tests/catalog.rs` `Domains::ALL.contains(Domain::Flags)`), clippy `-D warnings` on the new code, `seed_detects_the_two_subscriptions`, the element-id pattern test. Fix only what fails; trim cargo output with `grep -E '^(error|warning|test result|failures:|---- )' -A 10 | head -120`.

## Constraints
- Fixes only: no new features, no renames, no restructuring of `recurring.rs`.
- Never delete, skip, or weaken a test to get green; the 4 UI tests + the seed test carry AC5, AC6, AC7. If a test disagrees with an AC, fix the code, not the test.
- Budget: do not read any file whole beyond what a specific failure requires; use targeted line windows.

## Verify
- `factory gate` PASS (format, lint, full test suite).
- End with the STATUS block no matter what — the last two rounds were marked failed only because they ended without one.
