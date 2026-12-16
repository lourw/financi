Verdict: PASS

## AC check
- AC1: ✅ `monthly_cards_share_a_row` (crates/financi/src/ui/tests/reports.rs:103) asserts same top edge (±0.5 px), changes' right edge ≤ merchants' left edge, and expenses' top ≥ both bottoms — all via real `debug_bounds` layout (tests/mod.rs:694). Layout code matches the packet exactly: h_flex + gap_3 + items_start with two `flex_1().min_w_0()` wrappers (monthly.rs:130-146); stat value is `text_lg().font_weight(SEMIBOLD)` with muted `text_xs` label (monthly.rs:168-173); `justify_between()` on the stat row (monthly.rs:182); expenses card full width below (monthly.rs:149). ui-conventions.md Reports paragraph updated per packet.

## Findings
- [nit] `crates/financi/src/ui/tests/reports.rs:103`: test does not assert the row cards' widths, so "each about half the width" is only guaranteed structurally (two `flex_1` children); dropping `flex_1` from one wrapper would keep all three asserts passing. Packet's Verify specified exactly these asserts, so not blocking; a `changes.size.width ≈ merchants.size.width` (±1 px) assert would close the gap.
- [nit] The stat-strip half of AC1 (`text_lg` semibold values, muted `text_xs` labels) is verified by inspection only; no selector exposes font size. Consistent with packet's Verify scope.

Checks run: `factory test crates/financi/src/ui/tests/reports.rs` PASS (full financi lib/bin test binary incl. the new test); `factory gate --item 29 --task 1` PASS (format, lint, test). Constraints: 68 changed lines ≤ 70; all existing selectors present (rg over monthly.rs); no leftover debug code; diff confined to the three packet files.
