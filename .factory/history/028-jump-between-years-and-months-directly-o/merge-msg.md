Replace the Monthly review's prev/next month picker with a direct-jump
picker row: a year stepper (‹ 2026 ›, moving the reviewed month ±12 and
keeping the month number) plus Jan–Dec chips that pick any month of the
shown year in one click, the selected chip reading :active.

Reuses shift_month and the year grid's MONTH_NAMES table; ui-conventions
updated in the same commit. Tests cover the 2026-10 -> 2027-10 -> 2026-10
round trip and chip selection moving from Oct to Mar.
