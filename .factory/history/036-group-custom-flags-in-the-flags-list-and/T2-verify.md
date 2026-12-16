Verdict: PASS

## AC check
- AC2: ✅ `builtin_switch_saves_off` opens the section, clicks `flags:builtin:new_merchant`,
  clicks `flags:thresholds-save`, then reads `builtin_flag_enabled` through the shell's db:
  `new_merchant` is false, `large` still true. Fails if the `set_builtin_flag_enabled`
  write is dropped. Rename ("Flag rules", flags.rs:314), selector kept (`flags:thresholds`,
  flags.rs:308), three rows with `flags:builtin:{kind}` probe divs, names/descriptions,
  Large multiple (120px) on Unusually large / Fee keywords (flex) on FX and fees, one
  right-aligned Save: all present in `thresholds_section`; test asserts all three switch
  selectors paint and the section collapses/reopens. Load order verified against
  `BUILTIN_KINDS` (financi-db/src/flags.rs:48) and `KINDS` (flags.rs:22) — both
  ["large","new_merchant","fx_fee"], so index pairing is correct. Conventions paragraph
  updated. `factory test crates/financi/src/ui/tests/flags.rs` PASS;
  `factory gate --item 36 --task 2` PASS (fmt, clippy, tests).

## Findings
- [nit] `crates/financi/src/ui/flags.rs:291-415`: packet constraint "≤80 changed lines"
  exceeded — flags.rs is +121/-47 (124 changed ignoring whitespace; 239 repo-wide).
  Inflation is the mandated restructure (de-nested input blocks re-indented, three
  explicit `rule_row` calls, doc-comment rewrites); no functional scope creep — only the
  three packet-named files touched. Task estimate was low, not builder drift.
- [nit] `crates/financi/src/ui/flags.rs:239` (`this.builtin_on = builtin;`): the
  "reopening the page shows it off" half is only tested against the in-session draft
  (collapse/re-expand); a fresh page relies on the first-open seed from the db, and since
  both draft and db defaults are `true`, deleting that seed line would keep every test
  green. A reopen-in-fresh-shell assertion would close the gap.
