## Problem
The *Monthly review* picker only steps one month at a time (`‹ Oct 2026 ›`), so reaching a month in another year takes a dozen clicks. Users want to pick the year directly and then a month in it.
## Acceptance criteria
- **AC1**: The Monthly review picker shows a year stepper (`‹ 2026 ›`, selectors `reports:monthly-prev-year`, `reports:monthly-year:<YYYY>`, `reports:monthly-next-year`); clicking next/prev year moves the reviewed month by ±12 keeping the month number (2026-10 → 2027-10 → back to 2026-10) and reloads the review.
- **AC2**: Twelve month buttons `Jan`…`Dec` (selectors `reports:month-chip:<MM>`) sit beside the year stepper; clicking one reviews that month of the shown year (2026-10, click `reports:month-chip:03` → `month == "2026-03"`), and the selected month's button reads selected.
## Out of scope
- The Year in review tab's own picker (unchanged).
- Disabling months without data.
## Assumptions
- The old one-month chevrons (`reports:prev-month`/`reports:next-month`) are replaced by the chips; the `reports:month:<YYYY-MM>` selector stays on the row so existing tests keep working.
- `docs/ui-conventions.md` *Reports* paragraph is updated to describe the new picker.
