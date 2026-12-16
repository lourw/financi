Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/reports/monthly.rs`: `totals_card` stat values are now `.text_lg().font_weight(FontWeight::SEMIBOLD)` and the stat row gets `.justify_between()` so the four stats spread across the card; `monthly_body`'s `Some(review)` branch now stacks Totals full width, then an `h_flex().w_full().gap_3().items_start()` row holding the changes and merchants cards each wrapped in `div().flex_1().min_w_0()`, then the expenses card full width below. All existing debug selectors untouched.
- `crates/financi/src/ui/tests/reports.rs`: added `monthly_cards_share_a_row` after `monthly_review_shows_biggest_changes`.
- `docs/ui-conventions.md`: Reports paragraph now describes Totals as a stat strip (`text_lg` semibold values, muted `text_xs` labels, spread across the card), Biggest changes and New merchants side by side in two equal columns, Largest expenses full width below.
## Tests
- `monthly_cards_share_a_row` in `crates/financi/src/ui/tests/reports.rs`: with the `seed_monthly` fixture, asserts `reports:changes` and `reports:new-merchants` share the same top edge (±0.5 px), changes' right edge ≤ merchants' left edge, and `reports:expenses` starts below both cards' bottoms. Failed before the change (cards stacked at y 257.5 vs 356.5, both 958 px wide), passes after.
## Follow-ups
- None. The module doc comment atop `monthly.rs` still lists the four panels in order, which stays accurate; no change needed.
