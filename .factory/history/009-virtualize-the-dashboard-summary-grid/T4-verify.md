Verdict: PASS

## AC check
- AC1: ✅ `summary_builds_only_visible_rows` (summary_scroll.rs:753) seeds 80 parents × 24
  months and asserts `summary_cells_built() < 40*30` on the settled top frame, on every
  settled frame during the wheel-down loop, and at the parked bottom. The counter is a
  real per-frame hook (reset in `summary_panel`, summary.rs:217; incremented once per
  built cell at summary.rs:350/599), and windowed-out rows return early *before* any
  increment (summary.rs:486-488), so removing the row window drives the count toward
  83 rows × (windowed cols + Total) and fails the bound. Not tautological.
- AC2: ✅ The test also proves the window paints the right rows: `painted(summary:cell:79:23)`
  is none at the top while row 0 paints, and the reverse after wheeling `dashboard:summary-scroll`
  to park (`off == -max` asserted, no silent non-parking exit). `factory test
  crates/financi/src/ui/tests/dashboard/summary_scroll.rs` → PASS (26s), all old and new
  tests in the file green; panel code untouched (diff is summary_scroll.rs only).

## Findings
- [nit] `crates/financi/src/ui/tests/dashboard/summary_scroll.rs:685`: `seed_summary_rows`
  (~57 lines) is a near copy of `seed_summary_months` (line 11) parameterized on parent
  count and per-month fan-out. Scenario: a third row/col-scale test copies it again and
  the three seeders drift. Fix: fold into one parameterized seeder later; the packet
  allowed "no new helpers unless a two-liner", so this exceeds the letter (~158 net lines
  vs ~90 asked) but stays test-only and in the one permitted file.
- [nit] Head commit c9e0ae0 is an empty commit ("fix 1" marker, no diff); the actual
  change is c7a9a84 + 254a8e5. Harmless, but the squashed history should drop the empty.

Notes: constraint compliance — only summary_scroll.rs touched, no panel edits, no debug
code, requested commit message used. Packet's "do not run full gate" respected; focused
file suite is the packet's Verify command and it passes.
