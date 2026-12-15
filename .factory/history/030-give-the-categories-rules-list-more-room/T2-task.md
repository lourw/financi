## Goal
Rules list gets more height than the Transactions list.
## Read first (only these)
- `crates/financi/src/ui/categories/render.rs:560-566`: the `cat:rules-section` v_flex (`flex_1`).
- `crates/financi/src/ui/categories/render.rs:984-1000`: the `cat:txns-section` v_flex (`flex_1`).
- `crates/financi/src/ui/tests/categories/transactions.rs:13-100`: `seed_detail_fixture` and `categories_detail_lists_transactions`.
- `crates/financi/src/ui/tests/categories/layout.rs:9-52`.
## Do
1. Give the rules section `.flex_grow(3.)` (or `flex_basis(relative(0.6))` style) and the txns section `.flex_grow(2.)`, both keeping `min_h_0` and `flex_basis(px(0.))` so the ratio holds regardless of content (check the gpui `Styled` API for `flex_grow`/`flex_basis`; a `flex_1` is grow 1 basis 0).
2. Update the *Categories* conventions text ("Rules section keeps the panel's remaining height") to say Rules takes ~60 %, Transactions ~40 %.
## Verify
- Add `#[gpui::test] fn the_rules_section_outweighs_the_transactions_section` in `crates/financi/src/ui/tests/categories/transactions.rs` using `seed_detail_fixture`: select the category with transactions, assert `cat:rules-section` height ≥ 1.4 × `cat:txns-section` height.
- Existing `layout.rs` tests still pass.
## Constraints
- ≤40 changed lines.
