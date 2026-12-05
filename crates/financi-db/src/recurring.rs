//! Recurring-charge detection and listing (v1.3, AC2/AC4): find merchants
//! charged on a weekly, monthly, quarterly or yearly cadence and record the
//! series in `recurring_series` (migration 0008).
//!
//! Only expenses (`amount_cents < 0`, not hidden) are considered; the group
//! key is the *cleaned* merchant ([`financi_core::parse::merchant`] over
//! `description_raw`), same as the categorize queue. For each merchant the
//! rows are sorted by date and, for each candidate cadence, the longest
//! chain is built greedily: consecutive gaps must fall within ±20 % of the
//! cadence, so real-world jitter (28–31 day "months") still matches. A
//! chain of at least 3 occurrences is a series only if every amount stays
//! within ±15 % of the chain's median — one price step keeps the series,
//! a merchant with wildly varying amounts is not one.
//!
//! [`detect_recurring`] upserts by merchant, keeping a `status` the user
//! already confirmed or ignored, and rebuilds each series' members.
//! [`list_recurring`] reads the stored series back with the AC4 display
//! signals — next expected charge, yearly cost, price increase, stopped —
//! computed against a caller-supplied `today` (never the wall clock).

use std::collections::HashMap;

use chrono::{Duration, NaiveDate};
use financi_core::parse::merchant;
use rusqlite::{Connection, params};

use crate::{DbError, Result};

/// Cadences in days to try: weekly, monthly, quarterly, yearly.
const CADENCES: [i64; 4] = [7, 30, 91, 365];
/// A series needs at least this many occurrences.
const MIN_OCCURRENCES: usize = 3;

/// A detected recurring series as stored in `recurring_series`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringSeries {
    pub id: i64,
    pub merchant: String,
    pub cadence_days: i64,
    pub amount_cents: i64,
    pub first_seen: String,
    pub last_seen: String,
    pub status: String,
}

/// A series with the AC4 display signals computed for one "today":
/// next expected charge, yearly cost, price increase and stopped flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringRow {
    pub id: i64,
    pub merchant: String,
    pub cadence_days: i64,
    /// Latest member charge (signed cents).
    pub last_amount_cents: i64,
    pub last_date: String,
    /// `last_date + cadence_days` (`%Y-%m-%d`).
    pub next_expected: String,
    /// `last_amount_cents * 365 / cadence_days` (signed).
    pub yearly_cost_cents: i64,
    /// Latest amount more than 5 % above the previous (by absolute value).
    pub price_up: bool,
    /// No charge for more than 1.5 cadences past the expected date.
    pub stopped: bool,
    pub status: String,
}

/// One expense row, pre-parsed for detection.
#[derive(Clone)]
struct Tx {
    id: i64,
    date: NaiveDate,
    amount: i64,
}

