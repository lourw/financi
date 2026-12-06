## Problem
There's no way to annotate a transaction ("split with Sam", "reimbursable", "vacation").
User wants notes and free-form tags, searchable and filterable, with tag totals.

## Acceptance criteria
- **AC1**: a new migration adds `transactions.note TEXT` (nullable) and `tags (id, name UNIQUE COLLATE NOCASE)` + `transaction_tags (transaction_id, tag_id, PRIMARY KEY both)`; API `set_note`, `add_tag`, `remove_tag`, `list_tags_with_totals(conn, filter)`; notes and tags never affect `row_hash`, and re-importing a file keeps them
- **AC2**: the dashboard table row menu gets *Edit note…* and *Tags…* (an `InlineForm`/popover with a text input for the note, and a tag input with autocomplete of existing tags, Enter adds, × removes); rows with a note show a small note icon with the note as tooltip, tags as small chips after the merchant
- **AC3**: the dashboard search matches notes and tag names; a `#tag` search term filters to rows with that tag (case-insensitive)
- **AC4**: a *Tags* filter (filter row Options or an accounts-style popover) narrows the whole dashboard to the selected tags; the Summary can group by tag via that filter's "Show tag totals" producing one row per tag
- **AC5**: notes and tags are included in export/restore and in the transactions CSV export (if present); `docs/ui-conventions.md` updated

## Out of scope
- Tag hierarchies; rule-driven auto-tagging (possible follow-up)
