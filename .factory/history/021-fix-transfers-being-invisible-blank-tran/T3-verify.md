Verdict: FAIL

## Findings
- [blocking] previous attempt ran out of budget before finishing (no STATUS block); continue from the uncommitted changes, don't restart.

git status --short:
M crates/financi-db/src/views.rs
 M crates/financi/src/ui/tests/transfers.rs

git diff --stat:
crates/financi-db/src/views.rs           | 74 +++++++++++++++++++++++++++++++-
 crates/financi/src/ui/tests/transfers.rs |  4 +-
 2 files changed, 75 insertions(+), 3 deletions(-)

last output:
The uncommitted change (making `seed_paired_transfers_and_card_payment` visible to dashboard tests) is useful — keeping it. Now reading the packet files.
Now the matches-panel pattern and the list query joins.
Now let me understand the dashboard side — how category selection flows and how the summary/legend handle transfers.
Let me check the item spec for AC4's exact intent.
Clear now. Let me explore the Categories page module and test patterns.
Let me check how chart rows and the summary treat transfers — whether they're visible when the flag is off.
Let me check the previous attempt's log for its test plan, and how the dashboard knows category kinds.
Decision made on the dashboard side. Now the Categories page — state and loading.
Now how the Rules page loads its matches via the worker, and the DataList API.
DataList is local — reading its API in widgets.rs.
Now the detail panel structure in render.rs.
Now the seed helper, categories test helpers, and conventions doc.
Now let me see the rest of categories/mod.rs — struct fields, selection handling — and the matches panel construction.
The shell tool isn't in the Code Mode catalog; I'll call it directly.
Now I'll make the FilterSql fix. First check where existing tests for these queries live:
Good, the test module has helpers. Now implement the FilterSql fix:
