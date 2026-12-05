Verdict: PASS

## AC check
- AC3: ✅ `queue_bulk_categorize_three_merchants` (tests/queue.rs) clicks three
  `checkbox:queue-sel-<m>`, asserts `queue:bulk-bar` + `queue:bulk-count:3`
  replace the heading, picks via `queue:bulk-target`, clicks
  `queue:bulk-categorize`, waits for an empty queue, asserts toast
  "Categorized 3 merchants" (error=false) and exactly one `category_rules`
  row per merchant with the merchant's own name as pattern. "Single DB
  call" is structural (one `on_db_undoable` → `categorize_groups`,
  queue.rs:666-668) — not directly observable in a UI test; acceptable.
  Bar shape matches the Move bar: count, picker, Categorize
  (disabled until pick + not `bulk_busy`, queue.rs:961), Clear.
  Undo rides back as `Some((action, label))` like the single-row path.
- AC4: ✅ n/a — Shift+↑/↓ and Escape are 018 T4 per the packet's explicit
  constraint; nothing for them was added (verified by grep).
- AC5: ✅ docs/ui-conventions.md *To categorize* paragraph extended
  (checkbox column, bulk bar, one-rule-per-merchant/one-write/one-undo);
  the `queue:hint` shortcut line exists (T2, queue.rs:1372). T3's doc duty
  done in the same commit.

Packet compliance: `checked: BTreeSet` empty in `new`, retained against
`current` in `apply` (queue.rs:216,234); checked state read from live state
in the cells callback (queue.rs:1124), items-cache fingerprint untouched;
Rules-shaped wrapper+checkbox verbatim; merchants collected in `groups`
order; Err path keeps `checked`, clears `bulk_busy`, error toast; no
touch to focus/type-to-pick, `categorize_merchant`, or `categorize_groups`.

Tests: `factory test crates/financi/src/ui/tests/queue.rs` PASS (39s);
`factory gate --item 18 --task 3` PASS (fmt, clippy, tests).

## Findings
- [nit] `crates/financi/src/ui/queue.rs:698`: no blank line between
  `bulk_categorize`'s `}` and the next doc comment, and the insertion ate
  `move_focus`'s first doc line ("018 AC1: move the row focus by `delta`
  (±1), clamped at both ends."). Cosmetic only.
- [nit] `crates/financi/src/ui/queue.rs:684-694`: the Err path (selection
  kept for retry, error toast), the Clear button, and apply's untick-on-
  leave are untested. The packet's test spec didn't require them; flagging
  as coverage gaps for T4 to build on.
