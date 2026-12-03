Row pickers in the To-categorize queue now share one Rc category list
with the menu width computed once per category change, and pruning runs
once per frame instead of per built row. Queue items and summary totals
ride on a groups generation counter, so pure scroll frames rebuild
neither — curing the O(N) per-frame item rebuild that blew the frame
budget on large queues. Adds entity-creation and build counters with
scroll-reuse tests, plus an ignored release perf test wheeling a
5 000-merchant queue with 300 categories.
