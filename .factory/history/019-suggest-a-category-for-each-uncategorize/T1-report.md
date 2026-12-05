Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/queue.rs`: `Suggestion { category_id, score, because }`, `similarity_tokens` (lowercased alphanumeric tokens, digits-only/store-number tokens dropped), and `suggest_categories(conn) -> Result<HashMap<String, Suggestion>>` — inverted index token → (category, weight) over cleaned merchants of categorized, non-hidden rows (weight = transactions per merchant, summed per category, normalized by the category's heaviest token), weighted-Jaccard scoring of the `uncategorized_by_merchant` set, best category ≥ 0.5, deterministic tie-break by category id, `because` = best-overlapping categorized merchant (ties: name ascending). Module doc updated.
- `crates/financi-db/src/lib.rs`: re-exported `Suggestion` and `suggest_categories` from the queue block.
- `crates/financi-db/tests/perf_scale.rs`: ignored `perf_suggest_categories_at_scale` copying the `perf_categorize_group_at_scale` pattern (`large_db`, `assert_large_shape`, `timed(5)`, `report(.., 200ms)`).
## Tests
- `suggests_the_category_of_a_look_alike_merchant` in `queue.rs`: `COFFEE SHOP A #12` gets the category of categorized `COFFEE SHOP A #3` with `because` naming it; the digit-heavy `COFFEE SHOP 123 456` also matches (proves digits-only tokens drop); an unrelated merchant and a merchant whose only look-alike is hidden get no suggestion.
- `threshold_is_inclusive_at_half` in `queue.rs`: score exactly 0.5 suggests, 0.4 does not.
- `ties_break_by_category_id` in `queue.rs`: two identically-tokenizing merchants in different categories → lower category id wins regardless of insertion order.
- `perf_suggest_categories_at_scale` in `perf_scale.rs`: median of 5 `suggest_categories` passes on the LARGE seed under 200 ms (ignored, per lessons verified structurally, not run).
## Follow-ups
- The packet dictated "weighted Jaccard" but not how weights combine; I sum merchant weights per category and normalize by the heaviest token, so a single-merchant category is plain Jaccard. A category holding both an exact look-alike and a much heavier merchant could then score the look-alike below 0.5; a per-merchant-max variant is the fallback if real data shows that.
- `factory fmt` from the brief does not exist in this CLI build (`cargo` is also outside the builder allowlist); fixed the two format diffs manually from the gate diff.
- No UI wiring — surfacing suggestions in the queue view is later task scope.
