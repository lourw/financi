Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flags.rs`: added `detect_all_flags(conn)` (AC4) — no-ops when setting `flags.backfilled` (`BACKFILLED_KEY`) is set; otherwise runs large + fx_fee detection over rows with `posted_date >= date(newest, '-90 days')` (window anchors on `MAX(posted_date)`, so it never rots with the clock), then records the run in settings. Never creates `new_merchant` flags. Refactored the detection loop into `candidates_where` (WHERE-clause-driven candidate fetch) + `detect_kinds(.., new_merchants: bool)`, shared with `detect_flags`; behavior of `detect_flags` unchanged. Declared `#[cfg(test)] mod tests;` — T1 had left `flags/tests.rs` orphaned, so its 11 tests were never compiled, run, or rustfmt-checked.
- `crates/financi-db/src/lib.rs`: re-exported `detect_all_flags`; `open()` calls it right after the settings-recorded repairs and before `undo::install` (flags/settings are not watched by the undo triggers), so it runs once on upgrade per database, like the 3.66 repairs.
- `crates/financi-db/src/flags/tests.rs`: `add_txn_at` helper (explicit `posted_date`) + the three packet tests. Also fixed 3 pre-existing assertions in T1's tests that failed on their first-ever run (they ignored co-created `new_merchant` flags, and one re-created the "Transfers" category that migration 0002 seeds), and applied rustfmt to the whole file (the gate started checking it once it became a module).
## Tests
- `backfill_runs_once` in `crates/financi-db/src/flags/tests.rs`: first run flags in-window rows, second run adds nothing even for rows added after it, and `flags.backfilled` is recorded.
- `backfill_skips_new_merchant`: backfill produces only the fx_fee flag; `new_merchant` appears only when an import runs `detect_flags` afterwards.
- `backfill_limited_to_90_days`: window is inclusive at exactly 90 days before the newest transaction, rows older than that get no flags; also proves `large` works in the backfill.
## Follow-ups
- T1's orphaned `flags/tests.rs` (missing `mod tests;`) meant 11 tests never ran and 3 of them were wrong; fixed here because my verification required wiring the module. Worth noting in the retro so future packets check module wiring.
- The brief said to run `factory fmt`, but this `factory` build has no `fmt` subcommand and direct `cargo fmt` is not permitted; I applied the gate log's rustfmt diff verbatim instead.
- `detect_all_flags` records the created-flag count as the setting value (mirrors `repair.rs` convention); `open_in_memory` deliberately does not run it (same as repairs — tests invoke it directly).
