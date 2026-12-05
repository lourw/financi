//! The "To categorize" queue (2.7): uncategorized transactions grouped by
//! cleaned merchant, and the action that categorizes a whole group at once.
//!
//! Uncategorized means `category_id IS NULL` — locked rows always carry a
//! category, so no lock check is needed. The group key is the *cleaned*
//! merchant ([`financi_core::parse::merchant`] over `description_raw`),
//! which SQL cannot compute, so the rows are grouped in Rust; fine at this
//! scale. Dates are stored as ISO `yyyy-mm-dd` strings, whose lexicographic
//! order matches chronological order, so min/max are plain string compares.
//!
//! [`categorize_group`] is the queue's action: it creates a rule via
//! [`add_rule`], which re-runs the rules (2.5) and categorizes the whole
//! group and everything else the rule matches (3.95: the rule's pattern
//! may be written by the user, not just the merchant name).
//! [`categorize_group_with_use`] is the same action carrying the fresh
//! rule-use counts (017). [`suggest_categories`] is the queue's helper (019):
//! it proposes a category for each uncategorized merchant by weighted token
//! similarity to the categorized ones.

use std::collections::HashMap;

use financi_core::parse::merchant;
use financi_core::rules::{CompiledPattern, validate_regex};
use rusqlite::Connection;

use crate::DbError;
use crate::Result;
use crate::categories::ensure_assignable;
use crate::rules::{RuleUse, add_rule, apply_new_rule, rule_use_stats};

/// One queue entry: every uncategorized transaction of one merchant.
/// `total_cents` is the signed sum (negative = money out), never absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncategorizedGroup {
    pub merchant: String,
    pub count: i64,
    pub total_cents: i64,
    pub first_date: String,
    pub last_date: String,
}

/// The uncategorized, unhidden transactions grouped by cleaned merchant,
/// sorted by count descending, ties by merchant ascending. Hidden rows
/// (`set_hidden`, 2.9) are left out like everywhere else. Rows whose cleaned
/// merchant is empty are left out: they cannot become a rule pattern
/// ([`add_rule`] rejects empty patterns), so the queue could offer no
/// action for them.
pub fn uncategorized_by_merchant(conn: &Connection) -> Result<Vec<UncategorizedGroup>> {
    let mut groups: HashMap<String, UncategorizedGroup> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT description_raw, amount_cents, posted_date
               FROM transactions
              WHERE category_id IS NULL AND hidden = 0",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (description_raw, amount_cents, posted_date) = row?;
            let merchant = merchant(&description_raw);
            if merchant.is_empty() {
                continue;
            }
            match groups.get_mut(&merchant) {
                Some(group) => {
                    group.count += 1;
                    group.total_cents += amount_cents;
                    if posted_date < group.first_date {
                        group.first_date = posted_date;
                    } else if posted_date > group.last_date {
                        group.last_date = posted_date;
                    }
                }
                None => {
                    groups.insert(
                        merchant,
                        UncategorizedGroup {
                            count: 1,
                            total_cents: amount_cents,
                            first_date: posted_date.clone(),
                            last_date: posted_date,
                            merchant: String::new(),
                        },
                    );
                }
            }
        }
    }
    let mut groups: Vec<UncategorizedGroup> = groups
        .into_iter()
        .map(|(name, mut group)| {
            group.merchant = name;
            group
        })
        .collect();
    groups.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.merchant.cmp(&b.merchant))
    });
    Ok(groups)
}

/// Choose a category for a whole queue group: create a rule and re-run
/// the rules, which categorizes every unlocked row the rule matches
/// (2.7, with the user-written pattern of 3.95). `pattern` is the rule's
/// pattern; `None` or whitespace-only means the group's merchant name as
/// a substring rule whatever `is_regex` says (2.7's behaviour), and any
/// other pattern is trimmed and added as given — a substring rule that
/// matches descriptions case-insensitively, or a regex rule when
/// `is_regex`. Refusals: a pattern that matches none of the group's
/// transactions (a typo must not leave the rows stuck in the queue while
/// adding a rule) errors with [`DbError::RuleDoesNotMatchMerchant`] and
/// adds nothing; the others are [`add_rule`]'s — empty pattern, invalid
/// regex, parent or unknown target category. Returns the new rule's id.
pub fn categorize_group(
    conn: &Connection,
    merchant: &str,
    pattern: Option<&str>,
    is_regex: bool,
    category_id: i64,
) -> Result<i64> {
    // A blank or absent pattern means "use the merchant": the merchant
    // name as a substring rule, whatever the regex switch says.
    let (pattern, is_regex) = match pattern.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => (p, is_regex),
        None => (merchant, false),
    };
    if pattern.is_empty() {
        return Err(DbError::EmptyRulePattern);
    }
    // Checked before the match test because `CompiledPattern` treats an
    // invalid regex as never-matching: without this a bad regex would
    // report "doesn't match" instead of `add_rule`'s regex error.
    if is_regex {
        validate_regex(pattern).map_err(|message| DbError::InvalidRulePattern {
            pattern: pattern.to_string(),
            message,
        })?;
    }
    if !pattern_matches_group(conn, merchant, &CompiledPattern::new(pattern, is_regex))? {
        return Err(DbError::RuleDoesNotMatchMerchant(merchant.to_string()));
    }
    add_rule(conn, pattern, is_regex, category_id)
}

