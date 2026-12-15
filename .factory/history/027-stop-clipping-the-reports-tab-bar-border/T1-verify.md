Verdict: PASS

## AC check
- AC1: ✅ `reports_tabs_paint_unclipped` (crates/financi/src/ui/tests/reports.rs:239) asserts, on both the Monthly and Year tabs, that each tab's top ≥ wrapper top and bottom ≤ wrapper bottom (±0.5 px) and `reports:tabs` height ≥ tab height. The `bounds` helper (tests/mod.rs:694) panics when a selector doesn't paint, so nothing passes vacuously on a missing element.
- AC2: ✅ Same test asserts `reports:year-grid` bottom ≤ `reports:year` bottom + 0.5 px on the Year tab (reports.rs:281-288), exactly the packet's formula.

Fix matches the packet: `.flex_none()` on the `reports:tabs` wrapper (ui/reports/mod.rs:246) inside the page's shrinking v_flex column, and `v_flex()` for `reports-year-scroll` keeping `.id`, selector, `flex_1`, `min_h_0` (ui/reports/year.rs:260-264) so the `flex_1` child resolves a real height.

Focused tests: PASS (39s). Gate: PASS (format, lint, test).

## Findings
- [nit] crates/financi/src/ui/tests/reports.rs:256: top-edge check allows 0.5 px slack (tab top may precede wrapper top by up to 0.5 px); the AC says top ≥ wrapper top. Consistent with the AC2 tolerance and harmless, but slightly looser than the literal AC.

No blocking findings: no scope creep (mod.rs delta beyond `.flex_none()` is pure reindent; no text/style changes), no leftover debug code, assertions are real layout comparisons that would flip if flex shrink re-clipped the tab bar or the Year body stopped constraining its column.
