## Read first (only these; use the line ranges)
- `crates/financi/src/ui/queue.rs` (current HEAD): the `checked: BTreeSet<String>` field and the bulk bar from T3; `move_focus` (~600-632) — the ↑/↓ clamp to reuse; the page root's `Cancel` handler (the error-banner-first pattern, ~1123-1131); the `queue:hint` line (~1160)
- `crates/financi/src/ui/queue.rs:36-38`: `actions!(financi_queue, [QueueUp, QueueDown, QueueOpenPicker])` — add the two new actions here
- `crates/financi/src/ui/mod.rs:241-247`: the `Some("Queue")` bind block — add `shift-up`/`shift-down`
- `crates/financi/src/ui/tests/queue.rs:1921-1964`: `queue_arrow_keys_move_focus` — the keystroke/test pattern to copy
## Do
- Actions `QueueSelectUp`, `QueueSelectDown` (same `actions!` macro); bind `shift-up`/`shift-down` with context `Some("Queue")` in `ui::init`; handle them on the page root next to the `QueueUp`/`QueueDown` listeners.
- Semantics (DECIDED — extend, never uncheck): move focus ±1 exactly like ↑/↓ (clamped), then insert every merchant from the old focus index to the new one, inclusive, into `checked`. Repeated presses grow the checked range; Escape is the only clear. The move must scroll into view too (same `scroll_to_item` call as `move_focus` — share the helper).
- Escape: in the page's `Cancel` handler, after the error-banner check and before `cx.propagate()`, add "with rows checked: clear `checked`, notify, stop".
- Hint line: extend to "↑↓ move · type to pick a category · Enter categorizes · Shift+↑↓ select · Esc clears".
- Docs: one sentence in *To categorize*: Shift+↑/↓ grows the checked range from the focused row, Escape clears it.
- Test `queue_shift_arrows_extend_selection`: seed 5 (`seed_queue_thousands`), page open (focus row 0), press `shift-down` twice → assert the page's `checked` holds merchants 0..=2 (read `queue_view` state like the existing tests read `groups`); one `shift-up` → focus moves to 1, checked unchanged (range 1..=2 already inside); press Escape → `checked` empty and the bulk bar (`queue:bulk-bar`) no longer paints.
## Constraints
- ~80 changed lines.
- Do not touch `categorize_merchant`, `categorize_groups`, the T3 bulk-bar write, or the T2 focus/type-to-pick code beyond reusing `move_focus`.
