//! Anomaly detection for the flags list (v1.2).
//!
//! [`detect_flags`] runs after every import, right after transfer pairing,
//! over the rows that import just added — hidden and transfer rows are
//! never flagged. Three kinds:
//!
//! - `large`: an expense above `flags.large_multiple` (default 3) times the
//!   median of the merchant's prior expenses, falling back to the
//!   category's median when the merchant has fewer than 3;
//! - `new_merchant`: the cleaned merchant name's first appearance;
//! - `fx_fee`: a currency other than the account's, or a description
//!   matching one of `flags.fee_keywords` (case-insensitive);
//! - `custom`: one per enabled `flag_rules` row the expense matches (035).
//!
//! [`detect_all_flags`] runs once on upgrade over the last 90 days, but
//! only for `large` and `fx_fee`: `new_merchant` flags come exclusively
//! from imports after the feature ships (AC4, user decision 2026-11-28).
//!
//! Inserts are `ON CONFLICT DO NOTHING` on `(transaction_id, kind)`, so a
//! dismissed flag never comes back and re-detecting an import adds nothing.
//! Undoing an import removes its flags by the rows' cascade.
//!
//! The list page's queries (AC5) — [`list_flags`], [`set_flag_status`] and
//! [`open_flag_count`] — live here too; the UI reaches them through
//! `DbWorker` like every other query.

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, ToSql, params};

use crate::flag_rules::{self, FlagRule};
use crate::settings;
use crate::{DbError, Result};

/// `settings` key: multiplier over the median for a `large` flag.
pub const LARGE_MULTIPLE_KEY: &str = "flags.large_multiple";
/// `settings` key: comma-separated, case-insensitive fee keywords.
pub const FEE_KEYWORDS_KEY: &str = "flags.fee_keywords";
/// Default for [`LARGE_MULTIPLE_KEY`].
pub const DEFAULT_LARGE_MULTIPLE: f64 = 3.0;
/// Default for [`FEE_KEYWORDS_KEY`].
pub const DEFAULT_FEE_KEYWORDS: &str =
    "fx fee,foreign transaction,interest,nsf,late fee,annual fee";
/// `settings` key: recorded once the upgrade backfill has run (AC4).
pub const BACKFILLED_KEY: &str = "flags.backfilled";

/// The built-in kinds switchable in settings (AC3), each stored under
/// `flags.<kind>.enabled`.
pub const BUILTIN_KINDS: [&str; 3] = ["large", "new_merchant", "fx_fee"];

/// Whether built-in kind `kind` is enabled: on unless its
/// `flags.<kind>.enabled` setting is exactly `"0"`.
pub fn builtin_flag_enabled(conn: &Connection, kind: &str) -> Result<bool> {
    let stored = settings::get(conn, &format!("flags.{kind}.enabled"))?;
    Ok(stored.is_none_or(|v| v != "0"))
}

/// Switch built-in kind `kind` on or off (AC3); refuses unknown kinds.
pub fn set_builtin_flag_enabled(conn: &Connection, kind: &str, on: bool) -> Result<()> {
    if !BUILTIN_KINDS.contains(&kind) {
        let msg = format!("unknown built-in flag kind {kind}");
        return Err(DbError::InvalidFlagRule(msg));
    }
    let value = if on { "1" } else { "0" };
    settings::set(conn, &format!("flags.{kind}.enabled"), value)
}

/// The thresholds, read from `settings` per detection run.
struct Thresholds {
    large_multiple: f64,
    fee_keywords: Vec<String>,
    large_on: bool,
    new_merchant_on: bool,
    fx_fee_on: bool,
}

fn thresholds(conn: &Connection) -> Result<Thresholds> {
    let large_multiple = settings::get(conn, LARGE_MULTIPLE_KEY)?
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|m| *m > 0.0 && m.is_finite())
        .unwrap_or(DEFAULT_LARGE_MULTIPLE);
    let raw =
        settings::get(conn, FEE_KEYWORDS_KEY)?.unwrap_or_else(|| DEFAULT_FEE_KEYWORDS.to_string());
    let fee_keywords = raw
        .split(',')
        .map(|k| k.trim().to_lowercase())
        .filter(|k| !k.is_empty())
        .collect();
    Ok(Thresholds {
        large_multiple,
        fee_keywords,
        large_on: builtin_flag_enabled(conn, "large")?,
        new_merchant_on: builtin_flag_enabled(conn, "new_merchant")?,
        fx_fee_on: builtin_flag_enabled(conn, "fx_fee")?,
    })
}

/// One of the import's rows up for detection.
struct Candidate {
    id: i64,
    merchant: Option<String>,
    description: String,
    amount_cents: i64,
    original_currency: Option<String>,
    account_currency: String,
    category_id: Option<i64>,
    account_id: i64,
}

