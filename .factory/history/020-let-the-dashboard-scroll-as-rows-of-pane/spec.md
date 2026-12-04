## Problem
The dashboard is a fixed 2×2 dock that fills the window, so there is no room for more
panels (spending over time, top merchants, flags are coming). User decision (2026-11-28):
a scrolling page of rows. Each row has its own height and holds 1–3 panels side by side;
the page scrolls vertically; new panels get their own row.

## Acceptance criteria
- **AC1**: the dashboard body below the pinned filter row scrolls vertically; it is a stack of rows, each row an independent horizontal split of panels (1–3), with the default being today's two rows (chart | monthly bars, summary | transactions), each half the viewport height at first launch
- **AC2**: dragging a row's bottom divider changes only that row's height (min = its tallest panel min), growing or shrinking the page instead of taking height from the next row
- **AC3**: dragging a panel onto another row's edge adds it to that row (max 3 per row); dropping it on the "new row" drop zone at the bottom creates a row; a row whose last panel leaves disappears
- **AC4**: rows, their heights and panels persist in the saved layout (bump `LAYOUT_VERSION`; an old stored 2×2 converts to two rows instead of resetting), and Reset layout restores the default two rows
- **AC5**: the vertical scrollbar is always shown when rows overflow (ui-conventions scrollbars), scrolling never moves the filter row, and each panel still scrolls inside itself when the pointer is over a scrollable panel body
- **AC6**: `docs/ui-conventions.md` → *Dashboard* describes rows, row resizing, the new-row drop zone and persistence

## Out of scope
- New panels themselves (post-v1 items); a "rows per screen" setting
## Notes for planning
- Current dock: `crates/financi/src/ui/dashboard/dock.rs` (gpui-base `DockArea`, default 2×2 `v_split` of `h_split`s at `:83-100`, min-size clamp `:432-544`) and `dock_layout.rs` (save/restore, `LAYOUT_VERSION`, `PANEL_NAMES`). gpui-base dock source: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-base-0.9.0/src/dock/`.
- Likely approach: one `DockArea` per row inside a vertical scroll container with explicit row heights (simplest way to get independent row heights), panels moved between rows by the app's drop handling; or a single DockArea whose root v_split is laid out at the sum of row heights inside a scroll view. T1 decides, documenting the choice in `dock.rs`'s module comment.
