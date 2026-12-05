Verdict: PASS

## AC check
- AC1: ✅ `suggest_categories`/`Suggestion` in queue.rs with packet signature; tokens lowercased-alphanumeric with digits-only (store-number) tokens dropped (hand-traced: `#12`→dropped); weight = per-(merchant,category) tx count; `>= 0.5` filter; `because` = best-matching merchant, name-sorted for determinism. Tests: `suggests_the_category_of_a_look_alike_merchant`, `threshold_is_inclusive_at_half` (asserts exactly-0.5 suggests, 0.4 does not), `ties_break_by_category_id` (insertion order reversed, asserts min id — fails on a first-wins bug). lib.rs re-export present. All pass via `factory test crates/financi-db/src/queue.rs`.
- AC2: ✅ look-alike/unrelated covered by the first test (also hidden-row exclusion); `perf_suggest_categories_at_scale` in perf_scale.rs mirrors `perf_categorize_group_at_scale`: `assert_large_shape` + `timed(5, …)` + `report(…, 200ms)` which asserts median < 200 ms, plus `matched > 0` so it can't pass vacuously. Compiles and non-ignored suite passes; the ignored run itself isn't reachable through `factory test` (no --ignored passthrough) — matches AC2's "ignored perf test", and full gate is green.

Gate: `factory gate --item 19 --task 1` → PASS (format, lint, test). Worktree clean at e67c3a8.

## Findings
- [nit] `crates/financi-db/src/queue.rs` (score loop, ~line 305): per-category score sums HashMap-iteration-order floats, so two categories with mathematically equal but structurally different weights could differ by ULPs run-to-run and the exact `score == b.score` tie-break would not fire. Test ties use exact 1.0s so they are stable; consider a small epsilon if real ties ever matter.
- [nit] Packet budget said ~140 changed lines; diff is +315/-4. The overage is the packet-mandated inline tests and perf test (production code ≈190 incl. doc comments); no scope creep beyond the packet otherwise.

No blocking issues: no unwraps in production paths (`?` throughout; `expect` justified), no schema change, pure SQL reads, no debug leftovers, tests are behavioral not tautological.
