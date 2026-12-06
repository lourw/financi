//! Report queries for the Reports page (item 024): [`monthly_review`]
//! for one month against its trailing half-year, and [`year_review`]
//! for a calendar year with its predecessor for Δ. Both reuse the
//! dashboard's expense rules: the window is a [`ViewFilter`] and every
//! condition comes from one [`FilterSql`] with `table = None`, so
//! transfers and hidden rows are always excluded and report totals
//! cannot drift from the charts. Money is positive cents: spend is
//! money out (refunds netted), income money in.

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, params_from_iter};

use crate::views::{FilterSql, MonthlySummary, ViewFilter, ViewNarrow, monthly_summary};
use crate::{DbError, Result};

#[cfg(test)]
mod tests;

const UNCATEGORIZED: &str = "Uncategorized";
const INCOME: &str = "Income";
const SPEND: &str = "Spend";

/// The first day of a `YYYY-MM` month.
fn month_start(month: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d").map_err(|_| DbError::BadMonth {
        month: month.to_string(),
    })
}

/// The first day of the month `delta` months away from `day`'s month.
pub(crate) fn shift_months(day: &NaiveDate, delta: i32) -> NaiveDate {
    let ix = day.year() * 12 + day.month0() as i32 + delta;
    NaiveDate::from_ymd_opt(ix.div_euclid(12), ix.rem_euclid(12) as u32 + 1, 1)
        .expect("month index within chrono's supported years")
}

fn year_filter(year: i32) -> Result<ViewFilter> {
    let pair = NaiveDate::from_ymd_opt(year, 1, 1).zip(NaiveDate::from_ymd_opt(year, 12, 31));
    let (from, to) = pair.ok_or_else(|| DbError::BadMonth {
        month: year.to_string(),
    })?;
    Ok(ViewFilter {
        from,
        to,
        ..Default::default()
    })
}

/// One category's month versus its trailing 6-month average. `id` is
/// `None` for `Uncategorized`; `change_pct` is `None` when the average
/// is zero (no meaningful percentage).
#[derive(Clone, Debug, PartialEq)]
pub struct CategoryChange {
    pub id: Option<i64>,
    pub name: String,
    pub cents: i64,
    pub avg_cents: f64,
    pub change_cents: i64,
    pub change_pct: Option<f64>,
}

/// One of the month's largest expense rows (positive cents).
#[derive(Clone, Debug, PartialEq)]
pub struct TopExpense {
    pub id: i64,
    pub date: String,
    pub merchant: Option<String>,
    pub description: String,
    pub cents: i64,
}

/// Everything [`monthly_review`] answers about one `YYYY-MM` month.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonthlyReview {
    pub month: String,
    pub spend_cents: i64,
    pub income_cents: i64,
    pub net_cents: i64,
    /// Average monthly spend over the six months *before* `month`.
    pub avg6_spend_cents: f64,
    /// `spend_cents` minus that average.
    pub spend_vs_avg_cents: i64,
    /// The five biggest non-zero |change| against the per-category
    /// trailing average, largest first (name asc on ties).
    pub category_changes: Vec<CategoryChange>,
    /// Spend-row merchants seen in `month` that never appeared before.
    pub new_merchants: Vec<String>,
    /// The ten largest expense rows of the month, biggest first.
    pub top_expenses: Vec<TopExpense>,
}

