Status: done
Gate: PASS (format, lint, test)
## Changed
- No new code changes this round: the blocking finding was "verifier returned no VERDICT block" (a verifier crash), not a code defect. The T2 implementation from the prior round (25e5e95) is complete and was re-verified against the acceptance criteria:
- `crates/financi/src/ui/categories/render.rs`: rule rows no longer take a per-row `Shell` update (AC2). The Rules page entity is read once per virtualized list build (`let page = rule_page.read(cx)`), `editing`/error state ride in from the frame-level `self.rules_page.read(cx)` at the top of render, and rows are built via the shared free functions `rule_row` / `rule_editor_row` (now `pub(in crate::ui)`).
- `crates/financi/src/ui/rules/mod.rs`: the two `Shell` wrapper methods (`rule_row`, `rule_editor_row`) deleted; the free builders are re-exported instead.
- `crates/financi-db/src/seed.rs`: `ScaleConfig` gains `categories: u32` (LARGE/YEAR keep 80); `seed_scaled` extends the 80-category base with generated "Category Group N" parents + up to four children each, rules still targeting the base children; new `MANY_CATEGORIES` (500 categories, 1 000 rules, 100 000 tx).
- `crates/financi/src/ui/tests/perf.rs`: ignored `perf_categories_scroll_at_scale` (AC3) — opens the Categories page over `MANY_CATEGORIES`, wheels the tree (12 frames) and the selected parent's rule list (12 frames), asserting each median frame < `FRAME` (16 ms) via the existing `report` helper.
## Tests
- Full gate (`factory gate --item 13 --task 2`): format, lint, test all PASS — proves AC4 (existing categories tests pass with the changes) and that the seed-shape change keeps all seed tests green at 80 categories.
- `scale_seed_extends_categories_with_generated_groups` in `crates/financi-db/src/seed.rs`: proves the 500-category extension (84 generated groups, 336 generated children, rules keep targeting base children) — runs in the gate's test suite.
- `perf_categories_scroll_at_scale` compiles in the gate build; as an ignored release perf test it is not executed by `factory test`/`factory gate` (same as the existing `perf_rules_*` templates), which is why it carries the standard `--ignored` invocation comment.
## Follow-ups
- None. Running the ignored perf test itself (`cargo test --release ... -- ui::tests::perf --ignored`) is outside what `factory test`/`factory gate` support and outside this round's constraint; no direct cargo invocation was made per the rules.
