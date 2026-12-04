## Read first (only these; use the line ranges)
- `crates/financi/src/ui/queue.rs:453-557` (`categorize_merchant`)
- `crates/financi/src/ui/queue.rs:160-205` (`apply` — the queue's snapshot hook; note its `groups_gen` bump)
- `crates/financi/src/ui/catalog.rs:395-475`: `reload_full` and change-domain handling
- `crates/financi-db/src/worker.rs:230-260`: `QueryLog` (debug query log for tests)
- `crates/financi/src/ui/tests/reloads.rs`: reload-scope test pattern
## Do
- Use `categorize_group_with_use`; push the returned counts into the Catalog's rule-use cache; emit a narrower change (e.g. new `Domains::CATEGORIZE` or `RULES_TX` with a flag) so hidden pages mark dirty instead of reloading now; the queue reloads its groups only.
- 011 T2 virtualized the queue's list on a generation counter: every path that replaces `self.groups` bumps `self.groups_gen` (optimistic removal `queue.rs:501`, rollback `queue.rs:539`, `apply` `queue.rs:168`). The narrow reload must keep this up — bump the generation (or land the groups through `apply`) so the list items and summary rebuild off the reloaded groups.
- Test `categorize_reloads_only_the_queue_and_counts` in `crates/financi/src/ui/tests/reloads.rs`.
## Constraints
- ~120 changed lines.
