## Goal
Totals as a stat strip; Biggest changes and New merchants in a two-column row.
## Read first (only these)
- `crates/financi/src/ui/reports/monthly.rs` — `card` (31-42), `monthly_body`
  (55-141; the `Some(review)` branch is 124-131), `totals_card` (144-180;
  `stat` closure 146-156, stat row 159-177).
- `crates/financi/src/ui/tests/reports.rs:1-98` — shared `seed_monthly`
  fixture (9-58) and the `open_shell`/`wait_until`/`settle`/`paints` pattern
  of `monthly_review_shows_biggest_changes` (66-98).
- `crates/financi/src/ui/tests/categories/layout.rs:9-49` — `bounds` usage
  (helper itself: `tests/mod.rs:694`, returns `Bounds<Pixels>`).
## Do
1. In `totals_card`: the `stat` closure's value div is currently `.text_sm()`
   (152) — make it `.text_lg().font_weight(FontWeight::SEMIBOLD)`; spread
   the four stats across the card by adding `.justify_between()` to the stat
   row (`h_flex().w_full().gap_6()`, 159-161) or giving each stat `.flex_1()`.
2. In `monthly_body`'s `Some(review)` branch (124-131, currently four stacked
   `.child(...)` cards): Totals card, then an
   `h_flex().w_full().gap_3().items_start()` holding the changes and
   merchants cards each wrapped in `div().flex_1().min_w_0()` (the `card`
   helper is already `w_full`), then the expenses card.
3. Update the Monthly part of the *Reports* paragraph in
   `docs/ui-conventions.md` (662-670): "over four `Panel` cards: Totals
   (…`flow::money` stats), Biggest changes (…), New merchants, Largest
   expenses (…)" becomes Totals as a stat strip (`text_lg` semibold values
   spread across the card), Biggest changes and New merchants side by side
   in two equal columns, Largest expenses below.
## Verify
- Add `#[gpui::test] fn monthly_cards_share_a_row` after
  `monthly_review_shows_biggest_changes` in `crates/financi/src/ui/tests/reports.rs`:
  same seed (`open_shell(cx, seed_monthly)`), `go_page(Page::Reports, cx)`,
  `wait_until` `review.is_some()`, `settle(cx, handle)`, then with `bounds`:
  `reports:changes` and `reports:new-merchants` have equal `origin.y`
  (±0.5 px) and changes' right edge ≤ merchants' left edge;
  `reports:expenses` top ≥ both bottoms.
## Constraints
- ≤70 changed lines; keep every existing selector.
