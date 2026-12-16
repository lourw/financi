Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/categories/render.rs`: restructured the starter-rules confirm form — one `v_flex().w_full().gap_2()` body inside `inline_form(cx)` with the `Starter rules` label, the new `cat:starter-help` line (text_sm, muted, the AC2 sentence), the existing `cat:starter-summary`, and a conditional `cat:starter-new-categories` line (text_xs, muted, "New categories: Parent › Child, …" first 6 then ", and N more", shown while `starter_create_missing` and the plan creates categories); below them a `h_flex().w_full().justify_end().items_center().gap_2()` controls row with the checkbox (wrapper selector `cat:starter-create-missing`), Cancel and Load — ids/selectors unchanged. Added helper `new_categories_line`.
- `docs/ui-conventions.md`: one line in the **Categories** paragraph describing the starter form's self-explaining help line.
## Tests
- `the_starter_form_explains_and_aligns` in `crates/financi/src/ui/tests/categories/starter_pack.rs`: opens the form with `seed_starter_rows`; asserts `cat:starter-help` paints, `cat:starter-new-categories` paints with the checkbox on and disappears after clicking it off (help line stays), and that the vertical centres of `cat:starter-create-missing`, `cat:starter-form-cancel` and `cat:starter-load` are within 1 px. Fails before the change (selectors absent, no controls row).
- `load_starter_rules_confirms_and_applies` (existing) still passes.
## Follow-ups
- The exact joiner before "and N more" wasn't dictated; used ", and N more" after the sixth entry.
- `factory fmt` reports no `format_fix` configured for this repo, so the rustfmt findings from the gate log were applied by hand (gate then green).
- `ui::tests::perf::debug_frame_budgets` flaked once under full-suite load (Rules page, untouched by this change); passes alone and in the final gate run.