/// [`categorize_group`] plus the fresh rule-use counts (the
/// [`crate::rules::add_rule_with_use`] shape of 3.55), so the queue's
/// reload takes the counts off the action instead of running its own
/// `rule_use_stats` scan afterwards (017 AC2). The counts are one full
/// [`rule_use_stats`] aggregate over the categorized database —
/// deliberately *not* folded into [`categorize_group`]: the queue
/// action's AC3 budget is the narrow rule apply alone, so the scan
/// stays opt-in.
pub fn categorize_group_with_use(
    conn: &Connection,
    merchant: &str,
    pattern: Option<&str>,
    is_regex: bool,
    category_id: i64,
) -> Result<(i64, HashMap<i64, RuleUse>)> {
    let rule_id = categorize_group(conn, merchant, pattern, is_regex, category_id)?;
    let rule_use = rule_use_stats(conn)?;
    Ok((rule_id, rule_use))
}

/// Bulk categorize (018 AC3): one merchant-name substring rule per
/// merchant in `merchants`, all written in a single transaction, like
/// the Rules page Move bar's [`crate::rules::move_rules`] is one
/// transaction for many rules. The target is validated once with
/// [`ensure_assignable`]; any refusal rolls back everything. Each
/// merchant gets its own name as a substring rule (`is_regex = 0`); a
/// merchant that already has that *identical* rule (same pattern, same
/// category) is skipped, never duplicated. After each inserted rule
/// [`apply_new_rule`] re-evaluates only the rows that pattern can change
/// (017's incremental apply — per rule in id order it stores exactly
/// what a full `reapply_rules` would), and [`crate::recurring::detect_recurring`] runs
/// once before the commit like every other rule-write site (v1.3).
/// `add_rule` is deliberately not used inside the transaction: its own
/// `unchecked_transaction` would issue a nested `BEGIN` and fail.
/// Returns the number of rules created.
pub fn categorize_groups(
    conn: &Connection,
    merchants: &[String],
    category_id: i64,
) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    ensure_assignable(&tx, category_id)?;
    let mut created = 0usize;
    for merchant in merchants {
        let merchant = merchant.trim();
        if merchant.is_empty() {
            return Err(DbError::EmptyRulePattern);
        }
        let identical: bool = tx.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM category_rules
                 WHERE pattern = ?1 AND is_regex = 0 AND category_id = ?2
             )",
            (merchant, category_id),
            |r| r.get(0),
        )?;
        if identical {
            continue;
        }
        tx.execute(
            "INSERT INTO category_rules (pattern, is_regex, category_id) VALUES (?1, 0, ?2)",
            (merchant, category_id),
        )?;
        apply_new_rule(&tx, tx.last_insert_rowid())?;
        created += 1;
    }
    crate::recurring::detect_recurring(&tx)?;
    tx.commit()?;
    Ok(created)
}

/// [`categorize_groups`] with a per-merchant target (019 AC4): one
/// merchant-name rule per `(merchant, category_id)` pair, all written
/// in a single transaction — the Accept-all-suggestions button's bulk
/// path. The transaction shape is the same one copied per pair: each
/// target is validated with [`ensure_assignable`] inside the
/// transaction, so any refusal rolls back everything; an empty trimmed
/// merchant is [`DbError::EmptyRulePattern`]; an already-identical rule
/// (same pattern, same category) is skipped, never duplicated; each
/// inserted rule re-evaluates only its own rows through
/// [`apply_new_rule`]; [`crate::recurring::detect_recurring`] runs once
/// before the commit. Returns the number of rules created.
pub fn categorize_merchants(conn: &Connection, pairs: &[(String, i64)]) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let mut created = 0usize;
    for (merchant, category_id) in pairs {
        ensure_assignable(&tx, *category_id)?;
        let merchant = merchant.trim();
        if merchant.is_empty() {
            return Err(DbError::EmptyRulePattern);
        }
        let identical: bool = tx.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM category_rules
                 WHERE pattern = ?1 AND is_regex = 0 AND category_id = ?2
             )",
            (merchant, category_id),
            |r| r.get(0),
        )?;
        if identical {
            continue;
        }
        tx.execute(
            "INSERT INTO category_rules (pattern, is_regex, category_id) VALUES (?1, 0, ?2)",
            (merchant, category_id),
        )?;
        apply_new_rule(&tx, tx.last_insert_rowid())?;
        created += 1;
    }
    crate::recurring::detect_recurring(&tx)?;
    tx.commit()?;
    Ok(created)
}

