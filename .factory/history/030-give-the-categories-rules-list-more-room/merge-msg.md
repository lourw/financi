The add-rule form on the Categories page was a two-line editor borrowed from
3.48, which squeezed the rules list it sits above. Collapse it to one centred
line (flexing pattern input, regex switch, picker, Add rule; summary drops to
its own line only while a pattern is typed) and give the Rules section a 3:2
share of the detail panel against Transactions so rules scroll before
transactions do.

- Layout tests assert the one-line shape: row ≤ 56 px, controls centred ≤ 1 px.
- New split test asserts rules-section height ≥ 1.4 × txns-section.
- docs/ui-conventions.md updated to match the new form shape.
