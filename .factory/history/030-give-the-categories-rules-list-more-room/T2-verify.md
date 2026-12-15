Verdict: PASS

## AC check
- AC2: ✅ `ui::tests::categories::transactions::the_rules_section_outweighs_the_transactions_section` selects the parent with transactions, draws a frame, and asserts measured `cat:rules-section` height ≥ 1.4 × `cat:txns-section`. Both sections are siblings in the height-constrained `cat:detail-panel` v_flex (render.rs:273 `h_full().min_h_0()`) and are the only growing children, so grow 3:2 with `flex_basis(px(0.))` + `min_h_0` yields an exact 1.5 ratio independent of content. Reverting to `.flex_1()` gives 1.0 and the assert fails — not tautological. Test ran and passed (log 20261215-073935); the 7 `categories::layout` tests still pass; `factory gate --item 30 --task 2` green (fmt, clippy, full test suite).

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/categories/render.rs:941`: Transactions-region comment still says "the Rules section keeps the panel's remaining height", contradicting the new 3:2 split (the Rules-side comment at ~:559 was updated). Scenario: future reader trusts the stale comment. Fix: reword to "Rules and Transactions grow 3:2".
- [nit] Packet constraint "≤40 changed lines": diff is 49 changed lines total (45+/4-), of which 36 are the mandated test; implementation + docs churn is 13. Read as implementation-only the constraint holds; flagging only in case it was meant to include tests.

No blocking findings: scope limited to the two flex properties, one comment, one doc sentence, one test; no debug code; docs updated with ~60 % / ~40 % as asked.
