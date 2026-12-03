## Read first (only these; use the line ranges)
- `crates/financi/src/ui/categories/render.rs:925-1000`: rule list rows (`950` nested update)
- `crates/financi-db/src/seed.rs:278-300`, `:475-520`: `ScaleConfig`, `seed_scaled` (categories fixed at 80 today)
- `crates/financi/src/ui/tests/perf.rs:270-287`: template
## Do
- Read what the row needs from Shell once before building rows (pass data into the row closure).
- Add `categories: u32` to `ScaleConfig` (LARGE/YEAR keep 80) and a 500-category config for the test.
- `perf_categories_scroll_at_scale` (ignored).
## Verify
- Full gate (seed tests still pass with 80).
## Constraints
- ~130 changed lines.
