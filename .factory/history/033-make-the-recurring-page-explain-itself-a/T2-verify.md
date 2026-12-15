Verdict: PASS

## AC check
- AC2: ✅ `confirm_tags_the_row_in_place` (crates/financi/src/ui/tests/recurring.rs:337)
  covers every clause: model still holds the row in the click's frame
  (in-place status flip, `set_status` only removes when `ignoring`);
  `recurring:tag:confirmed:<id>` paints after settle; `recurring:confirm:<id>`
  does not paint while the mouse stays on the row (so the negative assertion
  is real, not hover-hidden); after `wait_idle` the rows come from the DB
  snapshot, so the tag-repaint assertion proves a loaded `confirmed` status
  shows the tag. Each assertion fails if its behavior breaks — no tautology.

## Review notes
- `set_status` failure path is correct for both verbs: ignore reinserts at
  the saved index only if the row is absent; confirm reverts the status in
  place; confirm-with-row-absent (racing reload) is a safe no-op followed by
  the `Changed(RECURRING)` reload. `series` is `Vec<RecurringRow>`
  (recurring.rs:59), so no Rc clone-on-write issue.
- `confirmed[*id]` (recurring.rs:419) indexes the same `self.series` order as
  the pre-existing `ids` pattern, on the same render pass — index-safe.
- Only callers pass the two literals; docs/ui-conventions.md updated per the
  packet; `financi-db` untouched; no debug leftovers.
- `factory test crates/financi/src/ui/tests/recurring.rs` PASS (40s);
  `factory gate --item 33 --task 2` PASS (fmt, clippy, tests).

## Findings
- [nit] `crates/financi/src/ui/recurring.rs` (+66/−23): the packet's ≤70
  changed-lines budget holds only if counted as inserted implementation
  lines; insertions+deletions is 89, inflated by re-indenting the actions
  vector behind `if !is_confirmed`. Not blocking.
