Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/flags.rs`: after the `KINDS` loop in `flags_list`, collect distinct `rule_name`s of `kind == "custom"` rows (sorted case-insensitively, deduped) and push one `DataItem::Group` per name with id `KINDS.len() + i`, selector `flags:group:rule:{name}`, and rows exactly as the built-in groups (so Dismiss / Looks right and collapse work unchanged).
- `docs/ui-conventions.md`: *Flags* paragraph now says custom rule groups follow the built-ins, ordered by rule name, with the group selector spelled.
## Tests
- `custom_flags_group_by_rule` in `crates/financi/src/ui/tests/flags.rs`: seeds `seed_flags` plus a `create_flag_rule` "Big purchase" and a direct `'custom'` flag row for it; asserts `flags:group:rule:Big purchase` and `flags:row:<id>` paint and that the custom group sits below `flags:group:fx_fee`. Failed before the change ("the custom rule group paints"), passes after.
## Follow-ups
- The ≤50-line constraint holds for the code+docs change (48 lines); the packet-mandated test adds 51 more.
- Custom group ids depend on the set of visible custom rule names (a name appearing later shifts ids), so `collapsed` state can shift if rules are added/removed between renders; same tradeoff the packet's id scheme (`KINDS.len() + i`) implies.
