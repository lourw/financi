## Goal
Land the already-written hover-actions + allocation-cut work. This is a continuation, NOT a restart: the implementation and its test exist **uncommitted in this worktree** and the new test already passes. Audit the diff against the ACs, finish any gap, get the gate green, commit.

## State (verified in this worktree on 2026-12-02, focused run log .factory/logs/20261202-165116-3353229)
- Uncommitted diff = `crates/financi/src/ui/widgets.rs` (+198/−72) and `crates/financi/src/ui/tests/widgets.rs`. It implements AC2/AC3:
  - AC2: `ListHovers` window-global (keyed by the list's `selector`) updated by a row `on_hover`; the `actions` closure runs only for the hovered row (and group headers); other rows paint the fixed-width reserved spacer. The hover entry is **sticky** (only hover-start moves it) on purpose: the queue's Edit-rule popover lives in a row action and must survive the hover-end when the pointer travels into the popup.
  - AC3: element ids are `(name, ix)` `ElementId` tuples (`{list}:row` ns, `{list}:cell` ns `ix*ncols+j`, `ElementId::named_usize("financi-group-toggle", ix)`) instead of `format!`; the tooltip's `financi:tooltip:{text}` selector is built lazily inside the open-tooltip closure; tooltips attach only to `Col::Flex` text cells (matches docs/ui-conventions.md:127-131, which already says Flex-only — no doc change).
- `ui::tests::widgets::datalist_actions_render_only_on_hover` **passed**; existing list tests passed. The 35 failing page tests in that run are the date-rot fixed by T4 (a dependency) — do not investigate them.

## Read first (only these; use the line ranges)
- `git diff` — that IS the work; audit it against AC2/AC3 and the notes above.
- `crates/financi/src/ui/widgets.rs:706-876` only if you need surrounding context.

## Do
- Fill any real gap you find in the diff against AC2/AC3; otherwise change nothing. Keep the sticky-hover contract and the existing `debug_selector`s (AC5).
- `factory fmt`, then `factory gate` (green expected now that T4 landed). Commit the working tree as `perf(ui): T2 build hover actions only for the hovered row and cut per-row allocations`.

## Verify
- `factory gate` fully green, including `datalist_actions_render_only_on_hover` and every pre-existing list test with unchanged selectors.

## Constraints
- Touch only `widgets.rs` + `ui/tests/widgets.rs` (plus a minimal caller fix if the audit finds one). ~120 changed lines total, as already staged.
