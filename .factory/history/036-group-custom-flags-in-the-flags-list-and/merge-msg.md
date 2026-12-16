Group open custom flags in the Flags list under one group per rule
name (selector flags:group:rule:<name>), placed after the built-in
kind groups and ordered by name, so rule-generated flags read as
belonging to the rule that made them.

Rename the Flag thresholds collapsible to Flag rules and give each
built-in kind a row with a name, short description, and on/off switch
(flags:builtin:<kind>), keeping Large multiple and Fee keywords inline
on their rows. One Save persists thresholds and switch states via
set_builtin_flag_enabled; detection skips disabled built-ins on
future imports.
