//! Storage for category rules (table `category_rules`): CRUD plus
//! validation-on-save. The matching semantics live in
//! [`financi_core::rules`]; a rule targets a child category, enforced here
//! with [`ensure_assignable`]. Edits and deletes re-run all rules over the
//! unlocked transactions ([`reapply_rules`]) in the same SQL transaction
//! as the rule change; a create re-evaluates only the rows the new pattern
//! matches ([`apply_new_rule`], 017).

use std::collections::{HashMap, HashSet};

use financi_core::rules::{CompiledPattern, CompiledRules, Rule, validate_regex};
use rusqlite::{Connection, OptionalExtension, params};

use crate::categories::ensure_assignable;
use crate::{DbError, Result};

fn fetch_rule(conn: &Connection, id: i64) -> Result<Rule> {
    conn.query_row(
        "SELECT id, pattern, is_regex, category_id FROM category_rules WHERE id = ?1",
        [id],
        |r| {
            Ok(Rule {
                id: r.get(0)?,
                pattern: r.get(1)?,
                is_regex: r.get(2)?,
                category_id: r.get(3)?,
            })
        },
    )
    .optional()?
    .ok_or(DbError::UnknownRule(id))
}

/// Shared validation for add and update: non-empty pattern (trimmed), a
/// valid regex when `is_regex`, and a child target category.
fn validate_rule(
    conn: &Connection,
    pattern: &str,
    is_regex: bool,
    category_id: i64,
) -> Result<String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err(DbError::EmptyRulePattern);
    }
    if is_regex {
        validate_regex(pattern).map_err(|message| DbError::InvalidRulePattern {
            pattern: pattern.to_string(),
            message,
        })?;
    }
    ensure_assignable(conn, category_id)?;
    Ok(pattern.to_string())
}

/// All rules, oldest first (by id). Feed straight to
/// [`financi_core::rules::pick_category`].
pub fn list_rules(conn: &Connection) -> Result<Vec<Rule>> {
    let mut stmt =
        conn.prepare("SELECT id, pattern, is_regex, category_id FROM category_rules ORDER BY id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Rule {
            id: r.get(0)?,
            pattern: r.get(1)?,
            is_regex: r.get(2)?,
            category_id: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Create a rule targeting the child category `category_id`. Returns its
/// id. Rejects empty patterns, invalid regex patterns and parent targets.
///
/// 017 (AC1): adding a rule re-evaluates only the rows the new pattern
/// matches ([`apply_new_rule`]) instead of re-running every rule over
/// every row — a row the new rule cannot match keeps its old winner, so
/// the stored categories end up exactly as a full [`reapply_rules`].
pub fn add_rule(conn: &Connection, pattern: &str, is_regex: bool, category_id: i64) -> Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let pattern = validate_rule(&tx, pattern, is_regex, category_id)?;
    tx.execute(
        "INSERT INTO category_rules (pattern, is_regex, category_id) VALUES (?1, ?2, ?3)",
        (pattern, is_regex, category_id),
    )?;
    let id = tx.last_insert_rowid();
    apply_new_rule(&tx, id)?;
    // Recurring detection (v1.3) runs at every rule-write site, not inside
    // `reapply_rules`: that utility is standalone (used by perf benches),
    // while detection belongs to the writes that change categories.
    crate::recurring::detect_recurring(&tx)?;
    tx.commit()?;
    Ok(id)
}

/// [`add_rule`] plus fresh use counts, so the Rules view refreshes without
/// a separate `rule_use_stats` pass (3.55). The counts are still a full
/// [`rule_use_stats`] aggregate over the just-added rule's result (017:
/// deriving them incrementally from the re-evaluated rows only is a
/// follow-up) — but the rule write itself no longer drags a second full
/// row pass and its `UPDATE`s along.
pub fn add_rule_with_use(
    conn: &Connection,
    pattern: &str,
    is_regex: bool,
    category_id: i64,
) -> Result<(i64, HashMap<i64, RuleUse>)> {
    let id = add_rule(conn, pattern, is_regex, category_id)?;
    let rule_use = rule_use_stats(conn)?;
    Ok((id, rule_use))
}

/// Replace a rule's pattern, kind and target category, with the same
/// validation as [`add_rule`].
pub fn update_rule(
    conn: &Connection,
    id: i64,
    pattern: &str,
    is_regex: bool,
    category_id: i64,
) -> Result<()> {
    update_rule_with_use(conn, id, pattern, is_regex, category_id).map(|_| ())
}

/// [`update_rule`] plus the fresh [`reapply_rules_with_use`] counts (3.55).
pub fn update_rule_with_use(
    conn: &Connection,
    id: i64,
    pattern: &str,
    is_regex: bool,
    category_id: i64,
) -> Result<HashMap<i64, RuleUse>> {
    let tx = conn.unchecked_transaction()?;
    let pattern = validate_rule(&tx, pattern, is_regex, category_id)?;
    let updated = tx.execute(
        "UPDATE category_rules SET pattern = ?1, is_regex = ?2, category_id = ?3 WHERE id = ?4",
        (pattern, is_regex, category_id, id),
    )?;
    if updated == 0 {
        return Err(DbError::UnknownRule(id));
    }
    let rule_use = reapply_rules_with_use(&tx)?;
    crate::recurring::detect_recurring(&tx)?;
    tx.commit()?;
    Ok(rule_use)
}

/// Delete a rule. Rows it used to match are recategorized by the remaining
/// rules (or become Uncategorized) via [`reapply_rules`].
pub fn delete_rule(conn: &Connection, id: i64) -> Result<()> {
    delete_rule_with_use(conn, id).map(|_| ())
}

/// [`delete_rule`] plus the fresh [`reapply_rules_with_use`] counts (3.55).
pub fn delete_rule_with_use(conn: &Connection, id: i64) -> Result<HashMap<i64, RuleUse>> {
    let tx = conn.unchecked_transaction()?;
    fetch_rule(&tx, id)?;
    tx.execute("DELETE FROM category_rules WHERE id = ?1", [id])?;
    let rule_use = reapply_rules_with_use(&tx)?;
    crate::recurring::detect_recurring(&tx)?;
    tx.commit()?;
    Ok(rule_use)
}

/// Move every rule in `ids` to the child category `category_id` — the
/// Rules page bulk move (3.28) — in one SQL transaction, then re-run the
/// rules once so the rows they decide follow. Rejects a target that isn't
/// an existing child (as [`add_rule`] does) or an unknown rule id, and on
/// any error nothing moves. Single-rule moves go through [`update_rule`].
pub fn move_rules(conn: &Connection, ids: &[i64], category_id: i64) -> Result<()> {
    move_rules_with_use(conn, ids, category_id).map(|_| ())
}

/// [`move_rules`] plus the fresh [`reapply_rules_with_use`] counts (3.55).
pub fn move_rules_with_use(
    conn: &Connection,
    ids: &[i64],
    category_id: i64,
) -> Result<HashMap<i64, RuleUse>> {
    let tx = conn.unchecked_transaction()?;
    ensure_assignable(&tx, category_id)?;
    for id in ids {
        let updated = tx.execute(
            "UPDATE category_rules SET category_id = ?1 WHERE id = ?2",
            (category_id, id),
        )?;
        if updated == 0 {
            return Err(DbError::UnknownRule(*id));
        }
    }
    let rule_use = reapply_rules_with_use(&tx)?;
    crate::recurring::detect_recurring(&tx)?;
    tx.commit()?;
    Ok(rule_use)
}

/// Re-run every rule over all unlocked transactions: each row gets the
/// winning rule's category, or `NULL` (Uncategorized) when nothing matches.
/// Locked rows (`category_locked = 1`) are never touched — manual overrides
/// (2.6) and the card payments locked at import keep their category.
///
/// 3.40: the rules are compiled once per call (each regex once, not once
/// per rule per row) and one `UPDATE` statement is prepared and reused,
/// so a save takes milliseconds instead of seconds even with thousands of
/// rows and dozens of regex rules.
pub fn reapply_rules(conn: &Connection) -> Result<()> {
    reapply_rules_with_use(conn).map(|_| ())
}

/// [`reapply_rules`] plus the fresh per-rule use counts, counted in the
/// same pass (3.55). The map equals what [`rule_use_stats`] returns on the
/// just-re-applied database — same rows (unlocked, and hidden rows counted
/// nowhere), same winning rule per row, same card-payment exclusion — so a
/// caller that just wrote a rule can cache these and skip the separate
/// `rule_use_stats` full-table pass.
pub fn reapply_rules_with_use(conn: &Connection) -> Result<HashMap<i64, RuleUse>> {
    let rules = CompiledRules::new(&list_rules(conn)?);
    let excluded = card_payment_category_ids(conn)?;
    let rows: Vec<(i64, String, Option<i64>, i64, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT id, description_raw, category_id, amount_cents, hidden \
             FROM transactions WHERE category_locked = 0",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?;
        rows.collect::<Result<_, _>>()?
    };
    let mut update = conn.prepare("UPDATE transactions SET category_id = ?1 WHERE id = ?2")?;
    let mut rule_use: HashMap<i64, RuleUse> = HashMap::new();
    for (id, description, current, amount_cents, hidden) in rows {
        let winner = rules.winner_ids(&description);
        let category_id = winner.map(|(_, category)| category);
        if category_id != current {
            update.execute(params![category_id, id])?;
        }
        // The row counts for its winning rule, with `rule_use_stats`'
        // exclusions: hidden rows never count, and neither does a row
        // whose category (the winner here) is a Card Payment category.
        if hidden == 0
            && let Some((rule_id, category_id)) = winner
            && !excluded.contains(&category_id)
        {
            let entry = rule_use.entry(rule_id).or_insert(RuleUse {
                count: 0,
                total_cents: 0,
            });
            entry.count += 1;
            entry.total_cents += amount_cents;
        }
    }
    Ok(rule_use)
}

/// What [`rule_use_stats`] reports for one rule: how many transactions it
/// currently decides and their signed total in cents (negative = money out).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleUse {
    pub count: usize,
    pub total_cents: i64,
}

