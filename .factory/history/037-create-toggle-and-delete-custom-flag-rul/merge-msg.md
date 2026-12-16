Render each custom flag rule under the built-ins in the Flag rules
section: a write-at-once enable switch, the name, a muted condition
summary (amount / category / merchant parts only when set) and a
two-click Delete that cascades the rule's flags and refreshes the
sidebar pill.

Add a New flag button opening an inline form (name, amount in dollars,
optional category via the shared picker, merchant contains). Creating a
rule rescans history and toasts "Flagged N transactions"; a duplicate
name or a bad amount shows the error under the form and keeps the input.

Tests: custom_rule_toggles_and_deletes, new_flag_rule_flags_history,
duplicate_flag_name_shows_error.
