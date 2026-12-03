Verdict: PASS

## AC check
- AC3: ✅ `perf_categories_scroll_at_scale` (perf.rs:249-288) is `#[ignore]`d, opens Categories over `MANY_CATEGORIES`, wheels the tree 12 frames, selects the first parent, wheels `rule_scroll` 12 frames; both `report(...)` calls assert median < `FRAME` (perf.rs:55). Verified per packet STRUCTURALLY: compiles in the gate build (cargo compiles ignored tests; gate `test` is green) and follows `perf_rules_page_scrolls_at_1000`'s template (open→wait_idle→go_page→settle→12×(wheel+draw_frame)→report) with the required parent-select + second wheel segment added. Runtime evidence for the 500-category scale shape: `scale_seed_extends_categories_with_generated_groups` passes in a fresh focused run (500 total, 15+84+Transfers=100 parents, 336 generated children, 0 rules on generated categories → rules keep targeting the 65 base children). The ignored perf test itself was NOT run, per the brief's boundary.
- AC4: ✅ Full gate (`factory gate --item 13 --task 4`): format/lint/test PASS at this exact clean tree (cache valid — `git status` clean, HEAD = 2cdac55). All seed tests run with 80 categories (LARGE/YEAR unchanged at 80, `extra = 0` path skips the extension loop entirely), and the categories UI tests are in the passing suite.

## Packet compliance
- `categories: u32` on `ScaleConfig` (seed.rs:284); assert `cfg.categories >= 80` (seed.rs:498-500); LARGE (294) and YEAR (303) keep 80.
- Extension inserted AFTER the base child-id capture (capture seed.rs:528-538, extension 549-576, rules bind `child_ids[rule.child]` 586) — rules never target generated groups; "Category Group N" + up to four "… Item M" matches; 5-per-group math is exact (take=min(extra,5), parent + `1..take` children).
- `MANY_CATEGORIES` (seed.rs:311-316) = {1_000, 500, 100_000, 10} — exact.
- HEAD NOTE honored: all three T4 commits (5e85b6a, daab65c, 2cdac55) are empty diffs; code already present from 25e5e95. 0 changed lines ≤ 155.
- Boundary: T4 commits touch neither `ui/categories/render.rs` nor `ui/rules/` (empty). No perf test executed.

## Findings
- [nit] `crates/financi/src/ui/tests/perf.rs:269-270`: comment says the first parent's children carry "a sixth of the 1 000 rules"; Groceries has 5 of 65 base children and rules spread round-robin (seed.rs:446), so ≈ 1000·5/65 ≈ 77 rules ≈ 1/13. Scenario: reader trusts the fraction when sizing scroll expectations. Still scrolls; comment-only. Fix: say "roughly a thirteenth (~77)".

No blocking findings.
