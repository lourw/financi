## Goal
Pick any month of the shown year in one click.
## Read first (only these)
- `crates/financi/src/ui/reports/monthly.rs (monthly_body)` after T1.
- `crates/financi/src/ui/reports/year.rs:22-26`: `MONTH_NAMES` (make it `pub(super)` and reuse it).
- `crates/financi/src/ui/categories/render.rs (title-add-sub button)`: `Button::selected(bool)` usage.
## Do
1. After the year stepper, add an `h_flex().gap_1()` of 12 buttons: `Button::new(("reports-month-chip", i)).label(MONTH_NAMES[i]).ghost().xsmall().selected(i+1 == current month number)`, selector `reports:month-chip:{MM}` (two digits), on click `set_month(format!("{year}-{MM}"))` where year is the current `self.month`'s year (parse the first 4 chars).
2. Update the conventions paragraph if T1's wording needs it.
## Verify
- Add `#[gpui::test] fn monthly_month_chip_picks_that_month` in `crates/financi/src/ui/tests/reports.rs`: from the default 2026-10, click `reports:month-chip:03`, wait for `month == "2026-03"`, assert `reports:month:2026-03` paints.
## Constraints
- ≤60 changed lines.
