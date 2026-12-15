## Problem
The Recurring page gives no clue how it works. Its empty state says only "No subscriptions yet." without saying that series are found automatically from imported transactions. The *Ignore* / *Confirm* buttons appear only on hover, and *Confirm* has no visible result: `set_status` removes the row optimistically for both actions, so a confirmed row disappears and then comes back on reload, looking exactly as before.
## Acceptance criteria
- **AC1**: Empty state (`recurring:empty`) reads "No subscriptions yet." followed by a muted second line (`recurring:empty-help`): "Subscriptions appear here automatically once a merchant charges you 3 or more times on a weekly, monthly, quarterly or yearly schedule at about the same amount."; with series listed, a muted `text_sm` hint line `recurring:hint` sits above the list: "Found in your transactions. Confirm the real subscriptions and ignore the rest; click a row to see its charges."
- **AC2**: Clicking *Confirm* keeps the row in place (it never leaves the list, even for a frame), shows a muted `confirmed` tag after the merchant (`recurring:tag:confirmed:<id>`), and that row no longer offers a *Confirm* button (`recurring:confirm:<id>` doesn't paint); a series loaded with `status == "confirmed"` shows the same tag.
## Out of scope
- Detection rules (`financi-db/src/recurring.rs`).
- An "un-confirm" action.
## Assumptions
- Ignore keeps its current optimistic-remove behaviour.
- `docs/ui-conventions.md` *Recurring* paragraph is updated with the hint, help line and confirmed tag.
