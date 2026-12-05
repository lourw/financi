Verdict: PASS

## AC check
- AC6: ✅ `flags_page_lists_seed_flags` — asserts `flags:list` paints, all three
  `flags:group:{kind}` headers paint in fixed order (y-coordinate compare),
  each seeded row paints, and the pill's source (`snap.flags` open count)
  equals the seed's 3. `apply` copies `snap.flags` (flags.rs:88-90), pill reads
  the same snapshot (sidebar.rs:159-166), so a break in either fails the test.
- AC7: ✅ `dismiss_removes_row_and_lowers_pill` — holds the DbWorker
  (`block_worker`) so the post-click state can only be the click's frame:
  the row is gone from the page's own list before the write lands, then after
  `wait_idle` the row does not paint, snapshot open count drops 3→2, and the
  toast is "Dismissed." with no undo. `show_dismissed_brings_it_back` flips
  `flags:show-dismissed` and the row paints again without changing the pill.
  Neither test is tautological (each asserts a distinct failure mode).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/tests/flags.rs`: the *Looks right* (confirm)
  action has no direct test; only Dismiss exercises the shared `set_status`
  path (flags.rs:119-163). Confirm differs only in the status string and toast
  text, and the packet's test list did not require it — but an AC7-titled
  regression would not catch a swapped `confirmed`/`dismissed` string.
- [nit] `crates/financi/src/ui/flags.rs:88-90`: `show_dismissed` surviving
  `apply` is correct by construction (apply writes only `self.flags`) but
  untested — the toggle is never flipped across a `DataChanged`.

Constraint audit: `on_db` (not `on_db_undoable`) with `undo: None` ✅;
`writes_blocked` refusal in `set_status` ✅; all six `flags:*` selectors
present; page renders only from `apply(snap)`, pill never defers ✅; catalog
wiring complete and symmetric (S_FLAGS 1<<7, S_ALL 0xFF, sections_for,
list_flags(c, None), merge, applied_gen [8], fresh 0..8, dead_code dropped,
doc row) ✅; nav placement + Escape context + go_page ✅; seed inserts one
flag per kind with real merchants ✅; ui-conventions updated (nav list +
Flags paragraph) ✅. Focused tests PASS (35s); full gate PASS (fmt/lint/test).
