## Goal
Custom flags show in their own groups.
## Read first (only these)
- `crates/financi/src/ui/flags.rs:15-30` (`KINDS`) and `(flags_list)`: group building; group ids are indices (`DataItem::Group { id }`), `collapsed` keyed by that id.
- `crates/financi-db/src/flags.rs (FlagRow)`: now has `rule_name: Option<String>`, `kind == "custom"`.
- `crates/financi/src/ui/tests/flags.rs:1-112`: `seed_flags`, `flags_page_lists_seed_flags`.
## Do
1. After the `KINDS` loop in `flags_list`, collect distinct `rule_name`s of `kind == "custom"` rows (sorted, case-insensitive) and push one group per name with id `KINDS.len() + i` and selector `flags:group:rule:{name}`, rows as today.
2. Update the *Flags* paragraph in `docs/ui-conventions.md` (custom rule groups after the built-ins).
## Verify
- Add `#[gpui::test] fn custom_flags_group_by_rule` in `crates/financi/src/ui/tests/flags.rs`: seed (copy `seed_flags`) plus `create_flag_rule` "Big purchase" and a `'custom'` flag row for it inserted directly; assert `flags:group:rule:Big purchase` and `flags:row:<id>` paint.
## Constraints
- ≤50 changed lines.
