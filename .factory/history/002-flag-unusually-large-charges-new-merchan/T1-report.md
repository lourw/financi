Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flags.rs` (new): `detect_flags(conn, import_id)` — reads thresholds from `settings` (`flags.large_multiple` = 3, `flags.fee_keywords` = "fx fee,foreign transaction,interest,nsf,late fee,annual fee") per run; over the import's rows that are not hidden, not paired and not transfer-categorized: `large` (expense > multiple x median of the merchant's prior expenses, category median when the merchant has < 3; income and no-baseline rows never flag), `new_merchant` (no earlier row with that cleaned merchant name; first row per merchant only), `fx_fee` (original currency != account currency, case-insensitive, or lowercased description contains a keyword). Inserts `ON CONFLICT DO NOTHING` with details like "3.5× the usual $20.00" / "First charge at NOODLES" / "Fee keyword \"interest\"".
- `crates/financi-db/src/flags/tests.rs` (new): 11 tests.
- `crates/financi-db/src/import.rs`: `detect_flags` after `run_transfer_pairing` in `commit_import` (AC1), and — per the packet — at the second pairing call site in `undo_last_import`; there it is provably a no-op (the rows and their flags have already cascade-deleted, and restored replacements keep their original import), documented as the invariant "detection follows pairing at every commit site".
- `crates/financi-db/src/lib.rs`: `pub mod flags; pub use flags::detect_flags;`.
## Tests
- `large_charge_against_merchant_median`: >3x merchant median flags, =threshold and income do not; detail "3.5× the usual $20.00".
- `large_falls_back_to_category_median`: <3 merchant rows uses category median ("<N>× the usual $X for the category"); no merchant and no category never flags.
- `new_merchant_flagged_once_only`: first appearance flags; repeat in the same import and in the next import do not.
- `only_the_imports_new_rows_are_detected`: rows of other imports are never scanned.
- `fx_and_fee_flags`: foreign currency; fx fee/interest/annual fee/NSF keywords case-insensitive; same-currency (case-insensitive) not flagged.
- `dismissed_flags_survive_rerun`: re-run inserts nothing, status stays `dismissed` (AC3).
- `thresholds_come_from_settings`: `flags.large_multiple`=10 suppresses, =2 flags; custom `flags.fee_keywords` replaces defaults; AC2 default constants asserted.
- `transfers_and_hidden_are_never_flagged`: hidden, paired and transfer-categorized rows produce zero flags.
- `re_import_adds_no_flags`: real Amex pipeline — commit auto-detects (2 new merchants), re-import inserts 0 and adds no flags.
- `undo_import_removes_its_flags`: `undo_last_import` cascades flags away.
- `child_category_merchant_still_uses_merchant_median`: 3+ merchant rows win over the category pool.
## Follow-ups
- Detection is import-scoped: a row that pairs with a *later* import's partner keeps any flag from its own import time; clearing stale flags on newly-paired rows belongs to the flags UI/list task if wanted.
- Merchant/category medians are DB-global (not per-account) and "prior" is by row id; the packet didn't dictate either.
- `factory fmt` does not exist in this build; format fixes were applied by hand from the gate diff (gate uses `cargo fmt --all --check`).
