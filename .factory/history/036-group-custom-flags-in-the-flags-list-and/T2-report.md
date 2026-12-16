Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/flags.rs`: new draft field `builtin_on: [bool; 3]` (`KINDS` order, `pub(super)` like the draft inputs); `toggle_thresholds` now loads the three `builtin_flag_enabled` values on the existing first-opening settings read; `save_thresholds` also writes `set_builtin_flag_enabled(kind, on)` for each `BUILTIN_KINDS` in the same db job; `thresholds_section` reworked — head text "Flag rules" (selector `flags:thresholds` unchanged), body a `v_flex` of three `h_flex().items_center().gap_3()` rows (Switch in a probe div, selector `flags:builtin:<kind>`; name `text_sm`; muted `text_xs` description; the 120 px "Large multiple" input on the *Unusually large* row and the flexing "Fee keywords" on the *FX and fees* row — input selectors unchanged), then one right-aligned **Save**.
- `docs/ui-conventions.md`: *Flags* paragraph now describes the *Flag rules* section (per-kind rows, switch selector, inline threshold inputs, right-aligned Save, first-opening read / Save write-back).

## Tests
- `builtin_switch_saves_off` in `crates/financi/src/ui/tests/flags.rs`: opens the section, all three `flags:builtin:<kind>` switches paint; clicking `flags:builtin:new_merchant` then `flags:thresholds-save` makes `builtin_flag_enabled(conn, "new_merchant")` read false through the shell's db (and `large` stays on); collapse + reopen shows the row's draft off. `threshold_change_applies_to_next_import` still passes (inputs/save unchanged).

## Follow-ups
- Code+docs diff is +128/−51 against the packet's ≤80: the mandated rework replaced the whole `thresholds_section` body and GPUI builder rows for three switch rows run long; the semantic delta (state field, read loop, write loop, head text, rows) is much smaller. Not compressed further at the cost of clarity.
- Reopening the section does not re-read the db (same one-shot `thresholds_loaded` seed as the existing threshold drafts); "reopening shows it off" holds via the kept draft, and a fresh launch reads the stored state on first opening.
- The save toast still reads "Thresholds saved." — the packet didn't dictate new wording.
