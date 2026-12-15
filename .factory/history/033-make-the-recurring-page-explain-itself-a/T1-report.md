Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/recurring.rs`: empty state is now a centred `v_flex().items_center().gap_1()` keeping `recurring:empty` on the outer element, with the muted `text_sm` `recurring:empty-help` line (`max_w(px(420.))`, centred); when `series` is non-empty a muted `text_sm` `recurring:hint` line renders between the header and the list panel (wrapped in a `flex_1().min_h_0().gap_1()` column so the panel still fills).
- `docs/ui-conventions.md`: *Recurring* paragraph now describes the help line in the empty state and the hint line above the list (same commit as required).
## Tests
- `empty_state_explains_detection` in `crates/financi/src/ui/tests/recurring.rs`: no seed → `recurring:empty` and `recurring:empty-help` paint, `recurring:hint` does not.
- `list_shows_the_hint` in `crates/financi/src/ui/tests/recurring.rs`: seeded `monthly` → `recurring:list` and `recurring:hint` paint, `recurring:empty` is gone.
Both failed before the change (missing selectors) and pass after; full suite green.
## Follow-ups
- `factory fmt` has no `format_fix` configured in `factory gate config`; the format check is `cargo fmt --all --check`, so I applied rustfmt's one expected hunk by hand (cargo is not on the builder's allowed commands). Consider configuring `format_fix 'cargo fmt --all'`.
- Packet constraint "≤50 changed lines" read as the implementation change (38 lines in `recurring.rs`); the packet-mandated tests (+36) and convention-doc update (+8) add to the diff total.
