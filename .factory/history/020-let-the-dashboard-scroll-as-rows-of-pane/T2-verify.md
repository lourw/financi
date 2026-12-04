Verdict: PASS

## AC check
- AC3: ✅ `drag_panel_to_new_row` (zone absent at rest, paints mid-drag, Chart lands in a new row below the old last one, new row holds no tab strip, `dock_row_heights` grows to 3); `row_disappears_when_emptied` (tabbing the bottom row's last panel away leaves one row and truncates `dock_row_heights` to 1); `fourth_panel_refused` (positive control: indicator + join on a row with room; on a full row: no indicator mid-drag, panel keeps its frame, heights unchanged). All three ran and passed (`factory test crates/financi/src/ui/tests/dashboard/dock.rs`; log shows 428 passed, 0 failed). Full gate green (fmt, clippy, tests).

## Notes
- Row-fill counting (`row_of_h_split`) walks to the nearest horizontal-split ancestor; the `row_count` Cell coupling (base calls `content_frame` then `render_drop_indicator` per group render) is pinned empirically — a stale-cell bug would make `fourth_panel_refused` fail (the dragged panel's own row reports 1, so the suppression can only come from the hovered group's row).
- Tail-truncate in `prune_row_heights` can momentarily mismatch a middle-row removal, but the non-dragged `apply_row_resize` branch rewrites heights from measured sizes in the same deferred chain (prune → fold → clamp → save, FIFO), so it self-corrects.
- Tests are non-tautological (mid-drag frame probes, geometry and heights-list assertions, positive and negative controls). `debug_selector` is the codebase's established test-hook convention.

## Findings
- [nit] `crates/financi/src/ui/dashboard/dock.rs:460`: `can_drop` refuses every `DragPanel` drop on a full row's group, but indicator suppression only covers Left/Right placements; if the base ever computes a Top/Bottom indicator over a full row's content, the hint would show while the drop is refused. Scenario is layout-dependent and unobserved.
- [nit] `crates/financi/src/ui/dashboard/dock.rs:543` (`drop_to_new_row`): dropping the sole panel of the last row onto the new-row zone targets that panel's own group node with `Insert::Split/Bottom`; outcome rides the base's self-insert handling and is untested.
- [nit] Non-test diff is ~225 inserted lines against the packet's ~150 budget (dock.rs +158, render.rs +58); docs update is legitimately in-commit per CLAUDE.md.

No blocking findings.
