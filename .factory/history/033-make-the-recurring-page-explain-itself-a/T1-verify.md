Verdict: PASS

## AC check
- AC1: ✅ `empty_state_explains_detection` (no seed: `recurring:empty` +
  `recurring:empty-help` paint, `recurring:hint` absent) and
  `list_shows_the_hint` (seeded: `recurring:list` + `recurring:hint`
  paint, `recurring:empty` absent). `paints` is `debug_bounds` on the
  last frame — real paint check, non-tautological; the negative
  assertions would fail if either line leaked into the wrong branch.
  Both help/hint strings verified word-for-word against the AC through
  the Rust `\`-continuations (no stray/missing spaces). Hint is
  `text_sm` + explicit `text_color(muted)`; help line is `text_sm`,
  `max_w(px(420.))`, `text_center`, muted inherited from the outer
  `recurring:empty` div (GPUI text-style cascade). `recurring:empty`
  stays on the outer element as specified.
- Docs: *Recurring* paragraph of docs/ui-conventions.md updated to
  match, same commit.

## Findings (FAIL only if at least one is blocking)
- [nit] constraint "≤50 changed lines": implementation diff
  (crates/financi/src/ui/recurring.rs) is 42 lines — satisfied under
  the reading that excludes the tests and docs the packet itself
  mandates (commit total 82). No action needed; noting for the record.

## Tests / gate
- `factory test crates/financi/src/ui/tests/recurring.rs` → PASS (40s;
  runs the full `financi` lib/bin suite, so all pre-existing Recurring
  tests also passed — the new `v_flex` wrapper around `series_list`
  breaks no layout contract: `panel` is `flex_1().min_h_0()` and fills
  the wrapper).
- `factory gate --item 33 --task 1` → GATE: PASS (format, lint, test).
- Scope: only the three packet-named files touched; no leftover debug
  code; comments match codebase item-reference style.
