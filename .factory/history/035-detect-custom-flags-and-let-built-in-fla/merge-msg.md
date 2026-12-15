Detect custom flag rules during import and let each built-in kind be
switched off in settings.

- detect_flags now also runs enabled flag_rules over each import's rows,
  creating one `custom` flag per matching rule (amount/category+subcat/
  merchant/account) with flow-independent `Over {amount}` detail.
- rescan_flag_rule applies one rule to all of history and returns the
  count; the (transaction_id, kind, rule_id) unique key keeps dismissed
  flags from ever being recreated. list_flags rows carry rule_name.
- flags.<kind>.enabled settings (default on) gate large, new_merchant
  and fx_fee in both import detection and the upgrade backfill;
  existing flags are untouched.
