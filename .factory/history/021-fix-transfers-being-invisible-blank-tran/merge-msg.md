The Transfers page showed only open reviews, so confirmed transfers and
card payments vanished whenever Include transfers was off, and selecting
the Transfers category on the dashboard filtered to nothing.

- Add `list_transfers` (paired transfers + unpaired transfer rows, newest
  first) and `list_category_transactions` to financi-db.
- Transfers page now lists transfers under the reviews with an Unpair
  action; empty state only when both sections are empty.
- Selecting the Transfers category (legend, summary, bar) overrides the
  exclusion; Categories detail gains a Transactions region; conventions
  updated.
