## Read first (only these; use the line ranges)
- `crates/financi/src/ui/categories/mod.rs:180-200`, `:400-435`: state, `visible_rules`
- `crates/financi/src/ui/categories/render.rs:40-220`: tree items, rule list setup, `rule_sizes`
- `crates/financi/src/ui/rules/list.rs:191-222`: fingerprint cache pattern to copy (3.85 `rules_items_mut`; its fingerprint tuple clones a `String` alongside the bools — same shape as the caches below)
## Do
- Fingerprinted caches for tree items and `(selected, rules_gen, filter) -> Rc<Vec<Rule>> + sizes`; `#[cfg(test)]` counters.
## Verify
- Add `categories_scroll_does_not_rebuild` in `crates/financi/src/ui/tests/categories/tree.rs`.
- Full gate.
## Constraints
- ~130 changed lines.