/// Does `pattern` match at least one of the group's transactions — the
/// same rows [`uncategorized_by_merchant`] groups (uncategorized, not
/// hidden, cleaned merchant equal)? The comparison runs in Rust because
/// the merchant is parsed, not stored — but SQL narrows the rows first
/// (017): every group row carries `merchant` as an exact substring of
/// its `description_raw` (`merchant()` only cuts text *out of* the
/// description), and `instr`/`lower` apply byte-wise to both sides, so
/// the containment survives non-ASCII text and the filter can never
/// drop a row the Rust check would accept. It is a superset, not a
/// second definition of the group: the check below still decides every
/// candidate.
fn pattern_matches_group(
    conn: &Connection,
    merchant: &str,
    pattern: &CompiledPattern,
) -> Result<bool> {
    let mut stmt = conn.prepare(
        "SELECT description_raw FROM transactions
          WHERE category_id IS NULL AND hidden = 0
            AND instr(lower(description_raw), lower(?1)) > 0",
    )?;
    let rows = stmt.query_map([merchant], |r| r.get::<_, String>(0))?;
    for row in rows {
        let description_raw = row?;
        if financi_core::parse::merchant(&description_raw) == merchant
            && pattern.is_match(&description_raw)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A category suggestion for one uncategorized merchant (019): the category
/// of the most similar categorized merchant, `score` in 0..=1 by weighted
/// token similarity, and `because` the name of the best-matching
/// categorized merchant behind the recommendation.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub category_id: i64,
    pub score: f64,
    pub because: String,
}

/// Suggestions weaker than this are dropped: too little token overlap to
/// trust (019 AC1).
const SUGGEST_MIN_SCORE: f64 = 0.5;

/// The similarity tokens of a merchant name: lowercased alphanumeric runs,
/// each kept once in first-appearance order, with digits-only tokens dropped
/// — those are store numbers (`#12`), which differ between branches of the
/// same chain and would sink every look-alike match.
fn similarity_tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() || word.chars().all(|c| c.is_numeric()) {
            continue;
        }
        if !tokens.iter().any(|t| t == word) {
            tokens.push(word.to_string());
        }
    }
    tokens
}

/// A categorized merchant in the similarity index (its weight already
/// summed into the per-category token weights).
struct IndexedMerchant {
    merchant: String,
    tokens: Vec<String>,
}

/// Suggestions for the uncategorized merchants [`uncategorized_by_merchant`]
/// lists: for each, the category whose categorized merchants share the most
/// tokens, by weighted Jaccard similarity.
///
/// The index is built from the categorized, unhidden transactions: every
/// cleaned merchant contributes its tokens with a weight of its transaction
/// count, summed per category and normalized by the category's heaviest
/// token, so frequent merchants count for more without a big category's
/// token soup swallowing the score (a single-merchant category is plain
/// Jaccard). The best category must reach [`SUGGEST_MIN_SCORE`]; ties break
/// by category id, and `because` is the single categorized merchant in the
/// winning category with the highest token overlap (ties: name ascending).
pub fn suggest_categories(conn: &Connection) -> Result<HashMap<String, Suggestion>> {
    // Categorized, unhidden transactions grouped by cleaned merchant and
    // category: (merchant, category) -> transaction count. The same cleaned
    // merchant in two categories is two entries; hidden rows are left out
    // like everywhere else.
    let mut weights: HashMap<(String, i64), i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT description_raw, category_id
               FROM transactions
              WHERE category_id IS NOT NULL AND hidden = 0",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (description_raw, category_id) = row?;
            let name = merchant(&description_raw);
            if name.is_empty() {
                continue;
            }
            *weights.entry((name, category_id)).or_insert(0) += 1;
        }
    }

    // Inverted index token -> candidate categories, summed token weights
    // per category, and the merchants per category for `because`.
    let mut token_categories: HashMap<String, Vec<i64>> = HashMap::new();
    let mut category_weights: HashMap<i64, HashMap<String, i64>> = HashMap::new();
    let mut category_merchants: HashMap<i64, Vec<IndexedMerchant>> = HashMap::new();
    for ((name, category_id), weight) in weights {
        let tokens = similarity_tokens(&name);
        if tokens.is_empty() {
            continue; // nothing to match on
        }
        let token_weights = category_weights.entry(category_id).or_default();
        for token in &tokens {
            *token_weights.entry(token.clone()).or_insert(0) += weight;
            let categories = token_categories.entry(token.clone()).or_default();
            if !categories.contains(&category_id) {
                categories.push(category_id);
            }
        }
        category_merchants
            .entry(category_id)
            .or_default()
            .push(IndexedMerchant {
                merchant: name,
                tokens,
            });
    }
    for merchants in category_merchants.values_mut() {
        merchants.sort_by(|a, b| a.merchant.cmp(&b.merchant)); // deterministic `because`
    }

    let mut suggestions = HashMap::new();
    for group in uncategorized_by_merchant(conn)? {
        let tokens = similarity_tokens(&group.merchant);
        if tokens.is_empty() {
            continue;
        }
        let mut candidates: Vec<i64> = Vec::new();
        for token in &tokens {
            if let Some(categories) = token_categories.get(token) {
                for category_id in categories {
                    if !candidates.contains(category_id) {
                        candidates.push(*category_id);
                    }
                }
            }
        }
        let mut best: Option<Suggestion> = None;
        for category_id in candidates {
            let token_weights = &category_weights[&category_id];
            let heaviest = token_weights.values().copied().max().unwrap_or(1).max(1) as f64;
            // Weighted Jaccard: the uncategorized merchant contributes 1
            // per token, the category contributes its normalized weight.
            // min(1, normalized) = normalized on shared tokens and
            // max(1, normalized) = 1 there, so the union starts at the
            // token count and only the category-only tokens add weight.
            let (mut shared, mut union) = (0.0, tokens.len() as f64);
            for (token, weight) in token_weights {
                let normalized = *weight as f64 / heaviest;
                if tokens.iter().any(|t| t == token) {
                    shared += normalized;
                } else {
                    union += normalized;
                }
            }
            let score = shared / union;
            let wins = match &best {
                None => true,
                Some(b) => score > b.score || (score == b.score && category_id < b.category_id),
            };
            if wins {
                best = Some(Suggestion {
                    category_id,
                    score,
                    because: String::new(),
                });
            }
        }
        if let Some(mut best) = best.filter(|s| s.score >= SUGGEST_MIN_SCORE) {
            best.because = best_matching_merchant(&category_merchants[&best.category_id], &tokens);
            suggestions.insert(group.merchant, best);
        }
    }
    Ok(suggestions)
}