/// The review for one month: totals, spend vs the trailing 6-month
/// average, the five categories that moved the most against *their*
/// average, new merchants and the ten largest expenses.
pub fn monthly_review(conn: &Connection, month: &str) -> Result<MonthlyReview> {
    let start = month_start(month)?;
    let end = shift_months(&start, 1).pred_opt().expect("valid date");
    let window = ViewFilter {
        from: shift_months(&start, -6),
        to: end,
        ..Default::default()
    };
    // The grid covers the trailing six months plus the month itself.
    let s = monthly_summary(conn, &window, &ViewNarrow::default())?;
    let mi = s
        .months
        .iter()
        .position(|m| m == month)
        .unwrap_or_else(|| s.months.len().saturating_sub(1));
    let pseudo = |name: &str| -> &[i64] {
        s.rows
            .iter()
            .find(|r| r.id.is_none() && r.name == name)
            .map(|r| r.months.as_slice())
            .unwrap_or_default()
    };
    let cell = |row: &[i64]| row.get(mi).copied().unwrap_or(0);
    let avg = |row: &[i64]| match row.get(..mi) {
        Some(prev) if mi > 0 => prev.iter().sum::<i64>() as f64 / mi as f64,
        _ => 0.0,
    };
    let spend_row = pseudo(SPEND);
    let spend = cell(spend_row);

    let mut changes: Vec<CategoryChange> = s
        .rows
        .iter()
        .filter(|r| r.id.is_some() || r.name == UNCATEGORIZED)
        .map(|r| {
            let cents = r.months.get(mi).copied().unwrap_or(0);
            let avg = avg(&r.months);
            let change_cents = cents - avg.round() as i64;
            CategoryChange {
                id: r.id,
                name: r.name.clone(),
                cents,
                avg_cents: avg,
                change_cents,
                change_pct: (avg != 0.0).then(|| change_cents as f64 / avg * 100.0),
            }
        })
        .filter(|c| c.change_cents != 0)
        .collect();
    changes.sort_by(|a, b| {
        b.change_cents
            .abs()
            .cmp(&a.change_cents.abs())
            .then_with(|| a.name.cmp(&b.name))
    });
    changes.truncate(5);

    let one = ViewFilter {
        from: start,
        to: end,
        ..Default::default()
    };
    // `?1` is the window's `from` = the first day of `month`.
    let fs = FilterSql::new(&one, &ViewNarrow::default(), None);
    let new_merchants = conn
        .prepare_cached(&format!(
            "SELECT DISTINCT t.merchant FROM transactions t
               LEFT JOIN categories c ON c.id = t.category_id
              WHERE 1 = 1{} AND COALESCE(c.kind, 'expense') <> 'income'
                AND t.merchant IS NOT NULL AND t.merchant <> ''
                AND NOT EXISTS (SELECT 1 FROM transactions prev
                                  LEFT JOIN categories pc ON pc.id = prev.category_id
                                 WHERE prev.merchant = t.merchant
                                   AND prev.posted_date < ?1
                                   AND prev.hidden = 0
                                   AND COALESCE(pc.kind, 'expense') <> 'transfer')
              ORDER BY t.merchant",
            fs.sql
        ))?
        .query_map(params_from_iter(fs.args.iter().map(|a| a.as_ref())), |r| {
            r.get::<_, String>(0)
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let top_expenses = conn
        .prepare_cached(&format!(
            "SELECT t.id, t.posted_date, t.merchant, t.description_raw, -t.amount_cents
               FROM transactions t
               LEFT JOIN categories c ON c.id = t.category_id
              WHERE 1 = 1{} AND COALESCE(c.kind, 'expense') <> 'income'
                AND t.amount_cents < 0
              ORDER BY t.amount_cents, t.id
              LIMIT 10",
            fs.sql
        ))?
        .query_map(params_from_iter(fs.args.iter().map(|a| a.as_ref())), |r| {
            Ok(TopExpense {
                id: r.get(0)?,
                date: r.get(1)?,
                merchant: r.get(2)?,
                description: r.get(3)?,
                cents: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    Ok(MonthlyReview {
        month: month.to_string(),
        spend_cents: spend,
        income_cents: cell(pseudo(INCOME)),
        net_cents: cell(pseudo(INCOME)) - spend,
        avg6_spend_cents: avg(spend_row),
        spend_vs_avg_cents: spend - avg(spend_row).round() as i64,
        category_changes: changes,
        new_merchants,
        top_expenses,
    })
}

/// One merchant's spend in a year: net cents and row count.
#[derive(Clone, Debug, PartialEq)]
pub struct MerchantTotal {
    pub merchant: String,
    pub total_cents: i64,
    pub count: i64,
}

/// One year's report totals: the category × month grid (parents with
/// children, plus the `Uncategorized` row and the `Income`, `Spend` and
/// `Net` rows, so income per month rides along) and the top 20 merchants.
#[derive(Clone, Debug, PartialEq)]
pub struct YearTotals {
    pub summary: MonthlySummary,
    pub top_merchants: Vec<MerchantTotal>,
}

/// [`year_review`]'s answer: `totals` for the year and the identical
/// `previous` totals for the year before, so every figure gets a Δ.
#[derive(Clone, Debug, PartialEq)]
pub struct YearReview {
    pub year: i32,
    pub totals: YearTotals,
    pub previous: YearTotals,
}

/// The year in review: category × month totals (parents with children),
/// income per month and top 20 merchants, for `year` and the previous
/// year (for Δ).
pub fn year_review(conn: &Connection, year: i32) -> Result<YearReview> {
    let totals = year_totals(conn, year)?;
    let previous = year_totals(conn, year - 1)?;
    Ok(YearReview {
        year,
        totals,
        previous,
    })
}

fn year_totals(conn: &Connection, year: i32) -> Result<YearTotals> {
    let filter = year_filter(year)?;
    let summary = monthly_summary(conn, &filter, &ViewNarrow::default())?;
    let fs = FilterSql::new(&filter, &ViewNarrow::default(), None);
    let top_merchants = conn
        .prepare_cached(&format!(
            "SELECT t.merchant, -SUM(t.amount_cents), COUNT(*)
               FROM transactions t
               LEFT JOIN categories c ON c.id = t.category_id
              WHERE 1 = 1{} AND COALESCE(c.kind, 'expense') <> 'income'
                AND t.merchant IS NOT NULL AND t.merchant <> ''
              GROUP BY t.merchant
              ORDER BY -SUM(t.amount_cents) DESC, t.merchant ASC
              LIMIT 20",
            fs.sql
        ))?
        .query_map(params_from_iter(fs.args.iter().map(|a| a.as_ref())), |r| {
            Ok(MerchantTotal {
                merchant: r.get(0)?,
                total_cents: r.get(1)?,
                count: r.get(2)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(YearTotals {
        summary,
        top_merchants,
    })
}
