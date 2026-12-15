Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/categories/render.rs`: the `cat:rules-section` v_flex now grows `.flex_grow(3.).flex_basis(px(0.))` and the `cat:txns-section` v_flex `.flex_grow(2.).flex_basis(px(0.))` (both keep `min_h_0`), so with the Transactions region shown Rules takes ~60 % and Transactions ~40 % of the panel's remaining height regardless of content; comment updated.
- `docs/ui-conventions.md`: Categories/Transactions-region convention now states the 3:2 (~60 % / ~40 %, zero basis) split.
- `crates/financi/src/ui/tests/categories/transactions.rs`: new regression test.
## Tests
- `the_rules_section_outweighs_the_transactions_section` in `crates/financi/src/ui/tests/categories/transactions.rs`: with `seed_detail_fixture` and "Drinks" selected, asserts `cat:rules-section` height ≥ 1.4 × `cat:txns-section` height. Red before the change (627.5 vs 636.5, a 50/50 split), green after.
- Existing `layout.rs` tests still pass (the no-transactions case is untouched: Rules still fills the panel when the txns region is omitted); full workspace test suite green.
## Follow-ups
- The packet's "≤40 changed lines" reads 48 total counting the test it mandates (39 lines); the implementation itself is 6 lines plus comment/doc edits.
- The conventions doc had no literal "Rules section keeps the panel's remaining height" sentence (that phrasing lives in a `layout.rs` test doc-comment, which stays accurate for its no-transactions case); the split was added to the Transactions-region paragraph instead.