/// The merchant in a scored category with the highest plain token Jaccard
/// against `tokens`; the list is name-sorted and the compare is strict, so
/// ties keep the first name.
fn best_matching_merchant(merchants: &[IndexedMerchant], tokens: &[String]) -> String {
    let mut best: Option<(f64, &str)> = None;
    for merchant in merchants {
        let shared = merchant
            .tokens
            .iter()
            .filter(|t| tokens.contains(t))
            .count();
        let only_here = merchant
            .tokens
            .iter()
            .filter(|t| !tokens.contains(t))
            .count();
        let score = shared as f64 / (tokens.len() + only_here) as f64;
        if best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, &merchant.merchant));
        }
    }
    best.expect("a scored category has at least one merchant")
        .1
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DbError;
    use crate::categories::{create_child, create_parent};
    use crate::open_in_memory;
    use financi_core::{AccountKind, CategoryKind};

    fn child_category(conn: &Connection, name: &str) -> i64 {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let parent = create_parent(
            conn,
            &format!(
                "Parent{}",
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ),
            CategoryKind::Expense,
        )
        .unwrap();
        create_child(conn, parent, name).unwrap()
    }

    /// An uncategorized (unlocked, `category_id NULL`) transaction.
    fn add_tx(conn: &Connection, description: &str, amount_cents: i64, posted_date: &str) -> i64 {
        let account = crate::create_account(
            conn,
            "amex",
            &uuid::Uuid::new_v4().to_string(),
            AccountKind::CreditCard,
        )
        .unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'activity.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 1)",
            [account],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                       posted_date, amount_cents, description_raw)
             VALUES (?1, ?2, 0, X'00', ?3, ?4, ?5, ?6)",
            (
                account,
                import,
                uuid::Uuid::new_v4().to_string(),
                posted_date,
                amount_cents,
                description,
            ),
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn category_of(conn: &Connection, id: i64) -> Option<i64> {
        conn.query_row(
            "SELECT category_id FROM transactions WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn groups_by_cleaned_merchant_with_signed_sums_and_dates() {
        let conn = open_in_memory().unwrap();
        add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        add_tx(&conn, "COFFEE    NEW WEST", 150, "2026-10-05");
        add_tx(&conn, "COFFEE    BURNABY", -200, "2026-11-02");
        add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        assert_eq!(
            uncategorized_by_merchant(&conn).unwrap(),
            vec![
                UncategorizedGroup {
                    merchant: "COFFEE".into(),
                    count: 3,
                    total_cents: -500,
                    first_date: "2026-10-05".into(),
                    last_date: "2026-11-02".into(),
                },
                UncategorizedGroup {
                    merchant: "BISTRO".into(),
                    count: 1,
                    total_cents: -3000,
                    first_date: "2026-10-20".into(),
                    last_date: "2026-10-20".into(),
                },
            ],
            "different raw descriptions clean to one merchant; refund nets in"
        );
    }

    #[test]
    fn sorted_by_count_then_merchant() {
        let conn = open_in_memory().unwrap();
        for date in ["2026-10-01", "2026-10-02"] {
            add_tx(&conn, "COFFEE  X", -100, date);
            add_tx(&conn, "AMAZON.COM  SEATTLE", -1000, date);
        }
        add_tx(&conn, "BISTRO  X", -100, "2026-10-03");
        add_tx(&conn, "DELI  X", -100, "2026-10-04");

        assert_eq!(
            uncategorized_by_merchant(&conn)
                .unwrap()
                .into_iter()
                .map(|g| g.merchant)
                .collect::<Vec<_>>(),
            ["AMAZON.COM", "COFFEE", "BISTRO", "DELI"],
            "count desc, merchant asc on ties"
        );
    }

    #[test]
    fn categorized_rows_are_left_out() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let categorized = add_tx(&conn, "COFFEE  X", -100, "2026-10-01");
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (cat, categorized),
        )
        .unwrap();
        add_tx(&conn, "COFFEE  Y", -200, "2026-10-02");

        let groups = uncategorized_by_merchant(&conn).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].count, 1);
    }

    #[test]
    fn empty_cleaned_merchants_are_skipped() {
        let conn = open_in_memory().unwrap();
        add_tx(&conn, "   ", -100, "2026-10-01");
        add_tx(&conn, "", -100, "2026-10-02");
        add_tx(&conn, "DELI  X", -100, "2026-10-03");

        let groups = uncategorized_by_merchant(&conn).unwrap();
        assert_eq!(
            groups
                .iter()
                .map(|g| g.merchant.as_str())
                .collect::<Vec<_>>(),
            ["DELI"]
        );
    }

    #[test]
    fn categorize_group_creates_a_rule_and_categorizes_the_group() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let first = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        let twin = add_tx(&conn, "COFFEE    NEW WEST", -350, "2026-11-02");
        let bistro = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        let rule = categorize_group(&conn, "COFFEE", None, false, cat).unwrap();
        assert!(rule > 0, "the new rule's id");
        assert_eq!(
            crate::rules::list_rules(&conn)
                .unwrap()
                .iter()
                .map(|r| r.pattern.as_str())
                .collect::<Vec<_>>(),
            ["COFFEE"],
            "a substring rule on the group's merchant"
        );
        assert_eq!(category_of(&conn, first), Some(cat));
        assert_eq!(category_of(&conn, twin), Some(cat), "the whole group");
        assert_eq!(category_of(&conn, bistro), None, "non-matches stay");
        assert!(
            uncategorized_by_merchant(&conn)
                .unwrap()
                .iter()
                .all(|g| g.merchant != "COFFEE"),
            "the group leaves the queue"
        );
    }

    #[test]
    fn categorize_group_refusals() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let parent = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        add_tx(&conn, "COFFEE  X", -100, "2026-10-01");

        assert!(matches!(
            categorize_group(&conn, "COFFEE", None, false, parent).unwrap_err(),
            DbError::ParentCategoryNotAssignable(name) if name == "Home"
        ));
        assert!(matches!(
            categorize_group(&conn, "COFFEE", None, false, 999).unwrap_err(),
            DbError::UnknownCategory(999)
        ));
        assert!(matches!(
            categorize_group(&conn, "", None, false, cat).unwrap_err(),
            DbError::EmptyRulePattern
        ));
        assert!(
            crate::rules::list_rules(&conn).unwrap().is_empty(),
            "refusals create no rule"
        );
        assert_eq!(category_of(&conn, first_id(&conn)), None);
    }

    fn first_id(conn: &Connection) -> i64 {
        conn.query_row("SELECT id FROM transactions ORDER BY id LIMIT 1", [], |r| {
            r.get(0)
        })
        .unwrap()
    }

    // -- 3.95: the rule pattern the user writes while categorizing.

    /// A blank pattern — absent, empty or whitespace — means the merchant
    /// name as a substring rule, today's behaviour.
    #[test]
    fn blank_patterns_add_the_merchant_name_rule() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let coffee = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        let deli = add_tx(&conn, "DELI    VANCOUVER", -800, "2026-11-01");
        let bistro = add_tx(&conn, "BISTRO    WEST", -900, "2026-11-02");

        categorize_group(&conn, "COFFEE", None, false, cat).unwrap();
        categorize_group(&conn, "DELI", Some("  "), false, cat).unwrap();
        categorize_group(&conn, "BISTRO", Some(""), false, cat).unwrap();

        assert_eq!(
            crate::rules::list_rules(&conn)
                .unwrap()
                .into_iter()
                .map(|r| (r.pattern, r.is_regex))
                .collect::<Vec<_>>(),
            vec![
                ("COFFEE".to_string(), false),
                ("DELI".to_string(), false),
                ("BISTRO".to_string(), false),
            ],
            "each blank form added its merchant's name as a substring rule"
        );
        assert_eq!(category_of(&conn, coffee), Some(cat));
        assert_eq!(category_of(&conn, deli), Some(cat));
        assert_eq!(category_of(&conn, bistro), Some(cat));
    }

    /// User follow-up (2026-11-15): a blank pattern is the merchant name
    /// even with the regex switch on.
    #[test]
    fn a_blank_pattern_with_the_switch_on_adds_the_merchant_substring_rule() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let row = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");

        categorize_group(&conn, "COFFEE", Some("   "), true, cat).unwrap();

        let rules = crate::rules::list_rules(&conn).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].pattern, "COFFEE");
        assert!(
            !rules[0].is_regex,
            "the switch is ignored for the merchant rule"
        );
        assert_eq!(category_of(&conn, row), Some(cat));
    }

    /// A shorter written pattern replaces the merchant name, and every
    /// queue row it matches — other merchants' rows included — leaves the
    /// queue with it.
    #[test]
    fn a_written_pattern_categorizes_every_row_it_matches() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let a = add_tx(&conn, "CAFENZO    VANCOUVER BC", -450, "2026-10-31");
        let b = add_tx(&conn, "CAFENZO    BURNABY", -550, "2026-11-01");
        let c = add_tx(&conn, "CAFENZO EXPRESS  SEATTLE", -650, "2026-11-02");
        let other = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        let rule = categorize_group(&conn, "CAFENZO", Some(" cafenzo "), false, cat).unwrap();
        assert!(rule > 0);
        let rules = crate::rules::list_rules(&conn).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].pattern, "cafenzo", "the pattern is stored trimmed");
        assert!(!rules[0].is_regex);
        for id in [a, b, c] {
            assert_eq!(
                category_of(&conn, id),
                Some(cat),
                "every row the pattern matches is categorized"
            );
        }
        assert_eq!(category_of(&conn, other), None, "non-matches stay");
        assert_eq!(
            uncategorized_by_merchant(&conn)
                .unwrap()
                .iter()
                .map(|g| g.merchant.as_str())
                .collect::<Vec<_>>(),
            ["BISTRO"],
            "both merchants the pattern caught leave the queue"
        );
    }

    /// A typo'd pattern that matches none of the group's rows is refused,
    /// so it can't leave the rows stuck in the queue while adding a rule.
    #[test]
    fn a_non_matching_pattern_errors_and_adds_no_rule() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let row = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");

        let err = categorize_group(&conn, "COFFEE", Some("TEA LEAF"), false, cat).unwrap_err();
        assert!(
            matches!(&err, DbError::RuleDoesNotMatchMerchant(m) if m == "COFFEE"),
            "{err}"
        );
        assert!(
            crate::rules::list_rules(&conn).unwrap().is_empty(),
            "a refused write adds no rule"
        );
        assert_eq!(category_of(&conn, row), None, "and categorizes nothing");
    }

    /// A regex pattern is added as a regex rule and categorizes the rows
    /// it matches — inside the group and in other merchants' groups; the
    /// group rows it misses stay in the queue.
    #[test]
    fn a_regex_pattern_adds_a_regex_rule() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let store = add_tx(&conn, "TIM HORTONS  VANCOUVER BC", -450, "2026-10-31");
        let outlet = add_tx(&conn, "TIM HORTONS  BURNABY REG 12", -550, "2026-11-01");
        let other = add_tx(
            &conn,
            "TIM HORTONS EXPRESS  REG 34 CALGARY",
            -650,
            "2026-11-02",
        );
        let bistro = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        categorize_group(&conn, "TIM HORTONS", Some(r"REG \d+"), true, cat).unwrap();

        let rules = crate::rules::list_rules(&conn).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].pattern, r"REG \d+");
        assert!(rules[0].is_regex, "added as a regex rule");
        assert_eq!(category_of(&conn, outlet), Some(cat));
        assert_eq!(
            category_of(&conn, other),
            Some(cat),
            "another merchant's matching row"
        );
        assert_eq!(
            category_of(&conn, store),
            None,
            "the group row it misses stays"
        );
        assert_eq!(category_of(&conn, bistro), None);
        assert!(
            uncategorized_by_merchant(&conn)
                .unwrap()
                .iter()
                .all(|g| g.merchant != "TIM HORTONS EXPRESS"),
            "the caught group is fully categorized and gone"
        );
    }

    /// An invalid regex fails with `add_rule`'s existing error — not the
    /// doesn't-match error — and adds nothing.
    #[test]
    fn an_invalid_regex_errors_and_adds_nothing() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let row = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");

        let err = categorize_group(&conn, "COFFEE", Some("(unclosed"), true, cat).unwrap_err();
        assert!(
            matches!(&err, DbError::InvalidRulePattern { pattern, .. } if pattern == "(unclosed"),
            "{err}"
        );
        assert!(crate::rules::list_rules(&conn).unwrap().is_empty());
        assert_eq!(category_of(&conn, row), None);
    }

    /// 017 AC2: `categorize_group_with_use` returns the fresh counts —
    /// the queue's reload takes them off the action instead of scanning
    /// again. The expectations are written out by hand rather than
    /// compared to another `rule_use_stats` call: a map computed *before*
    /// the categorize (the new rule absent), or carrying only the new
    /// rule, fails just as loudly as a wrong total.
    #[test]
    fn categorize_group_with_use_matches_rule_use_stats() {
        let conn = open_in_memory().unwrap();
        let coffee = child_category(&conn, "Coffee");
        let dining = child_category(&conn, "Dining");
        add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        add_tx(&conn, "COFFEE    NEW WEST", 150, "2026-11-02");
        // An older rule that decided a row, so the map holds more than
        // the new rule's entry.
        add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");
        let bistro_rule = categorize_group(&conn, "BISTRO", None, false, dining).unwrap();

        let (rule, rule_use) =
            categorize_group_with_use(&conn, "COFFEE", None, false, coffee).unwrap();
        assert!(rule > 0 && rule != bistro_rule, "the new rule's id");
        assert_eq!(
            rule_use.get(&rule),
            Some(&crate::rules::RuleUse {
                count: 2,
                total_cents: -300,
            }),
            "the new rule already counts its group (refund nets in)"
        );
        assert_eq!(
            rule_use.get(&bistro_rule),
            Some(&crate::rules::RuleUse {
                count: 1,
                total_cents: -3000,
            }),
            "the older rule's counts ride along"
        );
        assert_eq!(
            rule_use.len(),
            2,
            "exactly the two rules that decided rows — no stale or extra entries"
        );
    }

    /// 017 AC3: the queue action writes only the rows the new rule matches
    /// — an UPDATE trigger on `transactions` counts every row the write
    /// touches. Non-matching and locked rows stay out of the count.
    #[test]
    fn categorize_group_writes_only_matching_rows() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let group = [
            add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31"),
            add_tx(&conn, "COFFEE    NEW WEST", -350, "2026-11-02"),
        ];
        let outsider = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");
        let locked = add_tx(&conn, "COFFEE LOCKED", -100, "2026-10-21");
        conn.execute(
            "UPDATE transactions SET category_locked = 1, category_id = ?1 WHERE id = ?2",
            (cat, locked),
        )
        .unwrap();

        // Counter armed after the setup writes, so it counts only the
        // categorize itself.
        conn.execute_batch(
            "CREATE TABLE tx_updates (n INTEGER NOT NULL);
             INSERT INTO tx_updates VALUES (0);
             CREATE TRIGGER count_tx_updates BEFORE UPDATE ON transactions BEGIN
                 UPDATE tx_updates SET n = n + 1;
             END;",
        )
        .unwrap();

        categorize_group(&conn, "COFFEE", None, false, cat).unwrap();

        let written: i64 = conn
            .query_row("SELECT n FROM tx_updates", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            written,
            group.len() as i64,
            "only the group's two rows were written"
        );
        for id in group {
            assert_eq!(category_of(&conn, id), Some(cat));
        }
        assert_eq!(
            category_of(&conn, outsider),
            None,
            "the BISTRO row was not touched"
        );
    }

    /// The SQL pre-filter of the group check applies `lower` byte-wise on
    /// both sides, so a merchant with non-ASCII bytes — which SQLite's
    /// ASCII-only `lower` does not fold — still finds its rows.
    #[test]
    fn categorize_group_matches_non_ascii_merchant() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Coffee");
        let row = add_tx(&conn, "CAFÉ  ARTERA  TORONTO", -525, "2026-10-30");

        categorize_group(&conn, "CAFÉ", None, false, cat).unwrap();
        assert_eq!(category_of(&conn, row), Some(cat));
    }

    // -- 018 AC3: the queue's bulk categorize (checkboxes + one call).

    #[test]
    fn categorize_groups_categorizes_three_merchants_in_one_call() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Bulk");
        let coffee = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        let bistro = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");
        let grocer = add_tx(&conn, "GROCERY  METROTOWN", -7500, "2026-11-01");
        let stayed = add_tx(&conn, "HOTEL  DOWNTOWN", -12000, "2026-11-04");

        let created = categorize_groups(
            &conn,
            &["COFFEE".into(), "BISTRO".into(), "GROCERY".into()],
            cat,
        )
        .unwrap();
        assert_eq!(created, 3, "one rule per merchant");
        assert_eq!(category_of(&conn, coffee), Some(cat));
        assert_eq!(category_of(&conn, bistro), Some(cat));
        assert_eq!(category_of(&conn, grocer), Some(cat));
        assert_eq!(category_of(&conn, stayed), None, "unchecked merchants stay");

        let listed = crate::rules::list_rules(&conn).unwrap();
        let rules: Vec<(&str, bool, i64)> = listed
            .iter()
            .map(|r| (r.pattern.as_str(), r.is_regex, r.category_id))
            .collect();
        assert_eq!(
            rules,
            [
                ("COFFEE", false, cat),
                ("BISTRO", false, cat),
                ("GROCERY", false, cat),
            ],
            "one substring rule per merchant, each named after its own merchant"
        );
    }

    #[test]
    fn categorize_groups_skips_identical_rules() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Bulk");
        add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        categorize_group(&conn, "COFFEE", None, false, cat).unwrap();
        let bistro = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        let created = categorize_groups(&conn, &["COFFEE".into(), "BISTRO".into()], cat).unwrap();
        assert_eq!(created, 1, "COFFEE already has the identical rule");
        assert_eq!(category_of(&conn, bistro), Some(cat));
        assert_eq!(
            crate::rules::list_rules(&conn).unwrap().len(),
            2,
            "no duplicate rule was written"
        );

        // The same pattern for a different category is not the identical rule.
        let other = child_category(&conn, "Other");
        let created = categorize_groups(&conn, &["COFFEE".into()], other).unwrap();
        assert_eq!(created, 1, "a different target is a different rule");
    }

    #[test]
    fn categorize_groups_refusal_rolls_back_everything() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Bulk");
        let parent = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let coffee = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        let bistro = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        assert!(matches!(
            categorize_groups(&conn, &["COFFEE".into(), "BISTRO".into()], parent).unwrap_err(),
            DbError::ParentCategoryNotAssignable(name) if name == "Home"
        ));
        assert!(
            crate::rules::list_rules(&conn).unwrap().is_empty(),
            "the refusal wrote no rules"
        );
        assert_eq!(category_of(&conn, coffee), None);
        assert_eq!(category_of(&conn, bistro), None);

        // The refused database is unchanged and still usable.
        assert_eq!(
            categorize_groups(&conn, &["COFFEE".into(), "BISTRO".into()], cat).unwrap(),
            2
        );
        assert_eq!(category_of(&conn, coffee), Some(cat));
    }

    // -- 019 AC4: the accept-all bulk path (per-merchant targets).

    #[test]
    fn categorize_merchants_categorizes_each_pair_in_one_call() {
        let conn = open_in_memory().unwrap();
        let groceries = child_category(&conn, "Groceries");
        let dining = child_category(&conn, "Dining");
        let coffee1 = add_tx(&conn, "COFFEE SHOP A #12 VANCOUVER", -300, "2026-10-31");
        let coffee2 = add_tx(&conn, "COFFEE SHOP A #12 VANCOUVER", -350, "2026-11-01");
        let cafe = add_tx(&conn, "CORNER CAFE #7    VANCOUVER", -900, "2026-11-02");
        let stayed = add_tx(&conn, "HOTEL  DOWNTOWN", -12000, "2026-11-04");

        let created = categorize_merchants(
            &conn,
            &[
                ("COFFEE SHOP A #12".into(), groceries),
                ("CORNER CAFE #7".into(), dining),
            ],
        )
        .unwrap();
        assert_eq!(created, 2, "one rule per merchant");
        assert_eq!(category_of(&conn, coffee1), Some(groceries));
        assert_eq!(category_of(&conn, coffee2), Some(groceries));
        assert_eq!(category_of(&conn, cafe), Some(dining));
        assert_eq!(category_of(&conn, stayed), None, "unlisted merchants stay");

        let listed = crate::rules::list_rules(&conn).unwrap();
        let rules: Vec<(&str, bool, i64)> = listed
            .iter()
            .map(|r| (r.pattern.as_str(), r.is_regex, r.category_id))
            .collect();
        assert_eq!(
            rules,
            [
                ("COFFEE SHOP A #12", false, groceries),
                ("CORNER CAFE #7", false, dining),
            ],
            "one substring rule per merchant, each named after its own \
             merchant and targeting its own category"
        );
    }

    #[test]
    fn categorize_merchants_refusal_rolls_back_everything() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn, "Bulk");
        let parent = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let coffee = add_tx(&conn, "COFFEE    VANCOUVER BC", -450, "2026-10-31");
        let bistro = add_tx(&conn, "BISTRO  VANCOUVER", -3000, "2026-10-20");

        // The first pair is fine; the second names a parent — the whole
        // call must write nothing, including the first pair's rule.
        assert!(matches!(
            categorize_merchants(
                &conn,
                &[("COFFEE".into(), cat), ("BISTRO".into(), parent)],
            )
            .unwrap_err(),
            DbError::ParentCategoryNotAssignable(name) if name == "Home"
        ));
        assert!(
            crate::rules::list_rules(&conn).unwrap().is_empty(),
            "the refusal wrote no rules"
        );
        assert_eq!(category_of(&conn, coffee), None);
        assert_eq!(category_of(&conn, bistro), None);
    }

    /// File a transaction under a category directly (bypassing rules).
    fn categorize(conn: &Connection, id: i64, category: i64) {
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (category, id),
        )
        .unwrap();
    }

    #[test]
    fn suggests_the_category_of_a_look_alike_merchant() {
        let conn = open_in_memory().unwrap();
        let coffee = child_category(&conn, "Coffee");
        let deli = child_category(&conn, "Deli");
        for date in ["2026-10-01", "2026-10-08"] {
            let id = add_tx(&conn, "COFFEE SHOP A #3    VANCOUVER", -300, date);
            categorize(&conn, id, coffee);
        }
        categorize(
            &conn,
            add_tx(&conn, "SUBWAY CLUB    TORONTO", -900, "2026-10-02"),
            deli,
        );
        // The look-alike (different store number) and a digit-heavy variant
        // whose match only works because digits-only tokens are dropped.
        add_tx(&conn, "COFFEE SHOP A #12    BURNABY", -400, "2026-11-01");
        add_tx(&conn, "COFFEE SHOP 123 456    SURREY", -425, "2026-11-03");
        // Unrelated uncategorized merchant…
        add_tx(
            &conn,
            "HOTROCK QUARRY MUSEUM    WHISTLER",
            -50,
            "2026-11-02",
        );
        // …whose only look-alike is hidden, so it stays uncategorized-suggested.
        let hidden = add_tx(&conn, "HOTROCK QUARRY MUSEUM #2    X", -60, "2026-10-03");
        conn.execute(
            "UPDATE transactions SET category_id = ?1, hidden = 1 WHERE id = ?2",
            (deli, hidden),
        )
        .unwrap();

        let suggestions = suggest_categories(&conn).unwrap();
        let look_alike = &suggestions["COFFEE SHOP A #12"];
        assert_eq!(look_alike.category_id, coffee);
        assert!(look_alike.score >= 0.5, "score {}", look_alike.score);
        assert_eq!(look_alike.because, "COFFEE SHOP A #3");
        let mut keys: Vec<&String> = suggestions.keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            ["COFFEE SHOP 123 456", "COFFEE SHOP A #12"],
            "store numbers and digit tokens drop out; the unrelated merchant \
             and the hidden look-alike leave no suggestion"
        );
    }

    #[test]
    fn threshold_is_inclusive_at_half() {
        let conn = open_in_memory().unwrap();
        let coffee = child_category(&conn, "Coffee");
        categorize(
            &conn,
            add_tx(&conn, "COFFEE SHOP A #3    VANCOUVER", -300, "2026-10-01"),
            coffee,
        );
        add_tx(&conn, "COFFEE SHOP XY    X", -100, "2026-11-01"); // 2 of 4 tokens: 0.5
        add_tx(&conn, "COFFEE SHOP XY ZW    X", -100, "2026-11-02"); // 2 of 5: 0.4

        let suggestions = suggest_categories(&conn).unwrap();
        assert_eq!(
            suggestions.keys().collect::<Vec<_>>(),
            ["COFFEE SHOP XY"],
            "exactly 0.5 suggests, below it does not"
        );
        assert_eq!(suggestions["COFFEE SHOP XY"].score, 0.5);
    }

    #[test]
    fn ties_break_by_category_id() {
        let conn = open_in_memory().unwrap();
        let first = child_category(&conn, "First");
        let second = child_category(&conn, "Second");
        // Two categorized merchants that tokenize identically (store numbers
        // dropped) but sit in different categories: both score 1.0.
        categorize(
            &conn,
            add_tx(&conn, "TWIN STORE #9    A", -100, "2026-10-01"),
            second,
        );
        categorize(
            &conn,
            add_tx(&conn, "TWIN STORE #8    B", -100, "2026-10-02"),
            first,
        );
        add_tx(&conn, "TWIN STORE #7    C", -100, "2026-11-01");

        let suggestions = suggest_categories(&conn).unwrap();
        assert_eq!(
            suggestions["TWIN STORE #7"].category_id,
            first.min(second),
            "equal scores pick the lower category id, whatever the insertion order"
        );
    }
}
