Ship the onboarding path for new users and a data escape hatch:

- Starter rules pack in financi-db: a curated ~150-rule data file over a
  14-parent category tree, planned and applied idempotently in one
  transaction (locked rows and existing rules untouched), reachable from
  File > Load starter rules… and a Categories-page button with a
  confirm dialog and "Create missing categories" checkbox.
- export_filtered_csv writes the dashboard table's shown rows in table
  order as quoted, signed-amount CSV, atomically; File > Export table as
  CSV… and a download button on the transactions panel title save to
  financi-<from>-<to>.csv and toast the row count.
