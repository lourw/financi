## Goal
Year-level navigation on the Monthly tab via `shift_month(&month, ±12)`.
## Read first (only these)
- `crates/financi/src/ui/reports/monthly.rs (monthly_body)`: the current `picker` h_flex with `reports-prev-month` / `reports-next-month`.
- `crates/financi/src/ui/reports/monthly.rs (shift_month)`: already wraps years.
- `crates/financi/src/ui/reports/mod.rs (set_month)`.
- `crates/financi/src/ui/tests/reports.rs:1-97`: `monthly_review_shows_biggest_changes` (fixture, `click`, `wait_until` pattern).
## Do
1. In `monthly_body`, replace the prev/next month buttons with: `Button::new("reports-monthly-prev-year")` (ChevronLeft, selector `reports:monthly-prev-year`, on click `set_month(shift_month(&this.month, -12))`), a `text_sm` label of the month's year (selector `reports:monthly-year:{YYYY}`), and `reports-monthly-next-year` (ChevronRight, +12).
2. Keep a div carrying `reports:month:{month}` in the row (it may wrap the year label, or be the chips container added in T2; for now wrap the label).
3. Update the *Reports* paragraph in `docs/ui-conventions.md` (Monthly review picker: year stepper, then month buttons Jan–Dec).
## Verify
- Add `#[gpui::test] fn monthly_year_stepper_moves_by_a_year` in `crates/financi/src/ui/tests/reports.rs`, reusing the seed of `monthly_review_shows_biggest_changes` (extract it to `fn seed_monthly(conn)` if you need to): click `reports:monthly-next-year`, wait for `month == "2027-10"` and review loaded, assert `reports:monthly-year:2027` paints; click prev, assert `2026-10`.
- If any existing test clicks `reports:prev-month`/`reports:next-month`, port it to the new controls.
## Constraints
- ≤80 changed lines. Don't touch `year.rs`.
