Status: done
Gate: PASS (format, lint, test)
## Changed
- none: the packet's state check did not match — the worktree was already clean because the row-stack WIP had been committed by T4. `git show --stat 87196e3d` covers exactly the packet's five files (dock.rs +135, dock_layout.rs +3, render.rs +89, state.rs +11, tests/dashboard/dock.rs +158; 380 insertions). Per "do not recreate", nothing was reimplemented and 0 lines were changed.
## Tests
- `dashboard_rows_scroll_when_taller_than_viewport` and `resizing_a_row_changes_only_its_height` exist in `crates/financi/src/ui/tests/dashboard/dock.rs` (in HEAD).
- `factory test crates/financi/src/ui/tests/dashboard/dock.rs`: PASS (29s). Dock test files carry 16 `#[gpui::test]` cases (10 in dock.rs, 6 in dock_layout.rs).
- `factory gate --item 20 --task 5`: PASS format / PASS lint / PASS test (all three cached — the tree had already been gated green; nothing to fix, so `factory fmt` was never needed).
- Clock-pin commit `f8a1ea5` (cherry-pick of 98a3584c) is present in `git log --oneline -3` as required.
## Follow-ups
- The packet's requested commit `feat(dashboard): scroll the dock as rows with per-row heights` was not created: the five files are already committed under T4's message (87196e3d swept the uncommitted WIP in). Splitting it out would mean rewriting a scheduler commit — out of scope for a builder, and moot if landing squashes per item. Overseer may want the overseer log to note the WIP landed inside 87196e3d.
- Packet said to run `factory fmt`; this factory build has no `fmt` subcommand (gate's format check is `cargo fmt --all --check`, passing as-is).
- Packet said 15 dock/dock_layout tests; HEAD has 16 `#[gpui::test]` cases (T4 merge added one). No action taken.
