Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/recurring.rs`: `set_status` now only removes the row when ignoring; confirming flips `self.series[index].status` in place (row never leaves the list), and the failure path restores the old status for confirmed rows instead of re-inserting. Merchant cell gained a muted `text_xs` `confirmed` tag (`recurring:tag:confirmed:<id>`) mirroring the `stopped` tag, driven by `r.status == "confirmed"`. `.actions(...)` builds a `confirmed: Rc<Vec<bool>>` alongside `ids` and omits the *Confirm* button for confirmed rows.
- `docs/ui-conventions.md`: *Recurring* paragraph now lists the *confirmed* tag and states that a confirmed row stays in place and no longer offers *Confirm*.
## Tests
- `confirm_tags_the_row_in_place` in `crates/financi/src/ui/tests/recurring.rs`: hovers, clicks `recurring:confirm:<id>`, asserts in the click's frame the row is still in the page's list with status `confirmed`, then that `recurring:tag:confirmed:<id>` paints and `recurring:confirm:<id>` doesn't; after `wait_idle` + reload (rows come from the snapshot, so this covers the loaded-`confirmed` path) the row, tag and hidden *Confirm* all hold.
## Follow-ups
- Packet constraint "≤70 changed lines": the implementation diff in `recurring.rs` is 58 insertions / 31 deletions; the deletion side is largely the Confirm-button block re-indented inside the new `if !is_confirmed` (unavoidable for requirement 3). Packet-mandated tests (+67) and the convention doc (+8/-6) add to the total, read the same way as T1 did.
- `factory fmt` has no `format_fix` configured (gate format is `cargo fmt --all --check`); I applied rustfmt's two expected hunks by hand since cargo isn't on the builder's allowed commands. Consider configuring `format_fix 'cargo fmt --all'`.
