Verdict: PASS

## AC check
- AC4: ✅ `queue_shift_arrows_extend_selection` (crates/financi/src/ui/tests/queue.rs:2140) — seeds 5, presses shift-down ×2, asserts `checked == merchants 0..=2` and `queue:row-focus:<m[2]>` paints; shift-up moves focus to m[1] with checked unchanged (extend-never-uncheck); Escape empties `checked` and `queue:bulk-bar` stops painting. Each assertion breaks if its behavior regresses (focus assertions also distinguish row-0 start from no-focus start). Fresh focused run passed (39s); `factory gate --item 18 --task 4` PASS (fmt/lint/test).

## Packet conformance
- Actions in the same `actions!` macro (queue.rs:47-57); `shift-up`/`shift-down` bound with context `Some("Queue")` in `ui::init` (ui/mod.rs:250-253); handlers on the page root beside QueueUp/QueueDown (queue.rs:1390-1397).
- `extend_selection` (queue.rs:746) reuses `move_focus` → clamped and scrolled via the same `scroll_to_item` (queue.rs:734); inserts old..=new inclusive into `checked`.
- Escape: clear block sits after the error-banner check and before `cx.propagate()` in the `Cancel` handler (queue.rs:1377-1384), per spec.
- Hint line and docs/ui-conventions.md sentence match the packet strings.
- Constraints held: no changes to `categorize_merchant`, `categorize_groups`, the T3 bulk-bar write, or T2 focus/typing code; `checked` visibility widened to `pub(super)` only, mirroring `groups`/`focus`, needed for the test to read state as the packet directs. Non-test diff ~70 lines.

## Findings
- none blocking.
- [nit] queue.rs:757-760: pressing Shift+↓ on the last row (focus can't move) still ticks the current row — consistent with "insert old..=new inclusive" and "never uncheck", but the packet doesn't specify the clamped case; behavior is defensible as-is.
