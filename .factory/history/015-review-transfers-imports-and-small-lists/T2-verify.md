Verdict: PASS

## AC check
- AC2: ✅ `history_cells_are_built_once_per_load_and_never_per_repaint` — `set_rows` (imports.rs:114) is the sole writer of `rows`/`cells` (verified: no other `.rows =` outside it), formats once per load; `render_td` (imports.rs:215) only clones a `SharedString`. Test mirrors dashboard 3.85: fails if cells are never pre-built, rebuilt per repaint, or double-built per load.
- AC3: ✅ `a_long_near_match_list_renders_through_the_virtual_list` — 40 pairs stay inline (no `imports:near-list`), 80 render through the virtualized `DataList` with the viewport capped at 8 rows: row 0 built, row 79 never built (fails if the branch is removed, the cap is missing, or the list is not virtualized). Threshold `> 50` matches the AC. Existing `ui/tests/imports/` pass; full gate PASS (fmt, clippy, tests).

## Findings
- [nit] `crates/financi/src/ui/imports.rs:706`: `s.near_matches.clone()` copies the whole pair Vec on every panel render while a long review is open, unlike the `DataList::with_items`/cached-`Rc` pattern (3.85/21 T6) the same commit cites. Bounded by review length and notify-only, so perf impact is small. Fix: cache the `DataItem` Vec / `Rc` on the page if this panel ever shows per-frame cost.
- [nit] Constraint "~130 changed lines": imports.rs is +163/-67, but ~100 of those are the verbatim extraction of the inline near-match closure into the shared `near_match_row`; net new logic is ~110 lines. Within "~".

No blocking issues: index safety holds (columns_count=6, col 5 early-returns before the 5-slot `text` array; `cells.len() == rows.len()` invariant maintained; DataList single-cell row is an established 3.58 feature). No leftover debug code (`debug_selector` is the test convention).
