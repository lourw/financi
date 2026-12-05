Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/flags.rs`: collapsible AC9 *Flag thresholds* section — chevron head row over an `inline_form` with "Large multiple" (120px number input) and "Fee keywords" (flex comma list) plus **Save**. First opening reads `flags.large_multiple` / `flags.fee_keywords` from settings into the drafts (a failed read retries on reopen); Save validates the multiple (> 0, finite) and writes both settings via `on_db` — no re-detection, existing flags stand.
- `crates/financi/src/ui/mod.rs`: pass `window` to `FlagsPage::new` (needed for the two `InputState`s).
- `crates/financi/src/ui/tests/flags.rs`: `seed_threshold_history` fixture + the packet test.
- `docs/ui-conventions.md`: extended the Flags paragraph with the thresholds-section convention.

This was fix round 1 of an interrupted attempt: the implementation and test were already in the uncommitted changes and passing; I verified them against the packet, then fixed the three rustfmt diffs the gate flagged (`factory fmt` does not exist in this factory build — applied the gate log's exact formatting by hand).
## Tests
- `threshold_change_applies_to_next_import` in `crates/financi/src/ui/tests/flags.rs`: opens the section, checks both inputs paint seeded with the default "3", sets 10 / "late fee", clicks Save, asserts both settings rows were written, that the flag count is still 1 (save re-ran no detection), and that the next `detect_flags` run obeys the new settings — the $70.00 COFFEE charge is not large at 10×, only "LATE FEE" matches the replaced keyword list (INTEREST CHARGE no longer flags), and BANK is the sole new merchant.
## Follow-ups
- `factory fmt` is referenced by the builder instructions but is not a command in this factory build; the format check's diff log is the only route. Worth fixing in the factory CLI or the brief template.
