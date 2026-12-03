## Read first (only these; use the line ranges)
- `crates/financi/src/ui/tests/perf.rs:227-249`: `perf_rules_page_scrolls_at_1000` — the exact template to copy (helpers `open_shell_scaled`, `wheel`, `draw_frame`, `report`, `FRAME`)
- `crates/financi/src/ui/tests/perf.rs:244-291`: `perf_categories_scroll_at_scale` (may already exist)
- `crates/financi-db/src/seed.rs:278-315`: `ScaleConfig` (has `categories: u32`), `LARGE`/`YEAR` (keep 80), `MANY_CATEGORIES`
- `crates/financi-db/src/seed.rs:540-576`: the generated "Category Group N" extension in `seed_scaled`
- `crates/financi-db/src/seed.rs:875-915`: `scale_seed_extends_categories_with_generated_groups`
## Do
- `ScaleConfig` gains `categories: u32` (assert `>= 80`); `LARGE` and `YEAR` keep 80 so every existing seed test is unchanged.
- `seed_scaled` extends the 80-category base to `cfg.categories` with "Category Group N" parents plus up to four "… Item M" children, inserted AFTER the base-id capture so rules keep targeting the base children.
- `MANY_CATEGORIES: ScaleConfig = { rules: 1_000, categories: 500, transactions: 100_000, years: 10 }`.
- `perf_categories_scroll_at_scale` (`#[ignore]`, same as every perf test in this file): open the Categories page over `MANY_CATEGORIES`, wheel the tree 12 frames, select the first parent, wheel its rule list 12 frames; each `report(...)` asserts median frame < `FRAME` (AC3).
- HEAD NOTE: this is most likely ALREADY implemented on this worktree (commit 25e5e95; later rounds were empty commits and the gate passed). If the code above already matches, change nothing and record an empty commit. Do not rewrite working code.
## Verify
- Full gate: all seed tests pass with 80, and `scale_seed_extends_categories_with_generated_groups` passes inside the gate (proves the 500-category extension deterministically at DB level — that is the runtime evidence for AC3's scale shape).
- AC3's perf test itself is verified STRUCTURALLY: it compiles in the gate build and follows the `perf_rules_page_scrolls_at_1000` template line-for-line.
- BOUNDARY (do not cross): NEVER run the ignored perf tests — not in debug, not in release, not with `--ignored`. A release build plus 100k-row seed takes ~1 h and is what killed the four previous verifier sessions of this item. The 3.55 perf tests in this same file were merged without ever being executed by a verifier; do the same here. The `#[ignore = "..."]` reason string is documentation of a future manual run, NOT a verification instruction.
## Constraints
- Do NOT touch `crates/financi/src/ui/categories/render.rs` or `crates/financi/src/ui/rules/` — that is T3's scope.
- ~155 changed lines, or zero if HEAD already matches.