/// Re-evaluate only the rows a *newly added* rule can change: the unlocked
/// rows whose description matches its pattern (017). A new rule can alter
/// the winner only on rows it matches — every other row is decided by the
/// same rules as before — so recomputing exactly those rows and writing the
/// ones that changed stores what a full [`reapply_rules`] would, for a
/// fraction of the work. Returns the number of rows re-evaluated (the
/// pattern matches); the tests use it as the scope counter AC3 asks for.
///
/// Substring rules pre-filter in SQL (`instr(lower(..), lower(..))`).
/// SQLite's `lower` is ASCII-only while rule matching lowercases per
/// Unicode, so the query also admits every row holding a non-ASCII byte
/// (`length(t) <> length(CAST(t AS BLOB))`) and each candidate is checked
/// against the compiled pattern before its winner is recomputed — the
/// pre-filter is a superset, never a miss. A regex rule has no SQL
/// pre-filter: the unlocked rows are scanned against the *one* compiled
/// regex instead of the whole rule set.
pub(crate) fn apply_new_rule(tx: &Connection, rule_id: i64) -> Result<usize> {
    let rule = fetch_rule(tx, rule_id)?;
    let rules = CompiledRules::new(&list_rules(tx)?);
    let pattern = CompiledPattern::new(&rule.pattern, rule.is_regex);
    let sql = if rule.is_regex {
        "SELECT id, description_raw, category_id FROM transactions
          WHERE category_locked = 0"
    } else {
        "SELECT id, description_raw, category_id FROM transactions
          WHERE category_locked = 0
            AND (instr(lower(description_raw), lower(?1)) > 0
                 OR length(description_raw) <> length(CAST(description_raw AS BLOB)))"
    };
    let pattern_arg: [&dyn rusqlite::ToSql; 1] = [&rule.pattern];
    let args: &[&dyn rusqlite::ToSql] = if rule.is_regex { &[] } else { &pattern_arg };
    let mut candidates: Vec<(i64, String, Option<i64>)> = Vec::new();
    {
        let mut stmt = tx.prepare(sql)?;
        let rows = stmt.query_map(args, |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
            ))
        })?;
        for row in rows {
            let (id, description, current) = row?;
            if pattern.is_match(&description) {
                candidates.push((id, description, current));
            }
        }
    }
    let mut update = tx.prepare("UPDATE transactions SET category_id = ?1 WHERE id = ?2")?;
    for (id, description, current) in &candidates {
        let category_id = rules.winner_ids(description).map(|(_, category)| category);
        if category_id != *current {
            update.execute(params![category_id, id])?;
        }
    }
    Ok(candidates.len())
}

/// How each rule is currently used (the Rules page "Uses" column, 3.28,
/// plus the 3.87 totals), over unlocked rows that aren't card payments
/// (those are locked at import; the category filter is belt-and-braces)
/// and aren't hidden — the same `hidden = 0` exclusion every other listing
/// and count applies, so Uses agrees with the category counts. One pass
/// over the rows; a row counts for *the winning rule* only — same
/// [`financi_core::rules::winning_rule`] logic [`reapply_rules`] applies —
/// so the counts agree with the stored categories after a re-run. Rules
/// that decide nothing are absent from the map; callers treat a miss as
/// zero.
pub fn rule_use_stats(conn: &Connection) -> Result<HashMap<i64, RuleUse>> {
    let rules = CompiledRules::new(&list_rules(conn)?);
    let excluded = card_payment_category_ids(conn)?;
    let mut stmt = conn.prepare(
        "SELECT t.description_raw, t.amount_cents, t.category_id
           FROM transactions t
          WHERE t.category_locked = 0
            AND t.hidden = 0",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, Option<i64>>(2)?,
        ))
    })?;
    let mut stats: HashMap<i64, RuleUse> = HashMap::new();
    for row in rows {
        let (description, amount_cents, category_id) = row?;
        if category_id.is_some_and(|id| excluded.contains(&id)) {
            continue;
        }
        if let Some(rule_id) = rules.winning(&description) {
            let entry = stats.entry(rule_id).or_insert(RuleUse {
                count: 0,
                total_cents: 0,
            });
            entry.count += 1;
            entry.total_cents += amount_cents;
        }
    }
    Ok(stats)
}

/// The Card Payment category ids — children of the root `Transfers`
/// category — rows in which never count as rule use (they're locked at
/// import; the category check is belt-and-braces). One list shared by
/// [`rule_use_stats`] and [`reapply_rules_with_use`] so the two exclusions
/// can't drift.
fn card_payment_category_ids(conn: &Connection) -> Result<HashSet<i64>> {
    let mut ids = HashSet::new();
    let mut stmt = conn.prepare(
        "SELECT c.id
           FROM categories c
           JOIN categories p ON p.id = c.parent_id
          WHERE c.name = 'Card Payment' AND p.name = 'Transfers'
            AND p.parent_id IS NULL",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
    for row in rows {
        ids.insert(row?);
    }
    Ok(ids)
}

/// How one transaction relates to one rule in the 3.52 matches list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleMatchStatus {
    /// This rule is the winning rule for the row — it decides the category.
    Decides,
    /// The row matches this rule's pattern but another rule wins; the
    /// payload is the winner's id, for the "won by `OTHER`" tag.
    WonBy(i64),
    /// A human locked the row to its category; rules never touch it.
    Locked,
}

/// One row of the matches panel under the Rules page list (3.52).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleMatchRow {
    pub transaction_id: i64,
    /// The stored description, raw (3.49: never re-format stored text).
    pub description: String,
    /// The account's display label (`"Institution · name"`, same as
    /// [`crate::Account::display_name`]), resolved in SQL so the panel
    /// works without the UI's account catalog.
    pub account: String,
    pub amount_cents: i64,
    /// The stored posted date, `YYYY-MM-DD`.
    pub posted_date: String,
    pub status: RuleMatchStatus,
}

