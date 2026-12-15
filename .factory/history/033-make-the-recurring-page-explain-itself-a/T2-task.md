## Goal
Confirm has a visible, stable result.
## Read first (only these)
- `crates/financi/src/ui/recurring.rs (set_status)`: removes the row for both statuses.
- `crates/financi/src/ui/recurring.rs:300-410`: the Merchant cell's `price up` / `stopped` tags and the row actions.
- `crates/financi-db/src/recurring.rs:46-66`: `RecurringRow.status`.
- `crates/financi/src/ui/tests/recurring.rs:257-332`: `ignore_hides_and_survives_rerun` (click-and-wait pattern).
## Do
1. In `set_status`, only remove the row when `status == "ignored"`. For "confirmed", set `self.series[at].status = "confirmed".into()` (series may be `Rc<Vec<_>>`/`Vec` — check the field type and clone-on-write if needed) and on failure restore the old status.
2. In the Merchant cell, add a `confirmed` tag like the `stopped` one when `r.status == "confirmed"` (selector `recurring:tag:confirmed:{id}`).
3. In `.actions(...)`, omit the Confirm button for confirmed rows (look the status up via the row index; the closure already maps `id → ids[*id]`, so pass statuses alongside).
4. Update the *Recurring* paragraph of `docs/ui-conventions.md` (confirmed tag; Confirm hidden once confirmed).
## Verify
- Add `#[gpui::test] fn confirm_tags_the_row_in_place` in `crates/financi/src/ui/tests/recurring.rs`: seed, hover/click `recurring:confirm:<id>` (copy how the ignore test triggers it), and in the same settled frame assert `recurring:tag:confirmed:<id>` paints and `recurring:confirm:<id>` doesn't; after `wait_idle` the row and tag are still there.
## Constraints
- ≤70 changed lines; don't touch `financi-db`.
