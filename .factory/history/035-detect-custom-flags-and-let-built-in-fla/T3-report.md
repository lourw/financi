Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flags.rs`: added `BUILTIN_KINDS` and `builtin_flag_enabled` / `set_builtin_flag_enabled` (setting `flags.<kind>.enabled`; absent or anything but `"0"` = on, setter stores `"1"`/`"0"` and refuses unknown kinds with `DbError::InvalidFlagRule`); `Thresholds` gained `large_on` / `new_merchant_on` / `fx_fee_on` read in `thresholds()`, and `detect_kinds` skips a kind whose switch is off — so imports and the upgrade backfill (both go through `thresholds()`) create nothing for a disabled kind, while existing flags are untouched (insert-only detection).
- `crates/financi-db/src/lib.rs`: re-exported `BUILTIN_KINDS`, `builtin_flag_enabled`, `set_builtin_flag_enabled`.
- `crates/financi-db/src/flags/custom_tests.rs`: two AC3 tests plus a `kind_count` helper.
## Tests
- `switched_off_builtin_creates_no_flags` in `crates/financi-db/src/flags/custom_tests.rs`: with `fx_fee` off an imported fee row gets no fx_fee flag; after switching it on a new import flags again; re-detecting with the kind off again leaves the existing flag in place.
- `builtin_defaults_on` in `crates/financi-db/src/flags/custom_tests.rs`: every kind in `BUILTIN_KINDS` defaults to enabled, a stored value other than `"0"` reads as on, the switch round-trips, and `set_builtin_flag_enabled` refuses an unknown kind (`InvalidFlagRule`).
## Follow-ups
- The ≤60-line constraint held for the implementation (~35 lines); with the two required tests the diff is 96 insertions.
- `builtin_flag_enabled` does not validate `kind` (reads whatever key it is given, defaulting on) — only the setter validates, per the packet. Fine for internal use; a UI task wiring the settings page is presumably a later task of item 35.
- First gate attempt failed on `ui::tests::perf::debug_frame_budgets` (Rules page median 172ms/160ms) — a debug-build timing flake from concurrent cargo load in the slot, unrelated to this change; it passed on the clean re-run.