/// Every transaction the rule `rule_id` matches, for the panel under the
/// Rules page list (3.52). Hidden rows are excluded like every other
/// listing, and card-payment rows like [`rule_use_stats`], so the rows
/// with [`RuleMatchStatus::Decides`] are exactly the rows that rule's
/// Uses count. Locked rows are kept and reported
/// [`RuleMatchStatus::Locked`] — they match the pattern but rules never
/// categorize them. The winner is computed with one
/// [`CompiledRules`] pass, the same logic [`reapply_rules`] applies.
/// Rows the rule decides come first, then newest posted date first.
pub fn rule_matches(conn: &Connection, rule_id: i64) -> Result<Vec<RuleMatchRow>> {
    // `fetch_rule` refuses an unknown id; an invalid stored pattern (only
    // possible from a pre-validation row) compiles to match-nothing.
    let rule = fetch_rule(conn, rule_id)?;
    let pattern = CompiledPattern::new(&rule.pattern, rule.is_regex);
    let rules = CompiledRules::new(&list_rules(conn)?);
    match_rows(conn, |description, locked| {
        if !pattern.is_match(description) {
            return None;
        }
        Some(if locked {
            RuleMatchStatus::Locked
        } else {
            // The rule's own pattern matches, so `winning` returns at
            // least this rule; anything else is the row's real owner.
            match rules.winning(description) {
                Some(winner) if winner == rule_id => RuleMatchStatus::Decides,
                Some(winner) => RuleMatchStatus::WonBy(winner),
                None => RuleMatchStatus::Decides,
            }
        })
    })
}

/// Shared scan of [`rule_matches`] and [`preview_pattern_matches`]: every
/// non-hidden, non-card-payment transaction (the same exclusions as
/// [`rule_use_stats`]) whose status `status_of` reports — `None` drops the
/// row. Sorted Decides first, then newest posted date first, then newest
/// id first.
///
/// Cost shape (3.55): no JOINs — account labels come from one small map
/// (every transaction's account exists, the FK guarantees it), and the
/// card-payment exclusion is one bound id compared in SQL instead of a
/// subquery per row. The walk reads six narrow columns per row, borrows
/// the description without copying, and materialises a full
/// [`RuleMatchRow`] only for rows `status_of` keeps. (SQL-side substring
/// prefilters — `instr(lower(…))`, `LIKE` — were measured against the
/// 100 000-row seed and cost *more* than the plain scan: SQLite filters
/// faster than rows cost to hand back, and the non-ASCII rows a
/// Unicode-fold-correct filter must keep anyway dominate. The win has to
/// come from fewer and cheaper columns, not from filtering in SQLite.)
fn match_rows(
    conn: &Connection,
    mut status_of: impl FnMut(&str, bool) -> Option<RuleMatchStatus>,
) -> Result<Vec<RuleMatchRow>> {
    let labels = account_display_labels(conn)?;
    let card_payment = card_payment_category_id(conn)?;
    // The card-payment exclusion binds NULL when the category doesn't
    // exist, which keeps every row.
    let mut stmt = conn.prepare(
        "SELECT id, description_raw, posted_date, amount_cents, account_id, category_locked
           FROM transactions
          WHERE hidden = 0
            AND (?1 IS NULL OR category_id IS NULL OR category_id <> ?1)",
    )?;
    let mut rows: Vec<RuleMatchRow> = Vec::new();
    {
        let mut found = stmt.query(rusqlite::params![card_payment])?;
        while let Some(row) = found.next()? {
            // Borrowed from the statement: valid until the next `next()`
            // (`description_raw` is TEXT NOT NULL).
            let description = borrow_text(&row.get_ref(1)?)?;
            let locked = row.get::<_, i64>(5)? != 0;
            let Some(status) = status_of(description, locked) else {
                continue;
            };
            let account_id: i64 = row.get(4)?;
            rows.push(RuleMatchRow {
                transaction_id: row.get(0)?,
                description: description.to_string(),
                account: labels.get(&account_id).cloned().unwrap_or_default(),
                amount_cents: row.get(3)?,
                posted_date: row.get(2)?,
                status,
            });
        }
    }
    rows.sort_by(|a, b| {
        let decides = |r: &RuleMatchRow| matches!(r.status, RuleMatchStatus::Decides);
        decides(b)
            .cmp(&decides(a))
            .then_with(|| b.posted_date.cmp(&a.posted_date))
            .then_with(|| b.transaction_id.cmp(&a.transaction_id))
    });
    Ok(rows)
}

/// A borrowed `&str` for a [`rusqlite::Row::get_ref`] value — the
/// zero-copy column read [`match_rows`] uses. The borrow is valid until
/// the statement advances.
fn borrow_text<'a>(value: &rusqlite::types::ValueRef<'a>) -> Result<&'a str> {
    match value {
        rusqlite::types::ValueRef::Text(text) => Ok(std::str::from_utf8(text).map_err(|err| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(err))
        })?),
        other => Err(DbError::from(rusqlite::Error::InvalidColumnType(
            1,
            "description_raw".into(),
            other.data_type(),
        ))),
    }
}

/// The id of the system `Card Payment` child of `Transfers` (migration
/// 0002), if it exists — the one category [`rule_use_stats`] and
/// [`match_rows`] exclude besides locked and hidden rows.
fn card_payment_category_id(conn: &Connection) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT c.id
               FROM categories c
               JOIN categories p ON p.id = c.parent_id
              WHERE c.name = 'Card Payment' AND p.name = 'Transfers'
                AND p.parent_id IS NULL",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

/// Display labels (`"Institution · name"`, same as
/// [`crate::Account::display_name`]) for every account, so
/// [`match_rows`] can resolve them without joining per row.
fn account_display_labels(conn: &Connection) -> Result<HashMap<i64, String>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, i.name || ' · ' || a.name
           FROM accounts a
           JOIN institutions i ON i.id = a.institution_id",
    )?;
    let found = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut labels = HashMap::new();
    for row in found {
        let (id, label) = row?;
        labels.insert(id, label);
    }
    Ok(labels)
}

/// What [`preview_pattern_matches`] reports for an unsaved pattern (3.102).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternPreview {
    /// Every row the pattern matches (after the exclusions), including
    /// locked ones.
    pub total: i64,
    /// How many of those rows the pattern would decide.
    pub decides: i64,
    /// The rows to show: Decides first, then newest posted date first,
    /// at most `limit` of them.
    pub rows: Vec<RuleMatchRow>,
}

