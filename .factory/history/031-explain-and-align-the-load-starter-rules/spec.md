## Problem
The *Load starter rules* form on the Categories page shows only a terse "N rules · M new categories · categorizes K transactions" line under a "Starter rules" label, with no word on what starter rules are, which categories will be created, or that existing rules are kept. Its controls are also misaligned: `inline_form` is `items_end`, so the two-line summary, the shorter checkbox and the buttons line up by their bottom edges and their centres don't match. The New category form has the same bottom-aligned look.
## Acceptance criteria
- **AC1**: A regression test reproduces the misalignment and passes after the fix: In the starter form, the checkbox and the Cancel and Load buttons share one vertical centre (within 1 px of each other), placed on a controls row under the text.
- **AC2**: The starter form explains itself: a description line (`cat:starter-help`) reading "Starter rules sort common merchants into categories. Rules you already have are kept, and patterns you already have are skipped.", the summary line, and — when the plan creates categories and the checkbox is on — a muted line `cat:starter-new-categories` listing them as `Parent › Child` comma-separated (first 6, then "and N more").
## Out of scope
- Changing the starter pack contents or `plan_starter_pack`.
- The New category form's layout (only the starter form is changed).
## Assumptions
- Layout: text block on top (help, summary, new categories), then a right-aligned controls row (checkbox, Cancel, Load), `items_center`.
