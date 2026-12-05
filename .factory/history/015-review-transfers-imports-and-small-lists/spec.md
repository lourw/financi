## Problem
Remaining lists: Transfers deep-clones its review Vec every render and clones every
candidate, with an O(N) `find` per group header (`crates/financi/src/ui/transfers.rs:227-305`);
Imports formats per-cell `String`s in `render_td` (`imports.rs:99-114`) and renders
near-matches non-virtualized (`imports.rs:586-651`); the accounts filter popover isn't
virtualized (`dashboard_filters.rs:214-235`). Each is small today but scroll ticks
re-render the page.

## Acceptance criteria
- **AC1**: Transfers caches its items (rebuilt only when reviews change; no deep clone per render) and looks up group amounts by map; a pure scroll rebuilds nothing (build counter)
- **AC2**: Imports history cells are pre-formatted once when history loads (like the dashboard table's `set_rows`), `render_td` only clones a `SharedString`
- **AC3**: Imports near-matches render through `DataList` (virtualized) when there are more than 50; existing imports tests pass
- **AC4**: an ignored perf test scrolls Transfers with 2 000 reviews under `FRAME`
