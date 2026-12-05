## Problem
Unusual charges go unnoticed until the user scans the table. v1.2 detects three kinds of
flags after each import and gives them a *Flags* page to review. The `flags` table exists
since 0001 (`kind` large / new_merchant / fx_fee, `status` open / dismissed / confirmed,
unique per transaction and kind). Rules: `plan.md` → *After v1*. (Old tasks 7.1–7.3.)

## Acceptance criteria
- **AC1**: `detect_flags(conn, import_id)` runs after every import (after transfer pairing) over that import's new rows and flags: large = more than 3× the merchant's median (category median when the merchant has fewer than 3 past charges); new merchant = first appearance of the cleaned name; FX / fees = foreign currency, or a description matching FX fee, interest, NSF, late fee or annual fee (case-insensitive)
- **AC2**: thresholds and the fee keyword list are read from `settings` with those defaults
- **AC3**: a dismissed flag never comes back on re-detection (`ON CONFLICT DO NOTHING`); re-importing adds no flags; transfers and hidden rows are never flagged; undoing an import removes its flags
- **AC4**: `detect_all_flags(conn)` runs once on upgrade (recorded in `settings`) over the last 90 days for large and FX / fee flags only; it never creates new-merchant flags, so new-merchant flags come only from imports after the feature ships (user decision 2026-11-28)
- **AC5**: `list_flags(conn, status)` (with transaction fields, newest first), `set_flag_status(conn, id, status)` and `open_flag_count(conn)` work and are reachable through `DbWorker`, with a new `FLAGS` change domain
- **AC6**: a *Flags* sidebar page under *Organize* with an open-count pill shows a `DataList` grouped by kind (Unusually large, New merchant, FX and fees) of open flags: date, merchant, amount and a muted reason (e.g. "3.4× the usual $42.10"); list and pill match the seed's flags
- **AC7**: Dismiss and Looks right row actions remove the row in the same frame (optimistic) and lower the count; a "Show dismissed" toggle shows dismissed flags again
- **AC8**: a dashboard table row with an open flag shows a small flag icon
- **AC9**: a *Flag thresholds* section edits the settings; a change applies to new imports only

## Out of scope
- Notifications outside the app; flagging income rows beyond the listed kinds

## Notes for planning
- Backend (AC1–AC5) before the UI (AC6–AC9). Dev seed should produce some flags for UI tests.
