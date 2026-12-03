Verdict: PASS

## AC check
- AC1: ✅ `categories_scroll_does_not_rebuild` (tests/categories/tree.rs:624) wheel-scrolls both lists with real wheel events, asserts the offsets actually moved, then asserts `tree_items_built`/`rule_items_built` unchanged for both lists, and that a selection change rebuilds both. The counters only increment inside the fingerprint-miss branches (mod.rs:517-518, 570-571), so removing or breaking the cache fails the test — not tautological. Caches: `(data_gen, selected)` → `Rc<Vec<TreeListRow>>` + `Rc<Vec<DataItem>>` (mod.rs:486); `(data_gen, selected, sort, editing, edit_error, preview_extra)` → `Rc<Vec<Rule>>` + sizes (mod.rs:535). I audited every write to `tree`/`counts`/`rules`/`uses` on the page: `apply` (mod.rs:282-287, bumps), `remove_node_optimistically` (bumps at 703, early-returns only when unchanged), `reparent_optimistically` (bumps at 725, after the first mutation), and the two failure rollbacks (mutations.rs:257-260, 344-349, both bump). No mirror write escapes the generation. Rename/create never touch the mirror (mutations.rs:164+, DB refresh → apply).
- AC4: ✅ `factory test crates/financi/src/ui/tests/categories/tree.rs` PASS (26s, fresh run); `factory gate --item 13 --task 1` GATE: PASS (format, lint, test).

Fix-1's own regression tests (`an_optimistic_delete_repaints_without_the_deleted_rows`, `an_optimistic_move_repaints_the_node_under_its_new_parent`) genuinely pin the stale-cache bug: both assert `cat_pending` is still set (optimistic window), the counters moved, and the dead selectors stop painting — they fail without the data_gen bumps.

## Findings
None blocking.

- [nit] `crates/financi/src/ui/categories/mod.rs:547`: the rule fingerprint compares `preview_extra: f32` by value; any sub-pixel jitter in `editor_preview_extra_h()` between frames silently misses the cache (perf-only, no wrong paint). Not demonstrable today; noted only.