/// Preview an unsaved pattern as if it were a new rule (3.102), for the
/// rule form's matches list. Hidden and card-payment rows are excluded and
/// locked rows are [`RuleMatchStatus::Locked`], exactly as in
/// [`rule_matches`]; matching follows [`financi_core::rules::pattern_matches`].
///
/// Each matching row's status is computed as if the pattern were saved as a
/// new rule: the same tie-break as [`CompiledRules::pick`], with the new
/// rule given id `max + 1` — ties go to the lowest id, so the new rule
/// loses every tie and reports [`RuleMatchStatus::WonBy`] the existing
/// rule that beats it. When `exclude_rule_id` is set (editing a rule),
/// rows that rule already matches are left out, so the preview shows what
/// the edit would newly categorize. An empty or
/// invalid-regex pattern yields an empty preview, never an error.
///
/// The UI runs this as a keyed latest-wins read through
/// [`DbWorker::call_keyed`](crate::DbWorker::call_keyed) (3.77), the way
/// the live count runs.
pub fn preview_pattern_matches(
    conn: &Connection,
    pattern: &str,
    is_regex: bool,
    exclude_rule_id: Option<i64>,
    limit: usize,
) -> Result<PatternPreview> {
    // Compile the pattern and the excluded rule's once, not once per row.
    let compiled = CompiledPattern::new(pattern, is_regex);
    let excluded = match exclude_rule_id {
        Some(id) => {
            let old = fetch_rule(conn, id)?;
            Some(CompiledPattern::new(&old.pattern, old.is_regex))
        }
        None => None,
    };
    // The hypothetical new rule: id `max + 1` so it loses ties, and a
    // category id that never matters — only the winner's id is read. An
    // empty or invalid pattern compiles to match-nothing, and
    // `CompiledRules::new` drops it; such a pattern matches no row either.
    let mut rules: Vec<Rule> = list_rules(conn)?;
    let new_id = rules.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    rules.push(Rule {
        id: new_id,
        pattern: pattern.to_string(),
        is_regex,
        category_id: 0,
    });
    let rules = CompiledRules::new(&rules);

    let mut rows = match_rows(conn, |description, locked| {
        if !compiled.is_match(description) {
            return None;
        }
        if let Some(old) = &excluded
            && old.is_match(description)
        {
            return None;
        }
        Some(if locked {
            RuleMatchStatus::Locked
        } else {
            // The new rule's own pattern matches, so `winning` returns at
            // least it; anything else beats the new rule on that row.
            match rules.winning(description) {
                Some(winner) if winner == new_id => RuleMatchStatus::Decides,
                Some(winner) => RuleMatchStatus::WonBy(winner),
                None => RuleMatchStatus::Decides,
            }
        })
    })?;
    let total = rows.len() as i64;
    let decides = rows
        .iter()
        .filter(|r| matches!(r.status, RuleMatchStatus::Decides))
        .count() as i64;
    rows.truncate(limit);
    Ok(PatternPreview {
        total,
        decides,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categories::{create_child, create_parent};
    use crate::open_in_memory;
    use crate::overrides::set_hidden;
    use financi_core::CategoryKind;

    fn child_category(conn: &Connection) -> i64 {
        let parent = create_parent(conn, "Food", CategoryKind::Expense).unwrap();
        create_child(conn, parent, "Groceries").unwrap()
    }

    /// A stored transaction on its own account and import, so re-runs see
    /// it. Returns the transaction id.
    fn add_transaction(
        conn: &Connection,
        description: &str,
        locked: bool,
        category_id: Option<i64>,
    ) -> i64 {
        let account = crate::create_account(
            conn,
            "amex",
            &uuid::Uuid::new_v4().to_string(),
            financi_core::AccountKind::CreditCard,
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
                                       posted_date, amount_cents, description_raw,
                                       category_id, category_locked)
             VALUES (?1, ?2, 0, X'00', ?3, '2026-10-31', -450, ?4, ?5, ?6)",
            (
                account,
                import,
                uuid::Uuid::new_v4().to_string(),
                description,
                category_id,
                locked,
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

    /// Give a stored row a specific signed amount, for total checks.
    fn set_amount(conn: &Connection, id: i64, amount_cents: i64) {
        conn.execute(
            "UPDATE transactions SET amount_cents = ?1 WHERE id = ?2",
            (amount_cents, id),
        )
        .unwrap();
    }

    /// Give a stored row a specific posted date, for order checks.
    fn set_date(conn: &Connection, id: i64, date: &str) {
        conn.execute(
            "UPDATE transactions SET posted_date = ?1 WHERE id = ?2",
            (date, id),
        )
        .unwrap();
    }

    #[test]
    fn add_and_list_round_trip() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let id1 = add_rule(&conn, "COFFEE", false, cat).unwrap();
        let id2 = add_rule(&conn, r"CAFE\s+\w+", true, cat).unwrap();
        assert!(id1 < id2);

        let rules = list_rules(&conn).unwrap();
        assert_eq!(
            rules,
            vec![
                Rule {
                    id: id1,
                    pattern: "COFFEE".into(),
                    is_regex: false,
                    category_id: cat,
                },
                Rule {
                    id: id2,
                    pattern: r"CAFE\s+\w+".into(),
                    is_regex: true,
                    category_id: cat,
                },
            ],
            "listed by id"
        );
    }

    #[test]
    fn add_rejects_empty_and_whitespace_patterns() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        assert!(matches!(
            add_rule(&conn, "", false, cat).unwrap_err(),
            DbError::EmptyRulePattern
        ));
        assert!(matches!(
            add_rule(&conn, "   ", true, cat).unwrap_err(),
            DbError::EmptyRulePattern
        ));
    }

    #[test]
    fn add_trims_the_pattern() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let id = add_rule(&conn, "  COFFEE  ", false, cat).unwrap();
        assert_eq!(list_rules(&conn).unwrap()[0].pattern, "COFFEE");
        assert_eq!(fetch_rule(&conn, id).unwrap().pattern, "COFFEE");
    }

    #[test]
    fn add_rejects_invalid_regex_but_not_regex_like_substrings() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let err = add_rule(&conn, "(unclosed", true, cat).unwrap_err();
        match err {
            DbError::InvalidRulePattern { pattern, message } => {
                assert_eq!(pattern, "(unclosed");
                assert!(
                    !message.is_empty(),
                    "the regex error is readable: {message}"
                );
            }
            other => panic!("expected InvalidRulePattern, got {other:?}"),
        }
        // The same text as a plain substring is literal and fine.
        add_rule(&conn, "(unclosed", false, cat).unwrap();
    }

    #[test]
    fn add_rejects_parents_and_unknown_categories() {
        let conn = open_in_memory().unwrap();
        let parent = create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
        assert!(matches!(
            add_rule(&conn, "COFFEE", false, parent).unwrap_err(),
            DbError::ParentCategoryNotAssignable(name) if name == "Food"
        ));
        assert!(matches!(
            add_rule(&conn, "COFFEE", false, 999).unwrap_err(),
            DbError::UnknownCategory(999)
        ));
        assert!(list_rules(&conn).unwrap().is_empty());
    }

    #[test]
    fn update_replaces_pattern_kind_and_category() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let other = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let other_cat = create_child(&conn, other, "Utilities").unwrap();
        let id = add_rule(&conn, "COFFEE", false, cat).unwrap();

        update_rule(&conn, id, r"cafe\s*\d", true, other_cat).unwrap();
        assert_eq!(
            fetch_rule(&conn, id).unwrap(),
            Rule {
                id,
                pattern: r"cafe\s*\d".into(),
                is_regex: true,
                category_id: other_cat,
            }
        );
    }

    #[test]
    fn update_refusals_leave_the_rule_in_place() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let id = add_rule(&conn, "COFFEE", false, cat).unwrap();
        let before = fetch_rule(&conn, id).unwrap();

        assert!(matches!(
            update_rule(&conn, id, "", false, cat).unwrap_err(),
            DbError::EmptyRulePattern
        ));
        assert!(matches!(
            update_rule(&conn, id, "[bad", true, cat).unwrap_err(),
            DbError::InvalidRulePattern { .. }
        ));
        assert!(matches!(
            update_rule(&conn, id, "TEA", false, 999).unwrap_err(),
            DbError::UnknownCategory(999)
        ));
        assert!(matches!(
            update_rule(&conn, 999, "TEA", false, cat).unwrap_err(),
            DbError::UnknownRule(999)
        ));
        assert_eq!(fetch_rule(&conn, id).unwrap(), before);
    }

    #[test]
    fn delete_removes_only_that_rule() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let keep = add_rule(&conn, "COFFEE", false, cat).unwrap();
        let gone = add_rule(&conn, "TEA", false, cat).unwrap();

        delete_rule(&conn, gone).unwrap();
        assert_eq!(
            list_rules(&conn)
                .unwrap()
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            [keep]
        );
        assert!(matches!(
            delete_rule(&conn, gone).unwrap_err(),
            DbError::UnknownRule(id) if id == gone
        ));
    }

    #[test]
    fn adding_a_rule_categorizes_unlocked_rows_only() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let other_parent = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let other = create_child(&conn, other_parent, "Utilities").unwrap();

        let coffee = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let bistro = add_transaction(&conn, "BISTRO VANCOUVER", false, None);
        let locked = add_transaction(&conn, "COFFEE EXPRESS", true, None);
        let locked_with_cat = add_transaction(&conn, "COFFEE BAR", true, Some(other));

        add_rule(&conn, "COFFEE", false, cat).unwrap();

        assert_eq!(category_of(&conn, coffee), Some(cat));
        assert_eq!(category_of(&conn, bistro), None, "no rule, stays NULL");
        assert_eq!(
            category_of(&conn, locked),
            None,
            "locked rows are never touched"
        );
        assert_eq!(
            category_of(&conn, locked_with_cat),
            Some(other),
            "a locked row keeps its own category"
        );
    }

    #[test]
    fn deleting_a_rule_uncategorizes_its_rows() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let coffee = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let rule = add_rule(&conn, "COFFEE", false, cat).unwrap();
        assert_eq!(category_of(&conn, coffee), Some(cat), "added by the rule");

        delete_rule(&conn, rule).unwrap();
        assert_eq!(
            category_of(&conn, coffee),
            None,
            "matching nothing makes it Uncategorized again"
        );
    }

    #[test]
    fn editing_a_rule_moves_rows_to_the_new_winner() {
        let conn = open_in_memory().unwrap();
        let coffee_cat = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let bistro_cat = create_child(&conn, home, "Restaurants").unwrap();

        let coffee = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let bistro = add_transaction(&conn, "BISTRO VANCOUVER", false, None);
        let rule = add_rule(&conn, "COFFEE", false, coffee_cat).unwrap();
        assert_eq!(category_of(&conn, coffee), Some(coffee_cat));

        update_rule(&conn, rule, "BISTRO", false, bistro_cat).unwrap();
        assert_eq!(category_of(&conn, coffee), None, "the old winner is undone");
        assert_eq!(category_of(&conn, bistro), Some(bistro_cat));
    }

    #[test]
    fn a_refused_rule_change_leaves_rows_untouched() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let coffee = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let rule = add_rule(&conn, "COFFEE", false, cat).unwrap();

        assert!(update_rule(&conn, rule, "[bad", true, cat).is_err());
        assert_eq!(category_of(&conn, coffee), Some(cat));
    }

    /// 3.40 (user report): every rule save re-runs all rules over every
    /// unlocked row. With the patterns compiled once per call, 5 000 rows
    /// against 50 regex rules must finish in well under a second even in
    /// a debug build — assert < 2 s. (Before the fix each regex was
    /// compiled once per rule per row: ~22 s in release, minutes in
    /// debug, for this shape.)
    #[test]
    fn reapply_rules_over_many_rows_and_regex_rules_is_fast() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let account = crate::create_account(
            &conn,
            "amex",
            &uuid::Uuid::new_v4().to_string(),
            financi_core::AccountKind::CreditCard,
        )
        .unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'activity.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 5000)",
            [account],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        {
            let tx = conn.unchecked_transaction().unwrap();
            {
                let mut insert = tx
                    .prepare(
                        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                                   row_hash, posted_date, amount_cents,
                                                   description_raw, category_id, category_locked)
                         VALUES (?1, ?2, ?3, X'00', ?4, '2026-10-31', -450, ?5, NULL, 0)",
                    )
                    .unwrap();
                for n in 0..5000i64 {
                    insert
                        .execute(params![
                            account,
                            import,
                            n,
                            format!("perf-hash-{n}"),
                            format!("MERCHANT {} STORE VANCOUVER BC", n % 977)
                        ])
                        .unwrap();
                }
            }
            // 50 regex rules inserted directly: add_rule would re-run the
            // rules 50 times, timing the wrong thing.
            for i in 0..50i64 {
                tx.execute(
                    "INSERT INTO category_rules (pattern, is_regex, category_id)
                     VALUES (?1, 1, ?2)",
                    params![format!(r"MERCHANT\s+{}\s+STORE", 2 * i + 1), cat],
                )
                .unwrap();
            }
            tx.commit().unwrap();
        }

        let started = std::time::Instant::now();
        reapply_rules(&conn).unwrap();
        let elapsed = started.elapsed();

        let categorized: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transactions WHERE category_id = ?1",
                [cat],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            categorized > 100,
            "the regex rules categorized the rows they match ({categorized})"
        );
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "reapply_rules over 5 000 rows and 50 regex rules took {elapsed:?}",
        );
    }

    /// Counted for *the winning rule* only, and the counts agree with the
    /// categories `reapply_rules` stored.
    #[test]
    fn rule_use_stats_the_winning_rule_only() {
        let conn = open_in_memory().unwrap();
        let coffee_cat = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let cafe_cat = create_child(&conn, home, "Cafes").unwrap();

        let both = add_transaction(&conn, "CORNER COFFEE SHOP", false, None);
        let cafe = add_transaction(&conn, "CAFE O VANCOUVER", false, None);
        let grocery = add_transaction(&conn, "GROCERY STORE", false, None);

        let loose = add_rule(&conn, "COFFEE", false, coffee_cat).unwrap();
        let specific = add_rule(&conn, "COFFEE SHOP", false, cafe_cat).unwrap();
        let cafe_rule = add_rule(&conn, "CAFE", false, cafe_cat).unwrap();

        let stats = rule_use_stats(&conn).unwrap();
        assert_eq!(
            stats.get(&loose),
            None,
            "the losing rule decides no transaction"
        );
        assert_eq!(
            stats.get(&specific),
            Some(&RuleUse {
                count: 1,
                total_cents: -450
            })
        );
        assert_eq!(
            stats.get(&cafe_rule),
            Some(&RuleUse {
                count: 1,
                total_cents: -450
            })
        );
        assert_eq!(
            category_of(&conn, both),
            Some(cafe_cat),
            "the longest pattern won the shared row"
        );
        assert_eq!(category_of(&conn, cafe), Some(cafe_cat));
        assert_eq!(category_of(&conn, grocery), None);

        reapply_rules(&conn).unwrap();
        assert_eq!(
            stats,
            rule_use_stats(&conn).unwrap(),
            "re-running rules changes nothing, so neither do the stats"
        );
    }

    /// 3.55: the counts the re-apply pass returns equal what
    /// [`rule_use_stats`] returns for the re-applied database — same rows,
    /// same winners, same exclusions (locked, hidden, card-payment).
    #[test]
    fn reapply_rules_with_use_matches_rule_use_stats() {
        let conn = open_in_memory().unwrap();
        let groceries = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let cafes = create_child(&conn, home, "Cafes").unwrap();

        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        add_transaction(&conn, "CORNER COFFEE SHOP", false, None);
        add_transaction(&conn, "CAFE MILANO", false, None);
        add_transaction(&conn, "NOTHING MATCHES THIS ROW", false, None);
        add_transaction(&conn, "COFFEE LOCKED", true, Some(groceries));
        let hidden = add_transaction(&conn, "COFFEE MARKET", false, None);
        set_hidden(&conn, hidden, true).unwrap();

        let loose = add_rule(&conn, "COFFEE", false, groceries).unwrap();
        let shop = add_rule(&conn, "COFFEE SHOP", false, cafes).unwrap();
        let cafe = add_rule(&conn, r"CAFE\s\w+", true, cafes).unwrap();

        // Stale stored state: wipe the unlocked rows' categories so the
        // re-apply below has real work to do.
        conn.execute(
            "UPDATE transactions SET category_id = NULL WHERE category_locked = 0",
            [],
        )
        .unwrap();

        let rule_use = reapply_rules_with_use(&conn).unwrap();
        assert_eq!(
            rule_use,
            rule_use_stats(&conn).unwrap(),
            "the counts taken in the re-apply pass equal the separate query"
        );
        assert!(
            rule_use.contains_key(&loose)
                && rule_use.contains_key(&shop)
                && rule_use.contains_key(&cafe),
            "every kind of winner is in the map, so the equality above is not two empty maps"
        );
        assert_eq!(
            rule_use.get(&loose).unwrap().count,
            1,
            "the locked and hidden COFFEE rows stay out of the count"
        );
    }

    #[test]
    fn rule_use_stats_skips_locked_rows_and_card_payments() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let card = crate::categories::card_payment_category(&conn).unwrap();

        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        add_transaction(&conn, "COFFEE LOCKED", true, Some(cat));
        let card_row = add_transaction(&conn, "COFFEE PAYMENT RECEIVED", false, None);

        let rule = add_rule(&conn, "COFFEE", false, cat).unwrap();
        assert_eq!(
            rule_use_stats(&conn).unwrap().get(&rule),
            Some(&RuleUse {
                count: 2,
                total_cents: -900
            })
        );

        // A row sitting in Card Payment (where import locks card payments)
        // is not a use, even when a rule matches its description.
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (card, card_row),
        )
        .unwrap();
        assert_eq!(
            rule_use_stats(&conn).unwrap().get(&rule),
            Some(&RuleUse {
                count: 1,
                total_cents: -450
            })
        );
    }

    /// Per rule, the count and the signed total equal a direct SQL sum
    /// over the rows that rule decides (3.87).
    #[test]
    fn rule_use_stats_totals_match_direct_sql() {
        let conn = open_in_memory().unwrap();
        let groceries = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let cafes = create_child(&conn, home, "Cafes").unwrap();

        // The loose COFFEE rule decides the first two rows — mixed signs,
        // so the total must stay signed — COFFEE SHOP wins the third, and
        // CAFE the fourth.
        let coffee = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let refund = add_transaction(&conn, "COFFEE REFUND", false, None);
        let shop = add_transaction(&conn, "CORNER COFFEE SHOP", false, None);
        let cafe = add_transaction(&conn, "CAFE MILANO", false, None);
        set_amount(&conn, coffee, -100);
        set_amount(&conn, refund, 250);
        set_amount(&conn, shop, -450);
        set_amount(&conn, cafe, -2000);

        let loose = add_rule(&conn, "COFFEE", false, groceries).unwrap();
        let shop_rule = add_rule(&conn, "COFFEE SHOP", false, cafes).unwrap();
        let cafe_rule = add_rule(&conn, "CAFE", false, cafes).unwrap();

        let stats = rule_use_stats(&conn).unwrap();
        for (rule, decided) in [
            (loose, vec![coffee, refund]),
            (shop_rule, vec![shop]),
            (cafe_rule, vec![cafe]),
        ] {
            let marks = vec!["?"; decided.len()].join(", ");
            let (count, total): (i64, i64) = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*), COALESCE(SUM(amount_cents), 0)
                           FROM transactions WHERE id IN ({marks})"
                    ),
                    rusqlite::params_from_iter(decided.iter()),
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(
                stats.get(&rule),
                Some(&RuleUse {
                    count: count as usize,
                    total_cents: total
                }),
                "rule {rule}: stats match the SQL sum over its rows"
            );
        }
    }

    #[test]
    fn rule_use_stats_excludes_hidden_rows() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let hidden = add_transaction(&conn, "COFFEE MARKET", false, None);
        set_amount(&conn, hidden, -2000);

        let rule = add_rule(&conn, "COFFEE", false, cat).unwrap();
        assert_eq!(
            rule_use_stats(&conn).unwrap().get(&rule),
            Some(&RuleUse {
                count: 2,
                total_cents: -2450
            })
        );

        set_hidden(&conn, hidden, true).unwrap();
        assert_eq!(
            rule_use_stats(&conn).unwrap().get(&rule),
            Some(&RuleUse {
                count: 1,
                total_cents: -450
            }),
            "the hidden row leaves the count and the total"
        );

        set_hidden(&conn, hidden, false).unwrap();
        assert_eq!(
            rule_use_stats(&conn).unwrap().get(&rule),
            Some(&RuleUse {
                count: 2,
                total_cents: -2450
            }),
            "and un-hiding brings it back"
        );
    }

    /// 3.52: the matches list reports each status, decides-first, and the
    /// account label matches [`crate::Account::display_name`].
    #[test]
    fn rule_matches_reports_decides_won_by_and_locked() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let dining = create_child(&conn, home, "Dining").unwrap();
        let r1 = add_rule(&conn, "COFFEE", false, cat).unwrap();
        let r2 = add_rule(&conn, "COFFEE SHOP", false, dining).unwrap();

        let decided = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        // Newer than every other row, but only *won by* r2: still listed
        // after the row r1 decides.
        let won = add_transaction(&conn, "COFFEE SHOP MALL", false, None);
        set_date(&conn, won, "2026-12-31");
        let locked = add_transaction(&conn, "COFFEE LOCKED", true, Some(cat));

        let rows = rule_matches(&conn, r1).unwrap();
        assert_eq!(
            rows.iter()
                .map(|r| (r.description.as_str(), r.status))
                .collect::<Vec<_>>(),
            vec![
                ("COFFEE VANCOUVER", RuleMatchStatus::Decides),
                ("COFFEE SHOP MALL", RuleMatchStatus::WonBy(r2)),
                ("COFFEE LOCKED", RuleMatchStatus::Locked),
            ],
            "decides first, then newest date first"
        );
        assert_eq!(rows[0].transaction_id, decided);
        assert_eq!(rows[1].transaction_id, won);
        assert_eq!(rows[2].transaction_id, locked);
        // `"Institution · name"`, like every other account label.
        assert!(
            rows[0].account.starts_with("American Express · "),
            "got {:?}",
            rows[0].account
        );
        assert_eq!(rows[0].posted_date, "2026-10-31");
    }

    /// 3.52: a rule's `Decides` rows are exactly its Uses count in 3.87's
    /// `rule_use_stats`; hidden and card-payment rows never appear, and a
    /// locked row is listed as locked, not decided.
    #[test]
    fn rule_matches_decides_agree_with_rule_use_stats() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let card = crate::categories::card_payment_category(&conn).unwrap();
        let used = add_rule(&conn, "COFFEE", false, cat).unwrap();
        let unused = add_rule(&conn, "CAFE", false, cat).unwrap();

        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        add_transaction(&conn, "COFFEE MARKET", false, None);
        add_transaction(&conn, "COFFEE LOCKED", true, Some(cat));
        let card_row = add_transaction(&conn, "COFFEE PAYMENT RECEIVED", false, None);
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (card, card_row),
        )
        .unwrap();
        let hidden = add_transaction(&conn, "COFFEE HIDDEN", false, None);
        set_hidden(&conn, hidden, true).unwrap();

        let stats = rule_use_stats(&conn).unwrap();
        for rule_id in [used, unused] {
            let rows = rule_matches(&conn, rule_id).unwrap();
            let decided = rows
                .iter()
                .filter(|r| r.status == RuleMatchStatus::Decides)
                .count();
            assert_eq!(
                decided,
                stats.get(&rule_id).map_or(0, |u| u.count),
                "rule {rule_id}: the Decides rows must equal the Uses count"
            );
        }

        let rows = rule_matches(&conn, used).unwrap();
        assert!(
            rows.iter()
                .any(|r| r.status == RuleMatchStatus::Locked && r.description == "COFFEE LOCKED"),
            "the locked row is listed as locked"
        );
        assert!(
            !rows.iter().any(|r| r.description.contains("HIDDEN")),
            "hidden rows never appear"
        );
        assert!(
            !rows.iter().any(|r| r.description.contains("PAYMENT")),
            "card-payment rows never appear"
        );
    }

    /// 3.52: an invalid stored regex matches nothing (no panic), and an
    /// unknown rule id is refused.
    #[test]
    fn rule_matches_invalid_regex_is_empty() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        // A pre-validation row: an invalid regex stored directly.
        conn.execute(
            "INSERT INTO category_rules (pattern, is_regex, category_id) VALUES ('(', 1, ?1)",
            [cat],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        assert!(rule_matches(&conn, id).unwrap().is_empty());
        assert!(matches!(
            rule_matches(&conn, 4242).unwrap_err(),
            DbError::UnknownRule(4242)
        ));
    }

    /// 3.102: a pattern loses to an existing longer rule (`WonBy` that
    /// rule) and to an existing equal-length rule (ties go to the lowest
    /// id, and the hypothetical new rule has the highest); it wins rows no
    /// longer-or-equal pattern covers.
    #[test]
    fn preview_pattern_matches_wins_or_reports_won_by() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let dining = create_child(&conn, home, "Dining").unwrap();
        let shop_rule = add_rule(&conn, "COFFEE SHOP", false, dining).unwrap();

        add_transaction(&conn, "CORNER COFFEE SHOP", false, None);
        add_transaction(&conn, "COFFEE VANCOUVER", false, None);

        // Shorter than `COFFEE SHOP`: the shared row is WonBy, the other
        // row the new pattern decides.
        let p = preview_pattern_matches(&conn, "COFFEE", false, None, 50).unwrap();
        assert_eq!(p.total, 2);
        assert_eq!(p.decides, 1);
        assert_eq!(
            p.rows
                .iter()
                .map(|r| (r.description.as_str(), r.status))
                .collect::<Vec<_>>(),
            vec![
                ("COFFEE VANCOUVER", RuleMatchStatus::Decides),
                ("CORNER COFFEE SHOP", RuleMatchStatus::WonBy(shop_rule)),
            ]
        );

        // A tie with the existing `COFFEE` rule (equal length, lower id):
        // the existing rule still wins, so the new one decides nothing.
        add_rule(&conn, "COFFEE", false, cat).unwrap();
        let p = preview_pattern_matches(&conn, "COFFEE", false, None, 50).unwrap();
        assert_eq!(p.total, 2);
        assert_eq!(
            p.decides, 0,
            "the new rule has the highest id, so it loses ties"
        );
    }

    /// 3.102: locked rows are `Locked` (counted in `total`, never in
    /// `decides`); hidden and card-payment rows never appear, as in
    /// `rule_matches`.
    #[test]
    fn preview_pattern_matches_locked_hidden_card_payment() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let card = crate::categories::card_payment_category(&conn).unwrap();

        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        add_transaction(&conn, "COFFEE LOCKED", true, Some(cat));
        let card_row = add_transaction(&conn, "COFFEE PAYMENT RECEIVED", false, None);
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (card, card_row),
        )
        .unwrap();
        let hidden = add_transaction(&conn, "COFFEE HIDDEN", false, None);
        set_hidden(&conn, hidden, true).unwrap();

        let p = preview_pattern_matches(&conn, "COFFEE", false, None, 50).unwrap();
        assert_eq!(p.total, 2, "the visible unlocked and locked rows");
        assert_eq!(p.decides, 1, "the locked row is never decided");
        assert_eq!(
            p.rows
                .iter()
                .map(|r| (r.description.as_str(), r.status))
                .collect::<Vec<_>>(),
            vec![
                ("COFFEE VANCOUVER", RuleMatchStatus::Decides),
                ("COFFEE LOCKED", RuleMatchStatus::Locked),
            ]
        );
    }

    /// 3.102: `limit` caps `rows` but never `total` or `decides`, and the
    /// capped rows keep the Decides-first, newest-first order.
    #[test]
    fn preview_pattern_matches_limit_caps_rows_not_counts() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let older_decided = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        set_date(&conn, older_decided, "2026-01-01");
        let shop_rule = add_rule(&conn, "COFFEE SHOP", false, cat).unwrap();
        for date in ["2026-11-01", "2026-11-02", "2026-11-03"] {
            let row = add_transaction(&conn, "CORNER COFFEE SHOP", false, None);
            set_date(&conn, row, date);
        }

        let p = preview_pattern_matches(&conn, "COFFEE", false, None, 2).unwrap();
        assert_eq!(p.total, 4, "every match counts");
        assert_eq!(p.decides, 1);
        assert_eq!(p.rows.len(), 2, "capped at the limit");
        assert_eq!(
            p.rows
                .iter()
                .map(|r| r.status)
                .collect::<Vec<RuleMatchStatus>>(),
            vec![RuleMatchStatus::Decides, RuleMatchStatus::WonBy(shop_rule)],
            "the Decides row leads even an older one, then newest first"
        );
    }

    /// 3.102: `exclude_rule_id` (editing a rule) leaves out rows that rule
    /// already matches.
    #[test]
    fn preview_pattern_matches_excludes_the_edited_rule() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        add_transaction(&conn, "BEAN BURRITO", false, None);
        let rule = add_rule(&conn, "COFFEE", false, cat).unwrap();

        let without = preview_pattern_matches(&conn, "COFFEE|BEAN", true, None, 50).unwrap();
        let edited = preview_pattern_matches(&conn, "COFFEE|BEAN", true, Some(rule), 50).unwrap();
        assert_eq!(without.total, 2);
        assert_eq!(edited.total, 1, "the row the old pattern matched drops out");
        assert_eq!(edited.decides, 1);
        assert_eq!(edited.rows[0].description, "BEAN BURRITO");
    }

    /// 3.102: an empty or invalid pattern gives an empty preview, never an
    /// error — the form calls this on every keystroke.
    #[test]
    fn preview_pattern_matches_empty_and_invalid_patterns() {
        let conn = open_in_memory().unwrap();
        add_transaction(&conn, "COFFEE VANCOUVER", false, None);

        for (pattern, is_regex) in [("", false), ("", true), ("[bad", true), ("(", true)] {
            let p = preview_pattern_matches(&conn, pattern, is_regex, None, 50).unwrap();
            assert_eq!((p.total, p.decides, p.rows.len()), (0, 0, 0));
        }
    }

    /// 3.102: the preview runs as a keyed latest-wins read through
    /// `DbWorker`, the way the rule form will call it (3.103).
    #[test]
    fn preview_pattern_matches_reads_through_the_worker_keyed() {
        let conn = open_in_memory().unwrap();
        add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        add_transaction(&conn, "BEAN BURRITO", false, None);
        let db = crate::DbWorker::spawn(conn);

        let preview = futures_executor::block_on(db.call_keyed("rule_preview:COFFEE", |conn| {
            preview_pattern_matches(conn, "COFFEE", false, None, 10)
        }))
        .unwrap();
        assert_eq!(preview.total, 1);
        assert_eq!(preview.decides, 1);
        assert_eq!(preview.rows[0].description, "COFFEE VANCOUVER");
    }

    /// 3.102: on the dev seed, substring and regex patterns report total /
    /// decides / rows consistently — the row order is Decides-first,
    /// newest posted date first.
    #[cfg(feature = "dev-seed")]
    #[test]
    fn preview_pattern_matches_dev_seed() {
        let mut conn = open_in_memory().unwrap();
        crate::seed::seed(
            &mut conn,
            chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            3,
        )
        .unwrap();

        // Substring, longer than the seeded `BEANERY` rule: it wins every
        // `BEANERY COFFEE` row it matches.
        let p = preview_pattern_matches(&conn, "BEANERY COFFEE", false, None, 10).unwrap();
        assert!(p.total > 10, "the seed holds plenty of BEANERY COFFEE rows");
        assert_eq!(p.total, p.decides, "no seeded rule beats the new one");
        assert_eq!(p.rows.len(), 10, "capped at the limit");
        assert!(
            p.rows.iter().all(|r| r.status == RuleMatchStatus::Decides),
            "every shown row is decided"
        );
        let dates: Vec<&str> = p.rows.iter().map(|r| r.posted_date.as_str()).collect();
        let mut sorted = dates.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(dates, sorted, "newest posted date first");

        // Regex: a seeded *substring* rule beats regex rules, so the new
        // regex matches rows but decides none of them.
        let beanery = list_rules(&conn)
            .unwrap()
            .into_iter()
            .find(|r| r.pattern == "BEANERY")
            .unwrap()
            .id;
        let p = preview_pattern_matches(&conn, r"COFFEE\b", true, None, 500).unwrap();
        assert!(p.total > 0);
        assert_eq!(
            p.decides, 0,
            "the BEANERY substring rule outranks any regex"
        );
        assert!(
            p.rows
                .iter()
                .all(|r| r.status == RuleMatchStatus::WonBy(beanery)),
            "every matching row is won by BEANERY"
        );
    }

    #[test]
    fn move_rules_moves_every_id_and_recategorizes_rows() {
        let conn = open_in_memory().unwrap();
        let groceries = child_category(&conn);
        let home = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let dining = create_child(&conn, home, "Restaurants").unwrap();

        let coffee = add_transaction(&conn, "COFFEE VANCOUVER", false, None);
        let burrito = add_transaction(&conn, "BEAN BURRITO", false, None);
        let locked = add_transaction(&conn, "COFFEE EXPRESS", true, Some(groceries));

        let r1 = add_rule(&conn, "COFFEE", false, groceries).unwrap();
        let r2 = add_rule(&conn, "BEAN", false, groceries).unwrap();
        let r3 = add_rule(&conn, "TEA", false, groceries).unwrap();

        move_rules(&conn, &[r1, r2, r3], dining).unwrap();

        for id in [r1, r2, r3] {
            assert_eq!(
                fetch_rule(&conn, id).unwrap().category_id,
                dining,
                "rule {id} moved"
            );
        }
        assert_eq!(
            category_of(&conn, coffee),
            Some(dining),
            "unlocked rows follow the rule"
        );
        assert_eq!(category_of(&conn, burrito), Some(dining));
        assert_eq!(
            category_of(&conn, locked),
            Some(groceries),
            "locked rows are left alone"
        );
    }

    #[test]
    fn move_rules_refuses_bad_targets_and_ids_atomically() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let parent = create_parent(&conn, "Home", CategoryKind::Expense).unwrap();
        let r1 = add_rule(&conn, "COFFEE", false, cat).unwrap();
        let before = fetch_rule(&conn, r1).unwrap();

        assert!(matches!(
            move_rules(&conn, &[r1], parent).unwrap_err(),
            DbError::ParentCategoryNotAssignable(name) if name == "Home"
        ));
        assert!(matches!(
            move_rules(&conn, &[r1], 999).unwrap_err(),
            DbError::UnknownCategory(999)
        ));
        // An unknown id mid-list rolls the whole move back: r1 stays put
        // even though its own update succeeded inside the transaction.
        let other = create_child(&conn, parent, "Dining").unwrap();
        assert!(matches!(
            move_rules(&conn, &[r1, 999], other).unwrap_err(),
            DbError::UnknownRule(999)
        ));
        assert_eq!(fetch_rule(&conn, r1).unwrap(), before);
    }

    /// 017 AC3: adding a rule re-evaluates *only* the unlocked rows the new
    /// pattern matches — the apply's scope counter counts exactly them.
    /// Locked rows never enter it, and non-ASCII rows the SQL pre-filter
    /// admits through its Unicode fallback but that don't actually match
    /// stay out too.
    #[test]
    fn apply_new_rule_touches_only_matching_rows() {
        let conn = open_in_memory().unwrap();
        let cat = child_category(&conn);
        let matching = [
            add_transaction(&conn, "BEANERY COFFEE", false, None),
            add_transaction(&conn, "morning BEANERY run", false, None),
            add_transaction(&conn, "CAFÉ BEANERY", false, None),
        ];
        let untouched = [
            add_transaction(&conn, "TRANSIT PASS", false, None),
            // Non-ASCII: admitted by the pre-filter's fallback for
            // non-ASCII rows, but not a match, so not re-evaluated.
            add_transaction(&conn, "CAFÉ", false, None),
        ];
        let locked = add_transaction(&conn, "BEANERY LOCKED", true, None);

        conn.execute(
            "INSERT INTO category_rules (pattern, is_regex, category_id) VALUES ('BEANERY', 0, ?1)",
            [cat],
        )
        .unwrap();
        let rule = conn.last_insert_rowid();

        assert_eq!(
            apply_new_rule(&conn, rule).unwrap(),
            matching.len(),
            "the three matching rows are re-evaluated and nothing else"
        );
        for id in matching {
            assert_eq!(category_of(&conn, id), Some(cat), "row {id} categorized");
        }
        for id in untouched {
            assert_eq!(category_of(&conn, id), None, "row {id} untouched");
        }
        assert_eq!(
            category_of(&conn, locked),
            None,
            "locked rows never enter the apply"
        );
    }

    /// 017 AC1: adding a rule stores exactly the categories a full
    /// `reapply_rules` would. Property-style over the seeded demo data plus
    /// tricky rows (locked, hidden, non-ASCII): after each incremental add,
    /// a full re-apply must change nothing — the full re-apply is
    /// idempotent, so equality means the narrow apply reached every row
    /// the wide one would have (missing a row or mis-writing one would
    /// both show up as a difference).
    #[test]
    #[cfg(feature = "dev-seed")]
    fn incremental_apply_matches_full_reapply() {
        let mut conn = open_in_memory().unwrap();
        crate::seed::seed(
            &mut conn,
            chrono::NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
            3,
        )
        .unwrap();
        let targets: Vec<i64> = conn
            .prepare(
                "SELECT id FROM categories
                  WHERE parent_id IS NOT NULL AND is_system = 0
                  ORDER BY id",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<i64>, _>>()
            .unwrap();
        assert!(targets.len() > 4, "the seed has plenty of child categories");

        // Tricky rows: locked (neither path may touch it), hidden (both
        // categorize it) and a non-ASCII description SQLite's ASCII-only
        // `lower` cannot see through the pre-filter.
        let locked = add_transaction(&conn, "BEANERY COFFEE LOCKED", true, None);
        let hidden = add_transaction(&conn, "BEANERY COFFEE HIDDEN", false, None);
        set_hidden(&conn, hidden, true).unwrap();
        let accented = add_transaction(&conn, "CAFÉ BAR", false, None);

        let all = |conn: &Connection| -> Vec<(i64, Option<i64>)> {
            conn.prepare("SELECT id, category_id FROM transactions ORDER BY id")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };

        let cases = [
            ("BEANERY COFFEE", false), // substring beating the seeded rules
            ("beanery coffee", false), // case-insensitive, ties the rule above
            ("café", false),           // matches only the accented row
            (r"COFFEE|HYDRO", true),   // regex the seeded substring rules win
            (r"^\w+ #\d+", true),      // regex over the padded descriptors
            ("ZZZNOMATCH", false),     // matches nothing
            (r"\d+XYZ", true),         // regex matching nothing
        ];
        let mut changed_any = false;
        for (n, (pattern, is_regex)) in cases.into_iter().enumerate() {
            let target = targets[n % targets.len()];
            let before = all(&conn);
            add_rule(&conn, pattern, is_regex, target).unwrap();
            let after_add = all(&conn);
            changed_any |= after_add != before;
            reapply_rules(&conn).unwrap();
            assert_eq!(
                all(&conn),
                after_add,
                "pattern {pattern:?} (regex {is_regex}): the incremental apply \
                 disagrees with a full re-apply"
            );
            assert_eq!(
                category_of(&conn, locked),
                None,
                "pattern {pattern:?}: locked rows are left alone"
            );
        }
        assert!(changed_any, "the cases must actually recategorize rows");
        assert_eq!(
            category_of(&conn, accented),
            Some(targets[2]),
            "the café rule categorized the accented row the ASCII pre-filter \
             alone would have missed"
        );
    }
}
