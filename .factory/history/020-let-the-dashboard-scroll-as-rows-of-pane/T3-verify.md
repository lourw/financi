Verdict: PASS

## AC check
- AC4: ✅ `LAYOUT_VERSION` is 2; `encode_layout` writes `{version:2, rows:[{height,panels,sizes}]}` from `dock_row_heights` (dock_layout.rs:76-107, 422). `rows_survive_restart` drags a panel into the new-row zone, grows a row, flushes the save and reopens: 3 rows in order at saved heights (±2px) — fails if heights/rows weren't persisted. `version_one_layout_converts_to_rows` hand-writes the old v1 2×2 tree (rows swapped vs default) into settings and reopens: Summary stays above Chart (would fail if v1 were rejected/reset) and heights flex. `reset_restores_two_rows` asserts heights cleared, default frames on screen, stored JSON is version 2 with the default two rows and null heights, and it survives a restart.
- AC6: ✅ docs/ui-conventions.md *Dashboard* now describes the scrolling row stack, row resizing ("a row's bottom divider resizes **only that row**"), the "Drop here for a new row" bottom zone (already present from T2), and persistence (stored shape, v1 conversion, corrupt/newer fallback, Reset). Docs style uses no element ids anywhere, so prose for `dashboard:new-row-drop` is consistent.

Gate: PASS (fmt, clippy, full test suite). Focused file also passes.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/dashboard/dock_layout.rs:131-141` (`encode_groups`): a row containing a nested split (content-edge drop) flattens to leaf slot widths, dropping one nesting level's gutter, so that row restores ~12px per nesting level off its pre-restart widths. Pixel widths themselves survive (inner slots sum to the parent slot); no test covers the nested case. Cosmetic fidelity only.
- [nit] Packet budget was ~150 changed lines; the commit is ~281 implementation lines (+246/-35) plus tests and docs. Much is module-doc prose, but it ran roughly 2x over the sizing guideline.

No tautological tests found (decode tests pin the hand-built stored shape; restart tests compare live geometry across windows); no leftover debug output (the one eprintln at dock_layout.rs:394 is the pre-existing "unusable stored layout" notice).
