## Read first (only these; use the line ranges)
- `crates/financi-db/src/queue.rs:1-105`: `UncategorizedGroup` (l.32) and `uncategorized_by_merchant` (l.46-105) — group type, cleaned-merchant grouping, hidden and empty-merchant exclusions, sort order. Below l.105 the file grew with `categorize_group_with_use`/`categorize_groups` (017); not needed here.
- `crates/financi-core/src/parse.rs:102-108`: `pub fn merchant` — merchant cleaning (text before a run of 2+ spaces, trimmed).
- `crates/financi-db/tests/perf_scale.rs:26-96` and `:235-256`: LARGE-seed perf pattern — `large_db()`, `timed`, `report`, `#[ignore = "… perf test: run with --release -- --ignored perf_"]`.
## Do
- In `queue.rs`, per AC1: `pub struct Suggestion { pub category_id: i64, pub score: f64, pub because: String }` and `pub fn suggest_categories(conn: &Connection) -> Result<HashMap<String, Suggestion>>` keyed by cleaned uncategorized merchant.
- Build an inverted index token → (category_id, weight) from categorized, non-hidden rows' cleaned merchants (AC1 tokens: lowercased alphanumeric, digits-only tokens and store numbers dropped; weight = how many transactions each categorized merchant has); score each uncategorized merchant (the set `uncategorized_by_merchant` produces) by weighted Jaccard over tokens; return the best category ≥ 0.5 with `because` = the best-matching categorized merchant; tie-break deterministically by category id.
- Re-export `Suggestion` and `suggest_categories` from the `pub use queue::{…}` block in `crates/financi-db/src/lib.rs:39-42`, like the other queue items.
- Tests in the existing inline `mod tests` (`queue.rs:254`), reusing its `child_category` and `add_tx` helpers: look-alike (`COFFEE SHOP A #12` gets the category of categorized `COFFEE SHOP A #3`), unrelated merchant gets none, tie-break, threshold (below 0.5 → none). One ignored perf test in `crates/financi-db/tests/perf_scale.rs` copying `perf_categorize_group_at_scale`: `suggest_categories` on `large_db()` under 200 ms.
## Constraints
- ~140 changed lines. Pure SQL reads; no schema change.
