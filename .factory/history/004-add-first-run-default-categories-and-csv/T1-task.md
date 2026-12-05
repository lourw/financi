## Goal
Starter pack data and the plan/apply backend.
## Read first (only these; use the line ranges)
- `crates/financi-db/src/categories.rs` (grep `pub fn`): create/find categories, tree
- `crates/financi-db/src/rules.rs:34-54` `validate_rule` (add_rule's validation: non-empty pattern, valid regex, child target); `:72-94` `add_rule` (the v1.3 rule-write pattern: insert → apply → `detect_recurring` → commit); `:197-208` `reapply_rules`
- `plan.md` → grep `Default categories and rules` for the intended category list
## Do
- `crates/financi-db/data/starter_pack.toml` (or `.txt` lines `Parent > Child | PATTERN`): ~15 parents with subcategories, ~150 substring patterns for common Canadian merchants (LOBLAWS, NO FRILLS, METRO, SOBEYS, SAFEWAY, COSTCO, SHOPPERS DRUG, PRESTO, COMPASS, UBER, LYFT, PETRO-CANADA, ESSO, SHELL, ROGERS, BELL, TELUS, FIDO, HYDRO, ENBRIDGE, NETFLIX, SPOTIFY, TIM HORTONS, STARBUCKS, MCDONALD'S, AMAZON, CANADIAN TIRE, IKEA, …), `include_str!`-ed.
- `plan_starter_pack(conn) -> StarterPlan { rules: Vec<PlannedRule>, new_categories: Vec<(String, String)>, would_categorize: usize }` (name match case-insensitive parent › child; skip existing patterns; count uncategorized unlocked rows each new rule would win).
- `apply_starter_pack(conn, &plan, create_missing)`: one transaction, insert, `reapply_rules` once, then `crate::recurring::detect_recurring` before commit — v1.3 convention: every rule-write site runs detection in-txn because `reapply_rules` deliberately does not (it is standalone, used by perf benches); see `rules.rs:88-91`.
## Verify
- Tests: plan maps onto existing names, apply twice adds nothing, locked rows untouched, `create_missing=false` skips rules for missing categories, demo import with pack categorizes ≥ 60 % of rows.
## Constraints
- ~150 changed lines plus the data file (not counted).