/// Detect recurring expenses and upsert them into `recurring_series`.
/// Returns the stored rows of the merchants detected on this run, sorted
/// by merchant. Merchants that no longer form a series keep their row
/// (and status); only the detected ones get their members rebuilt.
pub fn detect_recurring(conn: &Connection) -> Result<Vec<RecurringSeries>> {
    // Group expense rows by cleaned merchant. Rows with an empty merchant
    // or an unparseable date cannot form a meaningful series.
    let mut by_merchant: HashMap<String, Vec<Tx>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, description_raw, posted_date, amount_cents
               FROM transactions
              WHERE amount_cents < 0 AND hidden = 0",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (id, description_raw, posted_date, amount_cents) = row?;
            let merchant = merchant(&description_raw);
            if merchant.is_empty() {
                continue;
            }
            if let Ok(date) = NaiveDate::parse_from_str(&posted_date, "%Y-%m-%d") {
                by_merchant.entry(merchant).or_default().push(Tx {
                    id,
                    date,
                    amount: amount_cents,
                });
            }
        }
    }

    let mut detected: Vec<(String, i64, Vec<Tx>)> = Vec::new();
    for (merchant, mut txs) in by_merchant {
        if txs.len() < MIN_OCCURRENCES {
            continue;
        }
        txs.sort_by_key(|t| (t.date, t.id));
        if let Some((cadence, members)) = best_series(&txs) {
            detected.push((merchant, cadence, members.into_iter().cloned().collect()));
        }
    }
    detected.sort_by(|a, b| a.0.cmp(&b.0));

    // rusqlite 0.37's `unchecked_transaction` is a plain BEGIN: it cannot
    // nest. Standalone runs (autocommit) wrap their writes in one
    // transaction; inside a caller's open transaction — the import-commit
    // and rule-write hooks — the writes join it directly, like the
    // `detect_flags` statements do, and become visible or roll back with
    // that transaction.
    let guard = if conn.is_autocommit() {
        Some(conn.unchecked_transaction()?)
    } else {
        None
    };
    let tx = guard.as_deref().unwrap_or(conn);
    let mut found = Vec::new();
    for (merchant, cadence, members) in detected {
        let amounts: Vec<i64> = members.iter().map(|t| t.amount).collect();
        let amount_cents = median(&amounts);
        let first_seen = members[0].date.format("%Y-%m-%d").to_string();
        let last_seen = members[members.len() - 1]
            .date
            .format("%Y-%m-%d")
            .to_string();
        tx.execute(
            "INSERT INTO recurring_series
                (merchant, cadence_days, amount_cents, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(merchant) DO UPDATE SET
                cadence_days = excluded.cadence_days,
                amount_cents = excluded.amount_cents,
                first_seen   = excluded.first_seen,
                last_seen    = excluded.last_seen,
                status       = CASE WHEN recurring_series.status = 'auto'
                                    THEN 'auto'
                                    ELSE recurring_series.status
                               END",
            params![merchant, cadence, amount_cents, first_seen, last_seen],
        )?;
        let id: i64 = tx.query_row(
            "SELECT id FROM recurring_series WHERE merchant = ?1",
            [&merchant],
            |r| r.get(0),
        )?;
        tx.execute("DELETE FROM recurring_members WHERE series_id = ?1", [id])?;
        for t in &members {
            tx.execute(
                "INSERT INTO recurring_members (series_id, transaction_id) VALUES (?1, ?2)",
                params![id, t.id],
            )?;
        }
        found.push(tx.query_row(
            "SELECT id, merchant, cadence_days, amount_cents, first_seen, last_seen, status
               FROM recurring_series
              WHERE id = ?1",
            [id],
            |r| {
                Ok(RecurringSeries {
                    id: r.get(0)?,
                    merchant: r.get(1)?,
                    cadence_days: r.get(2)?,
                    amount_cents: r.get(3)?,
                    first_seen: r.get(4)?,
                    last_seen: r.get(5)?,
                    status: r.get(6)?,
                })
            },
        )?);
    }
    if let Some(guard) = guard {
        guard.commit()?;
    }
    Ok(found)
}

