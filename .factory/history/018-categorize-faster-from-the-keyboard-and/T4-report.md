Status: done
Gate: PASS (format, lint, test)

## Changed
- `crates/financi/src/ui/queue.rs`: `QueueSelectUp`/`QueueSelectDown` added to the `actions!(financi_queue, …)` list. New `extend_selection(delta)`: records the old focus index, moves focus via the existing `move_focus` (clamped, `scroll_to_item` into view, pick-buffer cleared — untouched), then inserts every merchant from the old focus index to the new one, inclusive, into `checked` — extend, never uncheck; Escape is the only clear. Page root: `on_action` listeners for the two actions next to the `QueueUp`/`QueueDown` ones. The `Cancel` handler gains, after the error-banner check and before `cx.propagate()`: with rows checked, clear `checked`, notify, stop. The `queue:hint` line now reads "↑↓ move · type to pick a category · Enter categorizes · Shift+↑↓ select · Esc clears". `checked` widened to `pub(super)` (the same visibility `groups` already has) so the test can read it.
- `crates/financi/src/ui/mod.rs`: bound `shift-up`/`shift-down` to the new actions on the "Queue" context in `ui::init`.
- `docs/ui-conventions.md`: the *To categorize* keyboard paragraph — hint-line quote updated, plus: Shift+↑/↓ grows the checked range from the focused row (extending never unticks), Escape clears it.

## Tests
- `queue_shift_arrows_extend_selection` in `crates/financi/src/ui/tests/queue.rs`: seeds 5 groups, focuses the page root (row 0 focused), presses `shift-down` twice → focus paints on row 2 and the page's `checked` holds merchants 0..=2; one `shift-up` → focus moves to row 1, `checked` unchanged (1..=2 already inside); Escape → `checked` empty and `queue:bulk-bar` no longer paints. Verified red first (failed pre-implementation on the private `checked` field; the keystrokes and Escape-clear assertions are what it drives).

## Follow-ups
- rustfmt/gpui-kit `actions!` interplay (cost 3 gate rounds; worth a lesson): with the 5-name list the call exceeds `fn_call_width`, so rustfmt's canonical layout is fully vertical — and rustfmt **preserves the macro's trailing comma as written**: `],` after the bracket list passes `cargo fmt --check`, and so does no comma, but `gpui-kit::actions!`'s matcher (`[…], $(,)?` inside the brackets only) rejects a comma after `]` as a compile error. The compilable, rustfmt-clean shape is:
  `actions!(\n    financi_queue,\n    [\n        A,\n        B,\n    ]\n);` — vertical args, vertical bracket list with inner trailing comma, **no** comma after `]`.
- `factory fmt` still does not exist in this factory build (T3's note stands); the fmt fixes were applied by hand from the gate's diff excerpt.
