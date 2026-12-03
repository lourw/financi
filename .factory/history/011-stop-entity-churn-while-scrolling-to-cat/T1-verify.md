Verdict: PASS

## AC check
- AC1: ✅ `picker_for_row`/the re-set loop build `SelectState<SharedSubChoices>`, which holds the `Rc<Vec<SelectGroup<SubChoice>>>` (queue.rs:283-286, 597); menu width cached in `picker_menu_w`, recomputed only when the `Rc` pointer swaps in `apply` (queue.rs:186-192), read from cache in `render` (queue.rs:604-613). Note: this work was NOT in this branch's base (see finding 1), so the builder implemented it rather than skipping.
- AC2: ✅ `queue_scroll_back_and_forth_reuses_pickers` (tests/queue.rs:889) seeds 2 000 groups, warms up, then asserts `queue_entities_created` unchanged over a measured down/back cycle, same picker handle, `picker_count() < 100`. Counter incremented at both `cx.new` sites (queue.rs:286-288, 347-349). Non-tautological: picker eviction within the margin would bump the counter and fail. Prune now runs once per reported pass via `prune_due.take()` (queue.rs:727-729); existing prune tests untouched (0 deleted lines in tests/queue.rs) and green.
- AC5: ✅ full `crates/financi/src/ui/tests/queue.rs` run passes (25s); `factory gate --item 11 --task 1` PASS (fmt, clippy, tests).

## Findings
- [nit] branch base vs packet: `git merge-base HEAD factory` = 5b7dc18; e175c21 (014 T1 "landed upstream") is NOT an ancestor, so the packet's premise was false here. The builder added `SharedSubChoices` (category_picker.rs:87-216) — a type the packet explicitly forbade — because on this base `picker_for_row` still deep-cloned the list and AC1 was otherwise unsatisfiable. Scenario: squashing onto `factory` (which has the Rc-backed `SubChoices` from e175c21) will conflict or leave two parallel shared-delegate types. Overseer should rebase this branch onto post-e175c21 factory (where queue.rs line refs also match) or reconcile the two types at merge.
- [nit] `crates/financi/src/ui/dashboard/state.rs:643-651`: pinning `today()` to 2026-09-01-era 2026-11-08 under `cfg(test)` is scope creep beyond the packet, and commit 81187a3 carries the `perf(queue): T1` title while containing only this dashboard change. The pin itself is test-only, plausible (fixtures end 2026-11-08; `Last 3 months` rots past 2026-12-01), and likely required for the suite to stay green — but it deserves its own `test:`/`fix:` commit on the squash.
- [nit] `crates/financi/src/ui/queue.rs:103-109`: prune implemented with a `prune_due` Cell in the cells closure instead of the packet's top-of-`render` call. The documented reason (on_pass fires after `render`, so top-of-render prunes a frame late) is sound and AC2 holds; drop or fold this deviation into the commit message when squashing.
- [nit] No regression test would fail if Rc-sharing regressed back to a deep clone (the counter counts `cx.new`, not clones). Acceptable — the packet specified no such test — but worth a follow-up assertion (`Rc::ptr_eq` across two pickers' items).
- [nit] Empty commit 23cb674 ("fix 2", zero changed lines); drop during squash.

No blocking issues: all three ACs hold on this worktree, gate is green, no debug leftovers in the diff.

VERDICT: PASS
TASK: T1
BLOCKING: 0
TOP: branch base predates e175c21, so AC1 was (re)implemented via the forbidden SharedSubChoices type — merge with factory's Rc-backed SubChoices needs overseer attention