/// Rows flags may attach to: not hidden, not a paired transfer, not
/// categorized as a transfer (locked card payments).
const FLAGABLE: &str = "t.hidden = 0 AND t.transfer_pair_id IS NULL \
     AND (t.category_id IS NULL OR NOT EXISTS \
          (SELECT 1 FROM categories c WHERE c.id = t.category_id AND c.kind = 'transfer'))";

/// Flag the anomalies among `import_id`'s rows. Returns how many flags were
/// created; idempotent — existing `(transaction_id, kind)` flags (any
/// status, including `dismissed`) are left untouched.
pub fn detect_flags(conn: &Connection, import_id: i64) -> Result<usize> {
    let limits = thresholds(conn)?;
    let candidates = candidates_where(conn, "t.import_id = ?1", params![import_id])?;
    let created = detect_kinds(conn, &candidates, &limits, true)?;
    let rules = flag_rules::list_flag_rules(conn)?;
    Ok(created + detect_custom(conn, &candidates, &rules)?)
}

/// One-time upgrade backfill (AC4): `large` and `fx_fee` flags over rows
/// dated within 90 days of the newest transaction, then recorded in
/// `settings` so it runs at most once. Never creates `new_merchant` flags —
/// those come only from imports after the feature ships (user decision
/// 2026-11-28). Returns how many flags were created on this, first, run.
pub fn detect_all_flags(conn: &Connection) -> Result<usize> {
    if settings::get(conn, BACKFILLED_KEY)?.is_some() {
        return Ok(0);
    }
    // Anchor on the newest transaction, not today: an older library still
    // backfills its latest 90 days, and the window can't rot with the clock.
    let newest: Option<String> =
        conn.query_row("SELECT MAX(posted_date) FROM transactions", [], |r| {
            r.get(0)
        })?;
    let created = match newest {
        None => 0,
        Some(newest) => {
            let candidates = candidates_where(
                conn,
                "t.posted_date >= date(?1, '-90 days')",
                params![newest],
            )?;
            detect_kinds(conn, &candidates, &thresholds(conn)?, false)?
        }
    };
    settings::set(conn, BACKFILLED_KEY, &created.to_string())?;
    Ok(created)
}

/// The rows matching `filter` (an SQL predicate over alias `t`, `?1` the
/// sole parameter) that detection may attach flags to.
fn candidates_where(
    conn: &Connection,
    filter: &str,
    args: &[&dyn ToSql],
) -> Result<Vec<Candidate>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT t.id, t.merchant, t.description_raw, t.amount_cents,
                t.original_currency, a.currency, t.category_id, t.account_id
           FROM transactions t
           JOIN accounts a ON a.id = t.account_id
          WHERE {filter} AND {FLAGABLE}
          ORDER BY t.id"
    ))?;
    let candidates = stmt
        .query_map(args, |r| {
            Ok(Candidate {
                id: r.get(0)?,
                merchant: r.get(1)?,
                description: r.get(2)?,
                amount_cents: r.get(3)?,
                original_currency: r.get(4)?,
                account_currency: r.get(5)?,
                category_id: r.get(6)?,
                account_id: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, rusqlite::Error>>()?;
    Ok(candidates)
}

/// Flag each candidate: `fx_fee`, `new_merchant` and `large` only while
/// their settings switch is on (AC3); `new_merchant` also only when
/// `new_merchants` (the upgrade backfill never creates them).
fn detect_kinds(
    conn: &Connection,
    candidates: &[Candidate],
    limits: &Thresholds,
    new_merchants: bool,
) -> Result<usize> {
    let mut created = 0;
    for row in candidates {
        if limits.fx_fee_on
            && let Some(detail) = fx_fee_detail(row, limits)
        {
            created += insert_flag(conn, row.id, "fx_fee", &detail)?;
        }
        if new_merchants
            && limits.new_merchant_on
            && let Some(name) = row.merchant.as_deref().filter(|m| !m.trim().is_empty())
        {
            let prior: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM transactions WHERE merchant = ?1 AND id < ?2 LIMIT 1",
                    params![name, row.id],
                    |r| r.get(0),
                )
                .optional()?;
            if prior.is_none() {
                created += insert_flag(
                    conn,
                    row.id,
                    "new_merchant",
                    &format!("First charge at {name}"),
                )?;
            }
        }
        if limits.large_on
            && let Some(detail) = large_detail(conn, row, limits)?
        {
            created += insert_flag(conn, row.id, "large", &detail)?;
        }
    }
    Ok(created)
}

/// `fx_fee` detail when the row is in a foreign currency, its description
/// matches a fee keyword, or both. `None` when neither applies.
fn fx_fee_detail(row: &Candidate, limits: &Thresholds) -> Option<String> {
    let foreign = row.original_currency.as_deref().and_then(|c| {
        let c = c.trim();
        (!c.is_empty() && !c.eq_ignore_ascii_case(row.account_currency.trim()))
            .then(|| c.to_string())
    });
    let description = row.description.to_lowercase();
    let keyword = limits
        .fee_keywords
        .iter()
        .find(|k| description.contains(k.as_str()))
        .cloned();
    match (foreign, keyword) {
        (Some(currency), Some(keyword)) => Some(format!(
            "Foreign currency {currency}; fee keyword \"{keyword}\""
        )),
        (Some(currency), None) => Some(format!("Foreign currency {currency}")),
        (None, Some(keyword)) => Some(format!("Fee keyword \"{keyword}\"")),
        (None, None) => None,
    }
}

/// Magnitudes of the earlier flagable expenses matching `scope` — an
/// `AND`-ed predicate over alias `t` using `?2` for `value`.
fn prior_expenses(
    conn: &Connection,
    scope: &str,
    before_id: i64,
    value: Value,
) -> Result<Vec<f64>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT -t.amount_cents FROM transactions t
          WHERE t.amount_cents < 0 AND t.id < ?1 AND {FLAGABLE} AND {scope}"
    ))?;
    let amounts = stmt
        .query_map(params![before_id, value], |r| r.get::<_, f64>(0))?
        .collect::<Result<Vec<_>, rusqlite::Error>>()?;
    Ok(amounts)
}

