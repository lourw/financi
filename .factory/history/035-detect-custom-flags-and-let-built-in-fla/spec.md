## Problem
With `flag_rules` stored (item 034), detection still only knows the three built-in kinds and always runs all of them. Custom rules need to create flags on import and, when a rule is saved, across existing history; the built-in kinds need an on/off switch each.
## Acceptance criteria
- **AC1**: `detect_flags` (run after every import) creates one `kind = 'custom'` flag with that `rule_id` for each enabled rule an imported flaggable expense matches — |amount| > `min_amount_cents`, AND in the rule's category or one of its subcategories when set, AND merchant (or raw description when there's no merchant) contains `merchant_pattern` case-insensitively when set, AND on the rule's account when set — with detail `Over $500.00` style text (`flow`-independent: `Over {units}`); disabled rules create nothing.
- **AC2**: `rescan_flag_rule(conn, rule_id) -> Result<usize>` applies one rule to every flaggable transaction in history and returns how many flags it created; a dismissed flag for that rule and transaction is never recreated, and `list_flags` rows carry `rule_name: Option<String>` (the rule's name for custom flags).
- **AC3**: Each built-in kind can be switched off through settings (`set_builtin_flag_enabled(conn, kind, bool)` / `builtin_flag_enabled(conn, kind)`, keys `flags.<kind>.enabled`, default on); a switched-off kind creates no flags on import or backfill, and existing flags of that kind stay.
## Out of scope
- UI (items 036/037).
## Assumptions
- Only expenses (`amount_cents < 0`) are matched by custom rules, like `large`.
