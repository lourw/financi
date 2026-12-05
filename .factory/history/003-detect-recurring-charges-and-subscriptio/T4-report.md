Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/tests/recurring.rs`: rustfmt reflow only (4 `paints(..)` call sites collapsed, 1 expanded per the fmt check's diff). No test logic touched.
- `crates/financi/src/ui/mod.rs`: rustfmt reflow only (import list, `let recurring = cx.new(..)`).
- `crates/financi/src/ui/recurring.rs`: rustfmt reflow only (2 over-long `div()..into()` cell lines split).
- `crates/financi-db/src/seed.rs`: rustfmt only (`use crate::recurring::detect_recurring;` moved after `use crate::Result;`; `.prepare(..)` call collapsed).
- No functional changes: the prior attempts' implementation (Recurring page, catalog widening, `set_recurring_status`, seed subscriptions, sidebar nav, conventions doc) was left as-is, exactly as the packet directed. `cargo fmt` is blocked by the shell permission list here and `factory fmt` doesn't exist, so fmt-check diffs were applied by hand from the gate log.
## Tests
- `factory test crates/financi/src/ui/tests/recurring.rs`: PASS — includes `rows_and_total_match` (AC5), `tags_show` (AC5), `ignore_hides_and_survives_rerun` (AC6), `click_lists_charges` (AC7).
- `factory test crates/financi-db/src/recurring.rs`: PASS.
- `factory gate --item 3 --task 4`: PASS — format, clippy -D warnings, full suite with dev-seed (includes `seed_detects_the_two_subscriptions` and the catalog/element-id tests the packet flagged as likely fallout; none failed).
## Follow-ups
- None. The feared gate fallout (catalog widening, clippy, seed test, element-id pattern test) did not materialize on the first full-suite run.
