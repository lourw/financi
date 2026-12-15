//! Custom flag rules (034): storage; rule evaluation comes later.

use crate::{DbError, Result};
use rusqlite::{Connection, Error as SqliteErr, params};

/// One row of `flag_rules`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagRule {
    pub id: i64,
    pub name: String,
    pub min_amount_cents: i64,
    pub category_id: Option<i64>,
    pub merchant_pattern: Option<String>,
    pub account_id: Option<i64>,
    pub enabled: bool,
}

/// Fields for a new rule; new rules start enabled.
#[derive(Debug, Clone, Default)]
pub struct NewFlagRule {
    pub name: String,
    pub min_amount_cents: i64,
    pub category_id: Option<i64>,
    pub merchant_pattern: Option<String>,
    pub account_id: Option<i64>,
}

/// Rejects blank names and non-positive amounts. T3's update reuses this.
fn validate(rule: &NewFlagRule) -> Result<()> {
    if rule.name.trim().is_empty() {
        return Err(DbError::InvalidFlagRule("A flag rule needs a name".into()));
    }
    if rule.min_amount_cents <= 0 {
        let msg = "A flag rule needs a positive amount";
        return Err(DbError::InvalidFlagRule(msg.into()));
    }
    Ok(())
}

/// 0 rows changed is an unknown id, not a silent no-op.
fn touched(n: usize) -> Result<()> {
    (n > 0)
        .then_some(())
        .ok_or_else(|| DbError::InvalidFlagRule("unknown flag rule".into()))
}

/// Insert a rule (name trimmed, empty pattern NULL); dup `lower(name)` refused.
pub fn create_flag_rule(conn: &Connection, rule: &NewFlagRule) -> Result<i64> {
    validate(rule)?;
    let name = rule.name.trim();
    let p = rule.merchant_pattern.as_deref().unwrap_or_default().trim();
    let pattern = (!p.is_empty()).then_some(p);
    let (cents, cat, acct) = (rule.min_amount_cents, rule.category_id, rule.account_id);
    conn.execute(
        "INSERT INTO flag_rules (name, min_amount_cents, category_id, merchant_pattern,
                                 account_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![name, cents, cat, pattern, acct],
    )
    .map_err(|e| match e {
        SqliteErr::SqliteFailure(_, Some(m)) if m.starts_with("UNIQUE constraint failed") => {
            DbError::InvalidFlagRule(format!("A flag named {name} already exists"))
        }
        other => other.into(),
    })?;
    Ok(conn.last_insert_rowid())
}

/// Replace a rule's fields (same trim and dup rule); `enabled` keeps.
pub fn update_flag_rule(conn: &Connection, id: i64, rule: &NewFlagRule) -> Result<()> {
    validate(rule)?;
    let name = rule.name.trim();
    let p = rule.merchant_pattern.as_deref().unwrap_or_default().trim();
    let pattern = (!p.is_empty()).then_some(p);
    let (cents, cat, acct) = (rule.min_amount_cents, rule.category_id, rule.account_id);
    let n = conn
        .execute(
            "UPDATE flag_rules SET name = ?1, min_amount_cents = ?2, category_id = ?3,
                     merchant_pattern = ?4, account_id = ?5 WHERE id = ?6",
            params![name, cents, cat, pattern, acct, id],
        )
        .map_err(|e| match e {
            SqliteErr::SqliteFailure(_, Some(m)) if m.starts_with("UNIQUE constraint failed") => {
                DbError::InvalidFlagRule(format!("A flag named {name} already exists"))
            }
            other => other.into(),
        })?;
    touched(n)
}

/// Enable or disable a rule.
pub fn set_flag_rule_enabled(conn: &Connection, id: i64, on: bool) -> Result<()> {
    let n = conn.execute("UPDATE flag_rules SET enabled = ?1 WHERE id = ?2", (on, id))?;
    touched(n)
}

/// Delete a rule; its `flags` rows cascade with it.
pub fn delete_flag_rule(conn: &Connection, id: i64) -> Result<()> {
    touched(conn.execute("DELETE FROM flag_rules WHERE id = ?1", [id])?)
}

/// Every rule, alphabetical case-insensitively.
pub fn list_flag_rules(conn: &Connection) -> Result<Vec<FlagRule>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, min_amount_cents, category_id, merchant_pattern, account_id,
                enabled FROM flag_rules ORDER BY lower(name)",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(FlagRule {
            id: r.get(0)?,
            name: r.get(1)?,
            min_amount_cents: r.get(2)?,
            category_id: r.get(3)?,
            merchant_pattern: r.get(4)?,
            account_id: r.get(5)?,
            enabled: r.get::<_, i64>(6)? != 0,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests;
