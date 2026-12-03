Cache the Categories page tree items and the selected category's visible
rules behind a (data_gen, selection) fingerprint so a pure scroll of either
list reuses the same Rc's and builds nothing; optimistic mutations and
rollbacks bump the generation. Drop the per-row Shell write-lock update from
rule rows so a scroll frame costs what a repaint costs. Add the
MANY_CATEGORIES scale config (500 categories, 1 000 rules) and the ignored
perf_categories_scroll_at_scale test wheeling both lists.
