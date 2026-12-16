Verdict: PASS

## AC check
- AC1: ✅ `the_starter_form_explains_and_aligns` measures centre-y of
  `cat:starter-create-missing`, `cat:starter-form-cancel`, `cat:starter-load`
  and asserts spread ≤ 1px. Pre-fix this fails twice over (selector absent;
  controls were stacked column children of `inline_form`). Focused run passes.
- AC2: ✅ same test: help line paints; `cat:starter-new-categories` paints with
  checkbox on + new-category plan (pack plans far more than 6 pairs on the
  seeded empty DB, so the "and N more" branch runs), disappears after a real
  checkbox click, help line persists. Help string in render.rs matches the AC
  sentence verbatim.

## Findings (FAIL only if at least one is blocking)
- [nit] `crates/financi/src/ui/tests/categories/starter_pack.rs:200`:
  assertions prove the lines paint, not their text — a wrong help sentence or
  a malformed "Parent › Child, … and N more" line (e.g. dropped "New
  categories:" prefix) would still pass. Packet's Verify only required
  paints, so not blocking; asserting `new_categories_line`'s output directly
  would close the gap.
- [nit] `crates/financi/src/ui/categories/render.rs` is +92/-33 against the
  packet's ≤80 changed lines; most of the excess is re-indentation from
  wrapping the controls in the h_flex, so the substantive change is in
  budget.

## Notes
- IDs/selectors kept (starter-create-missing, cancel-starter-rules,
  starter-rules-load); checkbox wrapper selector added as specified.
- `mutations.rs` untouched; no scope creep; no debug leftovers.
- `factory test crates/financi/src/ui/tests/categories/starter_pack.rs`: PASS.
- `factory gate --item 31 --task 1`: PASS (format, lint, test).
