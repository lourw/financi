//! Forecast query (item 026, AC1/AC3): the next one to three calendar
//! months of expected income, bills and variable spend.
//!
//! Bills and income come from the stored recurring series
//! ([`crate::recurring::list_recurring`] with `include_ignored = false`):
//! stopped series are skipped, and every projected occurrence uses the
//! series' latest member amount, so a price-increased series forecasts
//! its new price. Occurrences start at the series' next expected date and
//! step by its cadence while they land inside the window (never before
//! `today`). Variable spend is the typical monthly spend of everything
//! *not* in a series: per category, the median of its monthly totals over
//! the six full months before `today`'s month, summed over categories —
//! the same spend rules as the dashboard (expense-kind or uncategorized,
//! hidden and transfer rows excluded). Money is signed cents throughout:
//! negative = money out, and `net = income + bills + variable`.

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::Connection;

use crate::recurring::list_recurring;
use crate::reports::shift_months;
use crate::{DbError, Result};

/// One projected calendar month of the forecast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForecastMonth {
    /// The calendar month, `YYYY-MM`.
    pub month: String,
    /// Expected income (positive): occurrences of positive-amount series.
    pub recurring_income_cents: i64,
    /// Expected bills `(merchant, amount, date)`, signed amounts, sorted
    /// by date then merchant.
    pub bills: Vec<(String, i64, NaiveDate)>,
    /// Typical monthly variable spend (negative): the trailing 6-month
    /// per-category median of non-recurring expense, summed. Same value
    /// in every projected month.
    pub variable_spend_cents: i64,
    /// `recurring_income_cents + sum(bills) + variable_spend_cents`.
    pub net_cents: i64,
}

/// The forecast for the `months` (1..=3) calendar months starting with
/// `today`'s. `today` is passed in — never read from the wall clock — so
/// tests pin it.
pub fn forecast(conn: &Connection, months: u32, today: NaiveDate) -> Result<Vec<ForecastMonth>> {
    if !(1..=3).contains(&months) {
        return Err(DbError::BadForecastMonths(months));
    }
    let start_ix = month_ix(&today);
    let end_ix = start_ix + months as i32 - 1;

    // Project each active (non-ignored, non-stopped) series forward.
    let mut income = vec![0i64; months as usize];
    let mut bills: Vec<Vec<(String, i64, NaiveDate)>> = vec![Vec::new(); months as usize];
    for row in list_recurring(conn, today, false)? {
        if row.stopped || row.cadence_days <= 0 {
            continue;
        }
        let Ok(mut date) = NaiveDate::parse_from_str(&row.next_expected, "%Y-%m-%d") else {
            continue;
        };
        while month_ix(&date) <= end_ix {
            if date >= today {
                let slot = (month_ix(&date) - start_ix) as usize;
                if row.last_amount_cents >= 0 {
                    income[slot] += row.last_amount_cents;
                } else {
                    bills[slot].push((row.merchant.clone(), row.last_amount_cents, date));
                }
            }
            match date.checked_add_signed(Duration::days(row.cadence_days)) {
                Some(next) => date = next,
                None => break,
            }
        }
    }

    let variable = variable_spend_cents(conn, today)?;
    let mut out = Vec::with_capacity(months as usize);
    for (i, mut month_bills) in bills.into_iter().enumerate() {
        month_bills.sort_by(|a, b| (a.2, &a.0).cmp(&(b.2, &b.0)));
        let bills_total: i64 = month_bills.iter().map(|b| b.1).sum();
        out.push(ForecastMonth {
            month: label(start_ix + i as i32),
            recurring_income_cents: income[i],
            variable_spend_cents: variable,
            net_cents: income[i] + bills_total + variable,
            bills: month_bills,
        });
    }
    Ok(out)
}

/// The typical monthly variable spend: per category (`None` =
/// uncategorized), the median of its monthly spend totals over the six
/// full months before `today`'s month, summed. Rows that are members of
/// any series are excluded — recurring charges are forecast separately.
fn variable_spend_cents(conn: &Connection, today: NaiveDate) -> Result<i64> {
    let mut monthly: BTreeMap<Option<i64>, Vec<i64>> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT t.category_id, SUM(t.amount_cents)
               FROM transactions t
               LEFT JOIN categories c ON c.id = t.category_id
              WHERE t.hidden = 0
                AND (c.kind = 'expense' OR t.category_id IS NULL)
                AND t.posted_date >= ?1 AND t.posted_date < ?2
                AND NOT EXISTS (SELECT 1 FROM recurring_members rm
                                 WHERE rm.transaction_id = t.id)
              GROUP BY strftime('%Y-%m', t.posted_date), t.category_id",
        )?;
        let from = shift_months(&today, -6).format("%Y-%m-%d").to_string();
        let to = shift_months(&today, 0).format("%Y-%m-%d").to_string();
        let rows = stmt.query_map([from.as_str(), to.as_str()], |r| {
            Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (category, cents) = row?;
            monthly.entry(category).or_default().push(cents);
        }
    }
    Ok(monthly.values().map(|totals| median(totals)).sum())
}

/// Median of the values (upper middle for even counts), as in
/// [`crate::recurring`].
fn median(values: &[i64]) -> i64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

/// Months since year 0, the arithmetic month index.
fn month_ix(day: &NaiveDate) -> i32 {
    day.year() * 12 + day.month0() as i32
}

/// The `YYYY-MM` label of a month index.
fn label(ix: i32) -> String {
    format!("{:04}-{:02}", ix.div_euclid(12), ix.rem_euclid(12) + 1)
}

#[cfg(test)]
mod tests;
