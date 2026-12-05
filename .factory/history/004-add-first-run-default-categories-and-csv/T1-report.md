Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/data/starter_pack.txt`: new curated data file, one `Parent > Child | PATTERN` line per rule (`#` comments allowed) — 14 parent categories with 2-4 subcategories each and 154 case-insensitive substring patterns for common Canadian merchants (LOBLAW, NO FRILLS, COSTCO, TIM HORTON, PETRO-CANADA, PRESTO, TRANSLINK, ROGERS, HYDRO, ENBRIDGE, NETFLIX, SPOTIFY, AMAZON, CANADIAN TIRE, IKEA, …), including the demo-fixture merchants (FRESHMART, BEANERY, STREAMFLIX, NOODLE, BLUE DOOR, ZIPRIDE, TRANSLINK, EVERYTHING STORE) so a first demo import lands categorized. `include_str!`-ed.
- `crates/financi-db/src/starter_pack.rs`: new module. `parse_pack` (skips blanks/malformed lines), `plan_starter_pack` → `StarterPlan { rules, new_categories, would_categorize }`: maps each pack category onto an existing child by case-insensitive parent › child name, skips patterns already in `category_rules` (any case) and pack duplicates, and counts uncategorized unlocked visible rows a planned rule wins by compiling existing + planned rules together (planned ids above the current max). `apply_starter_pack(conn, &plan, create_missing)`: one `unchecked_transaction`; creates missing parents/children (expense kind) only when `create_missing`, skips rules whose target is missing or no longer assignable, re-checks patterns at write time (idempotent even with a stale plan), then `reapply_rules` once and `recurring::detect_recurring` before commit only if rules were inserted (v1.3 rule-write convention).
- `crates/financi-db/src/lib.rs`: `pub mod starter_pack` + re-exports.
## Tests
- `pack_data_is_well_shaped` in `crates/financi-db/tests/starter_pack.rs`: the data file parses to >= 140 rules across >= 14 parents, no empty patterns.
- `plan_maps_pack_onto_existing_categories`: created Groceries > Supermarkets / Restaurants > Coffee are matched by name (rule `category_id` points at them), not listed in `new_categories`; unmapped parents are; `would_categorize` counts exactly the 2 matching uncategorized rows.
- `plan_skips_patterns_that_already_exist`: an existing `loblaw` rule (lowercase) suppresses the pack's `LOBLAW`.
- `apply_creates_categories_and_twice_adds_nothing`: apply creates the tree, categorizes every row; a second plan is empty and re-applying the stale plan adds zero rules.
- `apply_without_create_missing_skips_rules_for_missing_categories`: zero rules inserted, zero categories created, rows stay uncategorized.
- `apply_never_touches_locked_rows`: a `set_category`-locked row keeps its manual category and lock; an unlocked sibling follows the new rules.
- `demo_import_with_pack_categorizes_most_rows`: demo fixture + pack categorizes 100/101 rows (>= 60% AC).
## Follow-ups
- New categories are always created with kind `expense`; the data format has no kind marker. If T2/the spec later wants income or transfer parents, extend the line format (e.g. a kind prefix) — plan/apply would need it threaded through `resolve_or_create`.
- `would_categorize` counts rows won by rules whose category is missing even when `create_missing=false` (preview semantics for the T2 dialog); if the dialog should show the apply-accurate number, filter those out at plan time.
- `factory fmt` is not a subcommand of this repo's factory build; I applied the gate log's rustfmt diffs manually (CLAUDE.md / the brief both name `factory fmt`).