/// List the stored series with their AC4 signals, sorted by merchant.
/// `today` is passed in — never read from the wall clock — so views and
/// tests pin it. Ignored series are excluded unless `include_ignored`.
/// Series whose stored `last_seen` is corrupt, or which have lost all
/// member transactions, are skipped: no signal could be computed.
pub fn list_recurring(
    conn: &Connection,
    today: NaiveDate,
    include_ignored: bool,
) -> Result<Vec<RecurringRow>> {
    let mut series: Vec<(i64, String, i64, String, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, merchant, cadence_days, last_seen, status
               FROM recurring_series
              WHERE ?1 OR status <> 'ignored'
              ORDER BY merchant",
        )?;
        let rows = stmt.query_map([include_ignored], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        for row in rows {
            series.push(row?);
        }
    }
    let mut member_amounts = conn.prepare(
        "SELECT t.amount_cents
           FROM recurring_members rm
           JOIN transactions t ON t.id = rm.transaction_id
          WHERE rm.series_id = ?1
          ORDER BY t.posted_date, t.id",
    )?;

    let mut rows = Vec::with_capacity(series.len());
    for (id, merchant, cadence_days, last_date, status) in series {
        let amounts: Vec<i64> = member_amounts
            .query_map([id], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<_>>()?;
        let (Some(last_amount), Some(last)) = (
            amounts.last().copied(),
            NaiveDate::parse_from_str(&last_date, "%Y-%m-%d").ok(),
        ) else {
            continue;
        };
        let Some(next) = last.checked_add_signed(Duration::days(cadence_days)) else {
            continue;
        };
        rows.push(RecurringRow {
            price_up: amounts.len() >= 2
                && last_amount.abs() * 100 > amounts[amounts.len() - 2].abs() * 105,
            // More than 1.5 cadences without a charge, in exact integer
            // math: (today - last) * 2 > cadence * 3.
            stopped: (today - last).num_days() * 2 > cadence_days * 3,
            next_expected: next.format("%Y-%m-%d").to_string(),
            yearly_cost_cents: last_amount * 365 / cadence_days,
            id,
            merchant,
            cadence_days,
            last_amount_cents: last_amount,
            last_date,
            status,
        });
    }
    Ok(rows)
}

/// Move a series to a new status (`auto`, `confirmed` or `ignored`; the
/// schema CHECK rejects anything else). Refuses unknown series. Recurring
/// writes are not undo-journaled (022), like flags, so the toasts the
/// Recurring page reports pass `undo: None`.
pub fn set_recurring_status(conn: &Connection, id: i64, status: &str) -> Result<()> {
    let updated = conn.execute(
        "UPDATE recurring_series SET status = ?1 WHERE id = ?2",
        params![status, id],
    )?;
    if updated == 0 {
        return Err(DbError::UnknownSeries(id));
    }
    Ok(())
}

/// The best series among the sorted rows of one merchant: for each
/// cadence, the longest date chain whose amounts pass the check; the
/// candidate with the most occurrences wins (ties go to the shorter
/// cadence). `None` when no cadence yields at least [`MIN_OCCURRENCES`].
fn best_series(txs: &[Tx]) -> Option<(i64, Vec<&Tx>)> {
    let mut best: Option<(i64, Vec<&Tx>)> = None;
    for &cadence in &CADENCES {
        let chain = longest_chain(txs, cadence);
        if chain.len() >= MIN_OCCURRENCES
            && amounts_within_median(&chain)
            && best.as_ref().is_none_or(|(_, b)| chain.len() > b.len())
        {
            best = Some((cadence, chain));
        }
    }
    best
}

/// Greedy chain: from each start row, take every later row whose gap from
/// the previous taken row is within ±20 % of `cadence`; keep the longest.
fn longest_chain(txs: &[Tx], cadence: i64) -> Vec<&Tx> {
    let mut best: Vec<&Tx> = Vec::new();
    for start in 0..txs.len() {
        let mut chain: Vec<&Tx> = vec![&txs[start]];
        for t in &txs[start + 1..] {
            let gap = (t.date - chain[chain.len() - 1].date).num_days();
            if gap * 100 >= cadence * 80 && gap * 100 <= cadence * 120 {
                chain.push(t);
            }
        }
        if chain.len() > best.len() {
            best = chain;
        }
    }
    best
}

/// Every amount within ±15 % of the median (inclusive), so one price step
/// keeps the series. Signed cents; the comparison uses absolute values.
fn amounts_within_median(txs: &[&Tx]) -> bool {
    let amounts: Vec<i64> = txs.iter().map(|t| t.amount).collect();
    let median = median(&amounts);
    txs.iter()
        .all(|t| (t.amount - median).abs() * 100 <= median.abs() * 15)
}

/// Median of the values (upper middle for even counts).
fn median(values: &[i64]) -> i64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

#[cfg(test)]
mod tests;
