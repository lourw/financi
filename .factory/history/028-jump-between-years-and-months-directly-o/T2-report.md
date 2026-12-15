Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/monthly.rs`: in `monthly_body`, after the year stepper added an `h_flex().gap_1()` of twelve `Button::new(("reports-month-chip", i)).label(MONTH_NAMES[i]).ghost().xsmall().selected(...)` chips. Selector `reports:month-chip:{MM}` (two digits), gaining the `:active` suffix when selected (the codebase's selected-row convention — chart legend, summary rows). Click parses the shown year from the first 4 chars of `self.month` and calls `set_month(format!("{year}-{MM}"))`. Needed `use gpui_kit::base::Selectable as _;` (the `selected` trait method); module doc mentions the chips.
- `crates/financi/src/ui/reports/year.rs`: `MONTH_NAMES` is now `pub(super)` and reused by the chips.
## Tests
- `monthly_month_chip_picks_that_month` in `crates/financi/src/ui/tests/reports.rs`: from the default 2026-10 (chip `10` painting `:active`), clicking `reports:month-chip:03` loads `month == "2026-03"`, `reports:month:2026-03` paints, chip `03` reads selected and chip `10` stops. Failed before the implementation (no chips painted), passes after.
## Follow-ups
- None. `docs/ui-conventions.md` already carried the final-state wording from T1 ("then month buttons `Jan`…`Dec`"), so no doc change was needed.
- Decision the packet didn't dictate: how "selected reads" is observable in tests — used the established `:active` debug-selector suffix (as `chart:legend-row:<ix>:active`), on top of the visual `Button::selected` state.
