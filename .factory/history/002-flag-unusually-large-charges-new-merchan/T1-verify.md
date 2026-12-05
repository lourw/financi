Verdict: PASS

## AC check
- AC1: ✅ `large_charge_against_merchant_median` (incl. boundary: 5000 not flagged, income never large), `large_falls_back_to_category_median` (+ no-baseline row), `new_merchant_flagged_once_only` (cleaned `merchant` col, once per import, across imports), `fx_and_fee_flags` (USD vs account CAD, `cad` case-insensitive same-currency, FX/INTEREST/Annual/NSF keywords). Auto-run proven by `re_import_adds_no_flags` (flags=2 right after `commit_import`); `commit_import` is the only import-commit path (only `tx.commit()` sites are commit_import/undo_last_import, both call `detect_flags` after `run_transfer_pairing`).
- AC2: ✅ `thresholds_come_from_settings`: custom `flags.large_multiple` 10→no flag, 2→flag; custom keyword list replaces defaults (coffee flagged, interest not); defaults exercised behaviorally by the kind tests and asserted as constants matching the packet strings.
- AC3: ✅ `dismissed_flags_survive_rerun` (re-run returns 0, status stays dismissed — works via `ON CONFLICT DO NOTHING` + `UNIQUE(transaction_id, kind)` in 0001_init.sql:93); `re_import_adds_no_flags` (second commit inserts 0, flags unchanged); `transfers_and_hidden_are_never_flagged` (hidden, both directions of a paired transfer, transfer-category row); `undo_import_removes_its_flags` (flags→transactions ON DELETE CASCADE).

Gate: PASS (format, lint, test). Focused: PASS.

## Findings
- [nit] `crates/financi-db/src/import.rs:326`: no test pins the pairing→detect ordering inside `commit_import` — the transfer-exclusion tests drive `detect_flags` directly with manual pairing, so reordering `detect_flags` before `run_transfer_pairing` would flag rows this import pairs and no test would fail. Scenario: import two matching card/chequing rows of $1,200 → currently unflagged; after a reorder they get `large`/`new_merchant` flags that never clear. Fix: add one `commit_import` test whose rows auto-pair and assert 0 flags.
- [nit] Commit is 622 added lines vs the packet's ~150 constraint (236 impl, 374 tests). No scope creep beyond the packet; flagging only because the estimate is 4× off.

No blocking issues: detection semantics, settings fallback (`flags.rs:40-56`, non-finite/non-positive multiple falls back to default), idempotency, exclusions, and undo cascade all match the packet; no debug leftovers; SQL is constant-built.
