## Goal
Built-in kinds can be switched off from the page.
## Read first (only these)
- `crates/financi/src/ui/flags.rs:55-70` (threshold fields), `(toggle_thresholds, save_thresholds, thresholds_section)`.
- `crates/financi-db/src/flags.rs (builtin_flag_enabled, set_builtin_flag_enabled, BUILTIN_KINDS)`.
- `crates/financi/src/ui/categories/render.rs (Switch::new("rule-regex"))`: Switch usage.
- `crates/financi/src/ui/tests/flags.rs:170-332`: `threshold_change_applies_to_next_import` (opens and saves the section; keep it passing).
## Do
1. Add `builtin_on: [bool; 3]` to the page; `toggle_thresholds` loads the three with the existing settings read; `save_thresholds` also writes `set_builtin_flag_enabled` for each.
2. Rework `thresholds_section`: head text "Flag rules"; body a `v_flex` of three rows (`h_flex().items_center().gap_3()`): `Switch` (selector `flags:builtin:{kind}`, toggles `builtin_on[i]`), name (`text_sm`), muted description (`text_xs`), and the Large multiple input (120 px) on the large row / Fee keywords (flex) on the fx row; then Save right-aligned. Keep the existing input selectors.
3. Update the *Flags* conventions paragraph.
## Verify
- Add `#[gpui::test] fn builtin_switch_saves_off` in `crates/financi/src/ui/tests/flags.rs`: open the section, click `flags:builtin:new_merchant`, click `flags:thresholds-save`, wait idle, assert `builtin_flag_enabled(conn, "new_merchant")` is false (read through the shell's db the way the threshold test reads settings).
## Constraints
- ≤80 changed lines.