/// Median of a non-empty list (average of the two middles when even).
fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    Some(if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    })
}

/// `large` detail for an expense above the multiple times its merchant's
/// median (or the category's when the merchant has fewer than 3 prior
/// expenses). `None` for income, no baseline, or a normal amount.
fn large_detail(conn: &Connection, row: &Candidate, limits: &Thresholds) -> Result<Option<String>> {
    if row.amount_cents >= 0 {
        return Ok(None);
    }
    let magnitude = -(row.amount_cents) as f64;
    let mut pool = match row.merchant.as_deref() {
        Some(m) if !m.trim().is_empty() => {
            prior_expenses(conn, "t.merchant = ?2", row.id, Value::Text(m.to_string()))?
        }
        _ => Vec::new(),
    };
    let mut by_category = false;
    if pool.len() < 3
        && let Some(category) = row.category_id
    {
        let category_pool =
            prior_expenses(conn, "t.category_id = ?2", row.id, Value::Integer(category))?;
        if !category_pool.is_empty() {
            pool = category_pool;
            by_category = true;
        }
    }
    let Some(median) = median(&pool) else {
        return Ok(None);
    };
    if magnitude > limits.large_multiple * median {
        let suffix = if by_category { " for the category" } else { "" };
        Ok(Some(format!(
            "{:.1}\u{d7} the usual ${:.2}{suffix}",
            magnitude / median,
            median / 100.0
        )))
    } else {
        Ok(None)
    }
}

fn insert_flag(conn: &Connection, transaction_id: i64, kind: &str, detail: &str) -> Result<usize> {
    let inserted = conn.execute(
        "INSERT INTO flags (transaction_id, kind, detail) VALUES (?1, ?2, ?3)
         ON CONFLICT DO NOTHING",
        params![transaction_id, kind, detail],
    )?;
    Ok(inserted)
}

/// `custom` flag insert recording which rule fired (035).
fn insert_rule_flag(conn: &Connection, txn: i64, rule: i64, detail: &str) -> Result<usize> {
    let inserted = conn.execute(
        "INSERT INTO flags (transaction_id, kind, rule_id, detail) VALUES (?1, 'custom', ?2, ?3)
         ON CONFLICT DO NOTHING",
        params![txn, rule, detail],
    )?;
    Ok(inserted)
}

/// Rule amount text: cents → `$500.00`, sign-free (flow-independent).
fn units(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// Whether `row` matches `rule`: magnitude over the minimum, in the rule's
/// category or a direct subcategory when set, merchant (raw description
/// when there is none) containing the pattern case-insensitively when set,
/// and on the rule's account when set.
fn rule_matches(conn: &Connection, rule: &FlagRule, row: &Candidate) -> Result<bool> {
    if row.amount_cents.abs() <= rule.min_amount_cents {
        return Ok(false);
    }
    if let Some(cat) = rule.category_id {
        let Some(row_cat) = row.category_id else {
            return Ok(false);
        };
        let hit: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM categories WHERE id = ?1 AND (id = ?2 OR parent_id = ?2)",
                params![row_cat, cat],
                |r| r.get(0),
            )
            .optional()?;
        if hit.is_none() {
            return Ok(false);
        }
    }
    if let Some(p) = &rule.merchant_pattern {
        let hay = row.merchant.as_deref().unwrap_or(&row.description);
        if !hay.to_lowercase().contains(&p.to_lowercase()) {
            return Ok(false);
        }
    }
    Ok(rule.account_id.is_none_or(|acct| row.account_id == acct))
}

