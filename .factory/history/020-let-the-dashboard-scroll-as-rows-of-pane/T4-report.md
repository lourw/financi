Status: done
Gate: PASS (format, lint, test)
## Changed
- fast-forwarded the branch e175c21 -> 421b641 (`factory` tip)
- `f8a1ea5` (was c81de22): cherry-pick -x of `98a3584c` (test-clock pin). Conflict resolution per the decision rule:
  - `ui/dashboard/state.rs`: took the pin's `TODAY_PIN`/`pin_today`/`today()` plumbing fully (replaces tip's 73fd531 cfg(test) hard-pin to 2026-11-07).
  - `ui/tests/mod.rs`, `ui/dashboard/mod.rs`, `catalog.rs` pending-mechanism + `go_page` catch-up: pin's plumbing landed fully (auto-merge).
  - `ui/tests/dashboard/date_range.rs`: took the pin's stronger `the_pinned_test_clock_covers_the_demo_fixtures` over tip's `the_test_clock_keeps_the_default_range_over_the_fixture` (same invariant).
  - 017-only hunks dropped (their T2 machinery — `categorize_group` returning use counts — is not on this branch): the `PageEvent::Categorized` emit in `ui/queue.rs`, the `Categorized` variant (`ui/page.rs`), its match arm (`ui/mod.rs`), `Catalog::categorized` (`ui/catalog.rs`), and the two tests asserting the narrow-write (`the_queue_categorize_reload_takes_the_counts_from_the_write`, `categorize_reloads_only_the_queue_and_counts`) plus the now-unused queue-helper import in `reloads.rs`.
- stash-popped the 020 row-stack WIP back on top, still uncommitted: `ui/dashboard/{dock.rs,dock_layout.rs,render.rs,state.rs}`, `ui/tests/dashboard/dock.rs`. Auto-merged cleanly; verified pin plumbing (TODAY_PIN/pin_today) and WIP fields (`dock_scroll`, `dock_row_heights`) coexist, and all three dock tests (tip's `table_panel_ignores_summary_only_changes` + the two WIP AC tests) are present.
## Tests
- `factory gate --item 20 --task 4` on the committed (tip+pin) state: PASS format, lint, test (suite green; the 35 `timed out waiting for: import` failures are gone — last failing run before the pin-removals was 423 passed/1 failed; the green run is 422 passed/13 ignored after dropping the one 017-only test).
- `factory test crates/financi/src/ui/tests/dashboard/dock.rs` with the WIP restored: PASS (10 dock tests, incl. `dashboard_rows_scroll_when_taller_than_viewport` and `resizing_a_row_changes_only_its_height`).
- `the_pinned_test_clock_covers_the_demo_fixtures`: asserts opening a shell pins the clock to PINNED_TODAY (2026-11-15) and the default Last3Months range covers 2026-09-01..11-08.
## Follow-ups
- The dropped `Categorized`/`Catalog::categorized` narrow-write and its two tests belong to 017's T2; they return when that merges. The catalog `pending`/`has_pending`/`flush_pending` mechanism from the pin is currently inert on this branch (nothing sets pending bits) — harmless, and it becomes live with 017.
- `factory fmt` is not a command in this factory build; the one formatting nit (blank line left by a hunk removal) was fixed by hand and the gate's fmt check passes.
- WIP left uncommitted per the packet; T5 commits it.
