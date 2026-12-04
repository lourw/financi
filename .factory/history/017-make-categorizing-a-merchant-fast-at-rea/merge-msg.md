Categorizing a queue group no longer re-runs every rule over every row:
add_rule re-evaluates only the rows the new pattern matches (SQL instr
pre-filter, Unicode-safe superset), keeping the action under 50 ms at
100k rows / 1k rules with identical stored categories to a full
reapply_rules. categorize_group_with_use carries the fresh rule-use
counts, and a categorize reload now touches only the queue groups and
rule counts — other pages catch up lazily when shown. UI test clock
pinned to 2026-11-15 so date-relative fixtures stop rotting.
