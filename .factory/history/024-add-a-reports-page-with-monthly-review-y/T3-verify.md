Verdict: PASS

## AC check
- AC3: ✅ `year_review_lists_categories_with_delta` — year picker defaults to pinned-today's year (2026), Groceries row paints with Δ 40000, new-this-year Coffee carries its full 5000; grid is a `DataList` with Category flex + 72px month cols + Total + 110px Δ columns (`year.rs:311-320`), top-merchants card renders (`year.rs:355-391`). Tests would fail if the prev-year lookup or delta math broke (selector embeds the delta).
- AC4: ⚠️ weak test — CSV half is strong: `year_review_exports_csv` drives the real save dialog, writes the file and asserts the exact header (`Category,2026-01,…,Total,Δ vs 2025`) and the Groceries row in decimal units, plus the `Exported to <path>` toast. The HTML path (`year_html`, `reports:export-html`) is implemented (self-contained, escaped, no external deps) and shares the dialog/toast flow proven by the CSV test, but no test clicks it, so a broken HTML template would not be caught.
- AC6: ✅ `docs/ui-conventions.md` gains a *Reports* section documenting the page, the Export behavior and the **Summary Δ column** semantics.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/reports/year.rs:129`: `year_html` has no test. Scenario: a regression in the HTML template (e.g. dropped Δ column or broken escaping) ships green. Fix: click `reports:export-html` in a test and assert the file contains the table header and Groceries row.
- [nit] `crates/financi/src/ui/reports/year.rs:70`: `write_atomic`'s temp name is `.financi-year-<pid>.tmp` — two concurrent exports to the same directory in one process would clobber each other. Modal save dialogs make this unreachable in practice; include the extension or a counter if it ever matters.
- [nit] packet budget ~150 changed lines, actual +678/-33; the growth is all in-packet (grid, CSV/HTML writers, tests) — no scope creep observed, just a missed budget.

Focused tests and `factory gate --item 24 --task 3` both pass. No leftover debug code.
