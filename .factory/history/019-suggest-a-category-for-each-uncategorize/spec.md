## Problem
Every merchant on To categorize starts with an empty picker, even when similar merchants
are already categorized (e.g. `STARBUCKS #1234` vs `STARBUCKS #77`). Offline suggestions
would make most rows a one-key accept.

## Acceptance criteria
- **AC1**: `suggest_categories(conn) -> HashMap<String, Suggestion { category_id, score, because: String }>` in `financi-db/src/queue.rs` suggests, per uncategorized merchant, the category of the most similar categorized merchants by token similarity (lowercased alphanumeric tokens, digits-only tokens and store numbers dropped, weighted by how many transactions each categorized merchant has); no suggestion below a 0.5 score threshold; deterministic tie-break by category id
- **AC2**: on the demo data plus synthetic look-alikes (`COFFEE SHOP A #12` vs categorized `COFFEE SHOP A #3`), the look-alike gets the right category and an unrelated merchant gets none; runs in under 200 ms on the LARGE seed (ignored perf test)
- **AC3**: each queue row's picker is pre-filled with its suggestion shown as muted/italic text with a sparkle icon and a tooltip "Suggested from <because>"; Categorize (button or Enter) accepts it; picking another category overrides it
- **AC4**: a page header action "Accept N suggestions" categorizes every suggested row in one DB call (bulk path) after a confirm dialog listing the count, and shows one toast
- **AC5**: suggestions recompute after every categorize/rule change (worker query, not on the UI thread)

## Out of scope
- Any network/AI service; learning beyond token similarity
