Cache the Transfers review list behind a generation counter (items,
sizes, candidates and a HashMap of group amounts share `Rc`s and rebuild
only when the reviews or the collapsed set move), so a scroll frame
builds nothing and the header stops scanning a Vec per row.

Pre-format the Imports history cells once per load (the dashboard
table's `set_rows` pattern) so `render_td` only clones a `SharedString`,
and render near-match reviews longer than 50 through the virtualized
`DataList` so a huge re-export builds only the visible rows.

Adds a build-counter scroll test, a short-vs-long near-match test, and
an ignored 2 000-review Transfers perf test.
