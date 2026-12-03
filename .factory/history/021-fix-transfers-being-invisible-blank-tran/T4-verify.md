Verdict: PASS

## AC check
- AC1: ✅ `selecting_transfers_filters_table_without_include_transfers` passes
  (factory test, 396-test run); the Transfers-page half is T2's
  `transfers_page_lists_paired_transfers_without_reviews`, also green.
- AC4: ✅ (T4 scope) legend select of the Transfers parent survives
  Include-transfers off and keeps the 4 legs; child ids are handled by the
  same `is_transfer_category` guard and the T3 SQL override (tested in
  financi-db); summary/stacked-bar clicks set the same `legend_selection`
  state the guard protects. Categories-page detail is T6's commit, untouched
  here per the packet.

## Non-tautology
Without the load.rs guard, the chart aggregation runs with `view_filter`
only (load.rs:193 → views.rs:189-190 unconditional transfer exclusion), so
`selection_gone` would clear the selection and the test's final asserts
would fail. The table rows come from `table_filter.category_id`
(load.rs:80-83) hitting the T3 override (views.rs:191-199). Verified by
reading, not just by green tests.

## Findings
- [nit] `crates/financi/src/ui/dashboard/load.rs:432`: `is_transfer_category`
  derives a child's kind from its parent (`p.kind`), while the SQL override
  also honors `sel.kind = 'transfer'` on the child itself (views.rs:198).
  A transfer-kind child under a non-transfer parent would keep its rows in
  SQL but lose the selection on revalidation. Unreachable today (system
  categories can't be moved, users can't create transfer-kind categories).
- [nit] Seeded dates 2026-11-05..08 sit inside the default Last3Months
  range only until ~Feb 2027; the test will then fail. Consistent with the
  whole existing dashboard suite (`seed_chart_rows` uses fixed 2026-11
  dates), so pre-existing, not introduced here.

## Gate
`factory gate --item 21 --task 4`: PASS (format, lint, test).
Diff scope: 2 files, 86(+)/3(-) — within budget; no Categories-page files
touched; no debug leftovers.
