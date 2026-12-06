Give each transaction an optional free-text note and many-to-many tags
via migration 0009, stored beside the imported columns so row_hash is
never affected and re-importing a file keeps them.

- DB API: set_note, add_tag, remove_tag, list_tags_with_totals; search
  matches notes and tag names, `#tag` terms filter tag-only.
- Dashboard: *Edit note…* / *Tags…* row-menu editors (inline form over
  the dock, tag autocomplete, chips with ×), note icon with tooltip,
  Tags filter popover and Summary "Show tag totals" grouping.
- Note and Tags columns join the filtered CSV export; the DB snapshot
  carries them through export/restore. ui-conventions updated.
