## Problem
On the Reports page the *Monthly review* and *Year in review* tabs paint with their top and bottom borders cut off. The tab bar sits in the page's `v_flex` (`crates/financi/src/ui/reports/mod.rs`, `Render for ReportsPage`) between the header and a `flex_1 min_h_0` body; its wrapper `div` has no `flex_none`, so the flex column shrinks it below the tabs' natural height and the overflow is clipped. The Year tab's body wrapper (`reports-year-scroll`) is also a plain block `div` holding a `flex_1` child, so its grid panel can get cut off at the bottom too.
## Acceptance criteria
- **AC1**: Regression test: on the Reports page, with either tab selected, the `reports:tab:monthly` and `reports:tab:year` bounds lie fully inside the `reports:tabs` bounds (top ≥ wrapper top, bottom ≤ wrapper bottom), and the `reports:tabs` height is at least the tab's own height.
- **AC2**: On the Year tab, the `reports:year-grid` panel's bottom edge lies inside the `reports:year` body bounds (nothing hangs past the viewport).
## Out of scope
- Any restyling of the Reports page (separate item).
## Assumptions
- The cause is flex shrinking; the builder confirms by measuring bounds before and after the fix.