/// One `custom` flag per (enabled rule, matching candidate) pair (035 AC1);
/// idempotent via the `(transaction_id, 'custom', rule_id)` conflict key.
fn detect_custom(conn: &Connection, candidates: &[Candidate], rules: &[FlagRule]) -> Result<usize> {
    let mut created = 0;
    for rule in rules.iter().filter(|r| r.enabled) {
        let detail = format!("Over {}", units(rule.min_amount_cents));
        for row in candidates {
            if rule_matches(conn, rule, row)? {
                created += insert_rule_flag(conn, row.id, rule.id, &detail)?;
            }
        }
    }
    Ok(created)
}

/// Re-apply one rule to all of history (035 AC2): flags every flaggable
/// transaction the rule matches and returns how many flags were created.
/// Idempotent like [`detect_custom`], and a dismissed flag is never
/// recreated (the conflict key covers every status). Unknown ids error;
/// a disabled rule creates nothing.
pub fn rescan_flag_rule(conn: &Connection, rule_id: i64) -> Result<usize> {
    let rule = flag_rules::list_flag_rules(conn)?
        .into_iter()
        .find(|r| r.id == rule_id)
        .ok_or_else(|| DbError::InvalidFlagRule(format!("unknown flag rule {rule_id}")))?;
    if !rule.enabled {
        return Ok(0);
    }
    let candidates = candidates_where(conn, "1 = ?1", params![1])?;
    detect_custom(conn, &candidates, std::slice::from_ref(&rule))
}

/// One row of the flags list (AC5): the flag joined to the transaction
/// fields the page renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagRow {
    pub id: i64,
    pub transaction_id: i64,
    /// ISO posted date of the flagged transaction.
    pub posted_date: String,
    pub merchant: Option<String>,
    /// Signed cents as stored (negative = money out).
    pub amount_cents: i64,
    /// `Institution · Name`, as the Imports history spells it.
    pub account: String,
    /// `large`, `new_merchant` or `fx_fee`.
    pub kind: String,
    pub detail: Option<String>,
    /// `open`, `dismissed` or `confirmed`.
    pub status: String,
    /// The rule's name for `custom` flags (035 AC2); `None` for built-ins.
    pub rule_name: Option<String>,
}

/// Flags joined to their transactions, newest posted date first (newer
/// flag first on same-date ties). `status` narrows the list to one
/// status; `None` lists every status.
pub fn list_flags(conn: &Connection, status: Option<&str>) -> Result<Vec<FlagRow>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.transaction_id, t.posted_date, t.merchant, t.amount_cents,
                i.name || ' · ' || a.name, f.kind, f.detail, f.status, r.name
           FROM flags f
           JOIN transactions t ON t.id = f.transaction_id
           JOIN accounts a ON a.id = t.account_id
           JOIN institutions i ON i.id = a.institution_id
           LEFT JOIN flag_rules r ON r.id = f.rule_id
          WHERE (?1 IS NULL OR f.status = ?1)
          ORDER BY t.posted_date DESC, f.id DESC",
    )?;
    let rows = stmt.query_map(params![status], |r| {
        Ok(FlagRow {
            id: r.get(0)?,
            transaction_id: r.get(1)?,
            posted_date: r.get(2)?,
            merchant: r.get(3)?,
            amount_cents: r.get(4)?,
            account: r.get(5)?,
            kind: r.get(6)?,
            detail: r.get(7)?,
            status: r.get(8)?,
            rule_name: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Move a flag to a new status (`open`, `dismissed` or `confirmed`; the
/// schema CHECK rejects anything else). Refuses unknown flags. Flag writes
/// are not undo-journaled (022), so the toasts they report pass
/// `undo: None`.
pub fn set_flag_status(conn: &Connection, id: i64, status: &str) -> Result<()> {
    let updated = conn.execute(
        "UPDATE flags SET status = ?1 WHERE id = ?2",
        params![status, id],
    )?;
    if updated == 0 {
        return Err(DbError::UnknownFlag(id));
    }
    Ok(())
}

/// Flags still awaiting review — the Flags page's sidebar count (AC5).
pub fn open_flag_count(conn: &Connection) -> Result<usize> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM flags WHERE status = 'open'",
        [],
        |r| r.get(0),
    )?;
    Ok(n as usize)
}

#[cfg(test)]
mod custom_tests;
#[cfg(test)]
mod tests;
