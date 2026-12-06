//! Filter model and filtered dashboard queries (task 3.1).
//!
//! [`ViewFilter`] is the single filter shared by the dashboard queries:
//! [`spend_by_category`] feeds the category chart and legend,
//! [`monthly_summary`] the monthly grid, and [`dashboard`] runs the two in
//! one pass over the same rows. [`list_transactions_filtered`] adds the
//! table-only [`TxTableFilter`]. Every query writes its `WHERE` conditions
//! from one [`FilterSql`] (3.88) so they cannot drift apart. With the
//! default (open) filter the spend rules agree with the reference query
//! kept for tests, `spend_by_parent_category`.
//!
//! Classification rules (both queries):
//!
//! - **Spend**: rows whose category kind is `expense`, *or* that are
//!   uncategorized, *or* whose kind is `transfer` when
//!   [`ViewFilter::include_transfers`]. Shown positive:
//!   `spend = -(sum of amount_cents)`, so refunds (positive amounts inside a
//!   spend category) net against their category.
//! - **Income**: rows whose category kind is `income`, shown positive:
//!   `income = sum of amount_cents`.
//! - Hidden rows are always excluded; `from` and `to` are inclusive; an
//!   empty [`ViewFilter::account_ids`] means all accounts.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, ToSql, params, params_from_iter};

use crate::Result;
use crate::import::TransactionRow;

/// The dashboard filter shared by [`spend_by_category`] and
/// [`monthly_summary`].
///
/// `from` and `to` are inclusive calendar dates; empty `account_ids` means
/// every account. [`Default`] is the open filter: a date range covering
/// everything, all accounts, transfers excluded.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewFilter {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub account_ids: Vec<i64>,
    pub include_transfers: bool,
}

impl Default for ViewFilter {
    fn default() -> Self {
        Self {
            // The open-range sentinels shared with the date presets
            // (`financi_core::dates`): full four-digit years, because
            // `posted_date` is compared as a `YYYY-MM-DD` string, and
            // chrono renders out-of-range years with a sign that breaks
            // that ordering.
            from: financi_core::dates::ALL_TIME_FROM,
            to: financi_core::dates::ALL_TIME_TO,
            account_ids: Vec::new(),
            include_transfers: false,
        }
    }
}

/// Which column the dashboard transaction table is ordered by (task 3.4;
/// Account, Description and Category added by task 3.44).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxSortColumn {
    Date,
    Account,
    Description,
    Category,
    Amount,
}

/// The `ORDER BY` key for a sort column (3.44): what the table's cell
/// shows, case-insensitively for the text columns (`COLLATE NOCASE`);
/// `Uncategorized` sorts by its label like any category name.
fn sort_key(column: TxSortColumn) -> &'static str {
    match column {
        TxSortColumn::Date => "t.posted_date",
        TxSortColumn::Amount => "t.amount_cents",
        TxSortColumn::Account => "(i.name || ' · ' || a.name) COLLATE NOCASE",
        TxSortColumn::Description => "trim(t.description_raw) COLLATE NOCASE",
        TxSortColumn::Category => "COALESCE(c.name, 'Uncategorized') COLLATE NOCASE",
    }
}

/// The table's ordering: a [`TxSortColumn`] and its direction. The default
/// is date, newest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TxSort {
    pub column: TxSortColumn,
    pub descending: bool,
}

impl Default for TxSort {
    fn default() -> Self {
        Self {
            column: TxSortColumn::Date,
            descending: true,
        }
    }
}

/// The dashboard's view-wide narrowing (3.46): the conditions every
/// dashboard query applies — chart, summary grid and table alike — so a
/// search or toggle narrows the whole page, not just the table. The table
/// owns this through [`TxTableFilter::narrow`]; the aggregate queries take
/// it directly. With [`Default`] nothing is narrowed: no search text, all
/// categories, hidden rows excluded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewNarrow {
    /// Case-insensitive substring matched against `description_raw`,
    /// `merchant`, `note` and tag names (025 T2); a `#tag` token in the
    /// term is an exact tag-name condition instead and is dropped from
    /// the free text. Empty or `None` matches everything.
    pub search: Option<String>,
    /// Restrict to uncategorized rows (`category_id IS NULL`).
    pub uncategorized_only: bool,
    /// Include hidden rows; when false they are left out.
    pub show_hidden: bool,
    /// 025 T2: keep only rows carrying at least one of these tag ids;
    /// empty means no tag narrowing.
    pub tags: Vec<i64>,
}

/// The dashboard table's query parameters beyond the shared [`ViewFilter`]
/// (task 3.4): the view-wide [`ViewNarrow`], a selected category (parent or
/// child), an optional month and the sort. With [`Default`] the query is
/// the plain browse table: nothing narrowed, no category, no month, newest
/// first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TxTableFilter {
    /// The search and the two toggles, shared with the chart and summary.
    pub narrow: ViewNarrow,
    /// A category id, matched whether it is a parent (its children's rows)
    /// or a child (that child's rows).
    pub category_id: Option<i64>,
    /// A `YYYY-MM` month, matched against the start of `posted_date`.
    pub month: Option<String>,
    pub sort: TxSort,
}

/// One SQL `WHERE` fragment with its bound arguments, built once per query
/// from the shared [`ViewFilter`] and, for the transaction table, its
/// [`TxTableFilter`] (3.88), so every dashboard query applies the filter
/// conditions identically.
///
/// `sql` is a chain of `AND` conditions to append after `WHERE 1 = 1`; its
/// numbered placeholders run `?1`..=`?N` in the order of `args`, so a query
/// adding its own arguments must number its placeholders from
/// `args.len() + 1` on. The fragment references the transactions table as
/// `t` and its `LEFT JOIN`ed categories as `c`; queries using it must
/// alias them so.
pub struct FilterSql {
    pub sql: String,
    pub args: Vec<Box<dyn ToSql>>,
}

impl FilterSql {
    /// The conditions for a shared filter and the view-wide narrowing
    /// (3.46): the inclusive date range, the account list (empty means
    /// every account), transfers excluded unless requested, the search,
    /// the uncategorized-only toggle and hidden rows excluded unless
    /// `narrow` shows them. When a table filter is given its own
    /// conditions are appended too: the category and month selections
    /// (its narrowing rides the `narrow` argument — pass
    /// `&table.narrow`, so the table and the aggregate queries can never
    /// diverge on it).
    pub fn new(filter: &ViewFilter, narrow: &ViewNarrow, table: Option<&TxTableFilter>) -> Self {
        let mut fs = Self {
            sql: String::new(),
            args: Vec::new(),
        };
        let from = fs.push_arg(Box::new(filter.from.format("%Y-%m-%d").to_string()));
        let to = fs.push_arg(Box::new(filter.to.format("%Y-%m-%d").to_string()));
        fs.push_sql(&format!(
            " AND t.posted_date >= {from} AND t.posted_date <= {to}"
        ));
        if !filter.account_ids.is_empty() {
            let marks: Vec<String> = filter
                .account_ids
                .iter()
                .map(|id| fs.push_arg(Box::new(*id)))
                .collect();
            fs.push_sql(" AND t.account_id IN (");
            fs.push_sql(&marks.join(", "));
            fs.push_sql(")");
        }
        if !filter.include_transfers {
            // 21 T3: excluding transfers never excludes a *selected*
            // transfer category: picking Transfers (or one of its children)
            // in the table implies showing transfers, whatever the shared
            // toggle says. The `sel` lookup is on the selected id only, so
            // the aggregate queries (which pass no table) keep excluding.
            match table.and_then(|t| t.category_id) {
                None => fs.push_sql(" AND COALESCE(c.kind, 'expense') <> 'transfer'"),
                Some(cat) => {
                    let a = fs.push_arg(Box::new(cat));
                    fs.push_sql(&format!(
                        " AND (COALESCE(c.kind, 'expense') <> 'transfer' \
                           OR EXISTS (SELECT 1 FROM categories sel \
                                        LEFT JOIN categories sp ON sp.id = sel.parent_id \
                                       WHERE sel.id = {a} \
                                         AND (sel.kind = 'transfer' OR sp.kind = 'transfer')))"
                    ));
                }
            }
        }
        if narrow.uncategorized_only {
            fs.push_sql(" AND t.category_id IS NULL");
        }
        // 025 T2: the Tags popover narrows to rows carrying any of the
        // selected tags.
        if !narrow.tags.is_empty() {
            let marks: Vec<String> = narrow
                .tags
                .iter()
                .map(|id| fs.push_arg(Box::new(*id)))
                .collect();
            fs.push_sql(
                " AND EXISTS (SELECT 1 FROM transaction_tags tt \
                  WHERE tt.transaction_id = t.id AND tt.tag_id IN (",
            );
            fs.push_sql(&marks.join(", "));
            fs.push_sql("))");
        }
        // Case-insensitive substring on the raw stored strings. Case folding is
        // ASCII-only: SQLite's `lower()` and Rust's `str::to_lowercase` are used
        // on the term, so non-ASCII letters (e.g. an accented "café") are matched
        // case-sensitively against the stored text. Good enough for v1; a
        // locale-aware fold would need an ICU-backed SQLite build.
        // 025 T2: the free text also matches notes and tag names, and a `#tag`
        // token is an exact (still ASCII case-insensitive) tag-name condition.
        if let Some(term) = narrow.search.as_ref().filter(|s| !s.is_empty()) {
            let mut tag_terms: Vec<String> = Vec::new();
            let mut words: Vec<&str> = Vec::new();
            for tok in term.split_whitespace() {
                match tok.strip_prefix('#') {
                    Some(name) if !name.is_empty() => tag_terms.push(name.to_lowercase()),
                    _ => words.push(tok),
                }
            }
            for name in tag_terms {
                let a = fs.push_arg(Box::new(name));
                fs.push_sql(&format!(
                    " AND EXISTS (SELECT 1 FROM transaction_tags tt \
                       JOIN tags tg ON tg.id = tt.tag_id \
                      WHERE tt.transaction_id = t.id AND lower(tg.name) = {a})"
                ));
            }
            let free = words.join(" ").to_lowercase();
            if !free.is_empty() {
                let a = fs.push_arg(Box::new(free.clone()));
                let b = fs.push_arg(Box::new(free.clone()));
                let c = fs.push_arg(Box::new(free.clone()));
                let d = fs.push_arg(Box::new(free));
                fs.push_sql(&format!(
                    " AND (instr(lower(t.description_raw), {a}) > 0 \
                       OR instr(lower(COALESCE(t.merchant, '')), {b}) > 0 \
                       OR instr(lower(COALESCE(t.note, '')), {c}) > 0 \
                       OR EXISTS (SELECT 1 FROM transaction_tags tt \
                                    JOIN tags tg ON tg.id = tt.tag_id \
                                   WHERE tt.transaction_id = t.id \
                                     AND instr(lower(tg.name), {d}) > 0))"
                ));
            }
        }
        if !narrow.show_hidden {
            fs.push_sql(" AND t.hidden = 0");
        }
        if let Some(table) = table {
            // A category selection matches that category, or a parent's children.
            if let Some(cat) = table.category_id {
                let a = fs.push_arg(Box::new(cat));
                let b = fs.push_arg(Box::new(cat));
                fs.push_sql(&format!(" AND (t.category_id = {a} OR c.parent_id = {b})"));
            }
            if let Some(month) = table.month.as_ref().filter(|m| !m.is_empty()) {
                // A half-open `posted_date` range rather than
                // `substr(posted_date, 1, 7) = ?`, so the planner can
                // use the date index (3.88).
                match month_bounds(month) {
                    Some((start, end)) => {
                        let a = fs.push_arg(Box::new(start));
                        let b = fs.push_arg(Box::new(end));
                        fs.push_sql(&format!(
                            " AND t.posted_date >= {a} AND t.posted_date < {b}"
                        ));
                    }
                    // A malformed month matches nothing, as the old
                    // equality against well-formed dates could.
                    None => fs.push_sql(" AND 1 = 0"),
                }
            }
        }
        fs
    }

    fn push_sql(&mut self, fragment: &str) {
        self.sql.push_str(fragment);
    }

    /// Bind one argument and return its placeholder (`?1`, `?2`, …).
    fn push_arg(&mut self, value: Box<dyn ToSql>) -> String {
        let mark = format!("?{}", self.args.len() + 1);
        self.args.push(value);
        mark
    }
}

/// The half-open bounds of a `YYYY-MM` month as `posted_date` strings,
/// `[YYYY-MM-01, <next month>-01)`; December rolls into January of the
/// next year. `None` for a malformed month.
fn month_bounds(month: &str) -> Option<(String, String)> {
    if month.len() != 7 || month.as_bytes()[4] != b'-' {
        return None;
    }
    let ix = parse_month_index(month)?;
    Some((
        format!("{}-01", month_label(ix)),
        format!("{}-01", month_label(ix + 1)),
    ))
}

/// Browse-table rows for the dashboard (tasks 3.3–3.4): the shared
/// [`ViewFilter`] (date range, accounts, transfers) plus the table's own
/// [`TxTableFilter`] (the view-wide narrowing, category, month and sort);
/// a category selection matches that category and, if it is a parent, its
/// children. The default filter is the plain browse table, newest first.
pub fn list_transactions_filtered(
    conn: &Connection,
    filter: &ViewFilter,
    table: &TxTableFilter,
) -> Result<Vec<TransactionRow>> {
    list_transactions_page(conn, filter, table, None, 0)
}

/// One page of [`list_transactions_filtered`] (3.55 table paging): at
/// most `limit` rows (all of them when `None`), starting at `offset`, in
/// the same order. The dashboard loads its table a page at a time —
/// `TableDelegate::load_more` appends the next page — so "All time" never
/// reads every row. [`count_transactions_filtered`] is the total behind
/// the delegate's `has_more`.
pub fn list_transactions_page(
    conn: &Connection,
    filter: &ViewFilter,
    table: &TxTableFilter,
    limit: Option<i64>,
    offset: i64,
) -> Result<Vec<TransactionRow>> {
    let mut fs = FilterSql::new(filter, &table.narrow, Some(table));
    // `CROSS JOIN` fixes the join order (SQLite, unlike with plain
    // `JOIN`): drive from `transactions` through the date index, then
    // rowid-look up the names. Left free, the planner drives from
    // `institutions` → `accounts` → `transactions` over the wide
    // `tx_reconcile` index, which reads every row in the range before
    // the sort and defeats paging (3.55).
    let mut sql = format!(
        "SELECT t.id, i.name || ' · ' || a.name, t.posted_date, t.description_raw, t.merchant,
                c.name, t.amount_cents, t.category_id, t.hidden, t.transfer_pair_id,
                t.category_locked,
                EXISTS(SELECT 1 FROM flags f
                        WHERE f.transaction_id = t.id AND f.status = 'open'),
                (SELECT f.detail FROM flags f
                  WHERE f.transaction_id = t.id AND f.status = 'open'
                  ORDER BY f.id LIMIT 1),
                t.note,
                (SELECT group_concat(tg.name, char(31))
                   FROM transaction_tags tt JOIN tags tg ON tg.id = tt.tag_id
                  WHERE tt.transaction_id = t.id)
           FROM transactions t
           CROSS JOIN accounts a ON a.id = t.account_id
           CROSS JOIN institutions i ON i.id = a.institution_id
           LEFT JOIN categories c ON c.id = t.category_id
          WHERE 1 = 1{}",
        fs.sql
    );

    // Per-column key plus direction (3.4, 3.44). Date's secondary keys
    // follow the direction, so reversing it mirrors the table exactly;
    // every other column breaks ties on the newest-first date order, so
    // the order is stable however it is sorted.
    let key = sort_key(table.sort.column);
    let order = if table.sort.column == TxSortColumn::Date {
        let (dir, flip) = if table.sort.descending {
            ("DESC", "ASC")
        } else {
            ("ASC", "DESC")
        };
        format!("t.posted_date {dir}, t.import_id {dir}, t.source_line {flip}")
    } else {
        let dir = if table.sort.descending { "DESC" } else { "ASC" };
        format!("{key} {dir}, t.posted_date DESC, t.import_id DESC, t.source_line ASC")
    };
    sql.push_str(&format!(" ORDER BY {order}"));

    if let Some(limit) = limit {
        let a = fs.push_arg(Box::new(limit));
        let b = fs.push_arg(Box::new(offset));
        sql.push_str(&format!(" LIMIT {a} OFFSET {b}"));
    }

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(fs.args), tx_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Maps one row of the shared table `SELECT` — the fifteen columns starting
/// `t.id, i.name || ' · ' || a.name, …` (the last two the AC8 flag probe:
/// does the row have an open flag, and what is its reason, then 025's note
/// and the `char(31)`-joined tag names) used by [`list_transactions_page`]
/// and [`list_category_transactions`] — onto a [`TransactionRow`].
fn tx_row(r: &rusqlite::Row<'_>) -> std::result::Result<TransactionRow, rusqlite::Error> {
    // Tag names come back `char(31)`-joined (a name can't hold it); sorted
    // here so the order never depends on the SQLite build's GROUP_CONCAT.
    let tags = r
        .get::<_, Option<String>>(14)?
        .map(|joined| {
            let mut tags: Vec<String> = joined.split('\u{1f}').map(str::to_string).collect();
            tags.sort_by_key(|t| t.to_lowercase());
            tags
        })
        .unwrap_or_default();
    Ok(TransactionRow {
        id: r.get(0)?,
        account: r.get(1)?,
        posted_date: r.get(2)?,
        description: r.get(3)?,
        merchant: r.get(4)?,
        category: r.get(5)?,
        amount_cents: r.get(6)?,
        category_id: r.get(7)?,
        hidden: r.get(8)?,
        transfer_pair_id: r.get(9)?,
        category_locked: r.get(10)?,
        has_open_flag: r.get(11)?,
        flag_detail: r.get(12)?,
        note: r.get(13)?,
        tags,
    })
}

/// The number of rows [`list_transactions_filtered`] would return for the
/// same filters — the `COUNT(*)` behind the dashboard table's paging
/// (3.55): the delegate's `has_more` compares its loaded rows against
/// this, and the filter row's "N transactions" label reads it, so the
/// count is exact without the table ever loading every row. The joins
/// keep it one row per transaction (`LEFT JOIN categories` never
/// multiplies).
pub fn count_transactions_filtered(
    conn: &Connection,
    filter: &ViewFilter,
    table: &TxTableFilter,
) -> Result<i64> {
    let fs = FilterSql::new(filter, &table.narrow, Some(table));
    // Only the tables the conditions actually reference: the account
    // filter is `t.account_id IN (…)`, so the name joins the table query
    // needs are dead weight here, and `categories` only matters for the
    // transfer exclusion and the parent-category selection. Driving from
    // `accounts` instead (which the planner prefers when the FROM lists
    // it first) turns the count into a full scan of the wide
    // `tx_reconcile` index; from `transactions` it uses the date index.
    let joins = if !filter.include_transfers || table.category_id.is_some() {
        " FROM transactions t LEFT JOIN categories c ON c.id = t.category_id"
    } else {
        " FROM transactions t"
    };
    let sql = format!("SELECT COUNT(*){joins} WHERE 1 = 1{}", fs.sql);
    let mut stmt = conn.prepare(&sql)?;
    Ok(stmt.query_row(params_from_iter(fs.args), |r| r.get(0))?)
}

/// One category's transactions for the Categories page detail (21 T5):
/// every *non-hidden* row of the category *and its children* — a parent id
/// matches its children's rows exactly as the dashboard table's selection
/// does — across all dates, accounts and kinds (transfers included: the
/// detail lists what the category holds). Newest first (`posted_date DESC`,
/// tie-break `id DESC`) and capped at `limit`, so a huge category never
/// loads the whole table. Same row shape as the dashboard table via
/// [`tx_row`].
pub fn list_category_transactions(
    conn: &Connection,
    category_id: i64,
    limit: i64,
) -> Result<Vec<TransactionRow>> {
    // Same SELECT and joins as `list_transactions_page`; the half-open
    // category match is the `(t.category_id = ? OR c.parent_id = ?)`
    // condition `FilterSql` applies for a table selection, and with no
    // date, account or search conditions there is nothing else to build.
    let mut stmt = conn.prepare(
        "SELECT t.id, i.name || ' · ' || a.name, t.posted_date, t.description_raw, t.merchant,
                c.name, t.amount_cents, t.category_id, t.hidden, t.transfer_pair_id,
                t.category_locked,
                EXISTS(SELECT 1 FROM flags f
                        WHERE f.transaction_id = t.id AND f.status = 'open'),
                (SELECT f.detail FROM flags f
                  WHERE f.transaction_id = t.id AND f.status = 'open'
                  ORDER BY f.id LIMIT 1),
                t.note,
                (SELECT group_concat(tg.name, char(31))
                   FROM transaction_tags tt JOIN tags tg ON tg.id = tt.tag_id
                  WHERE tt.transaction_id = t.id)
           FROM transactions t
           CROSS JOIN accounts a ON a.id = t.account_id
           CROSS JOIN institutions i ON i.id = a.institution_id
           LEFT JOIN categories c ON c.id = t.category_id
          WHERE t.hidden = 0 AND (t.category_id = ?1 OR c.parent_id = ?1)
          ORDER BY t.posted_date DESC, t.id DESC
          LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![category_id, limit], tx_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// One row of [`spend_by_category`]: a parent category (or the
/// `Uncategorized` pseudo-category, `id: None`, in the top-level view), its
/// spend in cents (positive, refunds netted) and its share of the total of
/// the rows returned under the same filter.
#[derive(Clone, Debug, PartialEq)]
pub struct CategorySpend {
    pub id: Option<i64>,
    pub name: String,
    pub spend_cents: i64,
    pub share: f64,
}

/// One row of [`MonthlySummary`]. `months` is aligned with
/// [`MonthlySummary::months`]; `total` is the row total over those months.
/// `id` is `None` for the pseudo rows (`Uncategorized`, `Income`, `Spend`,
/// `Net`).
#[derive(Clone, Debug, PartialEq)]
pub struct MonthlySummaryRow {
    pub id: Option<i64>,
    pub name: String,
    pub months: Vec<i64>,
    pub total: i64,
}

/// The monthly grid: every month between [`ViewFilter::from`] and
/// [`ViewFilter::to`] inclusive (`YYYY-MM`, ascending; zero columns for
/// empty months), clamped to the months the data spans when the range is
/// wider than the summary cap (an open-ended filter like [`Default`]
/// therefore shows only months with data). Then rows = one row per spend
/// parent category (plus `Uncategorized`, plus `Transfers` when the filter
/// includes transfers), each followed by its children, and finally the
/// `Income`, `Spend` and `Net` rows (`Net = Income - Spend`; transfers count
/// in `Spend` and `Net` when the filter includes them).
#[derive(Clone, Debug, PartialEq)]
pub struct MonthlySummary {
    pub months: Vec<String>,
    pub rows: Vec<MonthlySummaryRow>,
}

const UNCATEGORIZED: &str = "Uncategorized";
const INCOME: &str = "Income";
const SPEND: &str = "Spend";
const NET: &str = "Net";

/// Upper bound for the month grid; a filter wider than this (e.g. the
/// open-ended [`Default`]) is clamped to the months the data spans.
const MAX_SUMMARY_MONTHS: i64 = 1200;

/// Spend per parent category, or per child of `parent`.
///
/// With `None`: one row per parent category that has matching rows, plus a
/// single `Uncategorized` row if any uncategorized row matches. With
/// `Some(parent)`: one row per child of that parent with matching rows
/// (uncategorized rows belong to no child). Only spend-bucket rows count
/// (see the module docs); income parents therefore return no rows.
///
/// `narrow` is the dashboard's view-wide narrowing (3.46): the search and
/// the two toggles apply here exactly as they do to the table. `month`
/// (`YYYY-MM`) narrows the rows to one month — the chart's selected month
/// — and rows with no matching row in that month drop out.
///
/// Sorted by spend descending, name ascending on ties. `share` is the row's
/// spend over the total spend of the rows returned — the overall total in
/// the parent view, the parent's own total in the child view — so the
/// shares of one call sum to 1.0, or are all `0.0` when the total is zero.
pub fn spend_by_category(
    conn: &Connection,
    filter: &ViewFilter,
    parent: Option<i64>,
    narrow: &ViewNarrow,
    month: Option<&str>,
) -> Result<Vec<CategorySpend>> {
    Ok(spend_rows(&aggregate(conn, filter, narrow)?, parent, month))
}

/// [`spend_by_category`]'s rows from an already-computed aggregate, so
/// [`dashboard`] can share one pass with [`summary_rows`]. `month` keeps
/// only rows that have a row in that month (the aggregate records one map
/// entry per month with data, so a `contains_key` is the filter).
fn spend_rows(agg: &Aggregate, parent: Option<i64>, month: Option<&str>) -> Vec<CategorySpend> {
    let mut rows: Vec<(Option<i64>, String, i64)> = match parent {
        None => {
            let mut rows: Vec<_> = agg
                .parents
                .iter()
                .filter(|(_, p)| has_month(&p.months, month))
                .map(|(id, p)| (Some(*id), p.name.clone(), net_spend_in(&p.months, month)))
                .collect();
            if !agg.uncategorized.is_empty() && has_month(&agg.uncategorized, month) {
                let cents = net_spend_in(&agg.uncategorized, month);
                rows.push((None, UNCATEGORIZED.to_string(), cents));
            }
            rows
        }
        Some(pid) => agg
            .parents
            .get(&pid)
            .map(|p| {
                p.children
                    .iter()
                    .filter(|(_, c)| has_month(&c.months, month))
                    .map(|(id, c)| (Some(*id), c.name.clone(), net_spend_in(&c.months, month)))
                    .collect()
            })
            .unwrap_or_default(),
    };
    sort_rows(&mut rows);
    let total: i64 = rows.iter().map(|r| r.2).sum();
    rows.into_iter()
        .map(|(id, name, spend_cents)| CategorySpend {
            id,
            name,
            spend_cents,
            share: if total == 0 {
                0.0
            } else {
                spend_cents as f64 / total as f64
            },
        })
        .collect()
}

/// The monthly summary grid described on [`MonthlySummary`]. Parent and
/// child rows are sorted by total spend descending (name ascending on
/// ties) within the grid; `Uncategorized` sorts with the parents. The grid
/// keeps every month in the range — a selected month highlights a column
/// rather than dropping the others (3.46).
pub fn monthly_summary(
    conn: &Connection,
    filter: &ViewFilter,
    narrow: &ViewNarrow,
) -> Result<MonthlySummary> {
    Ok(summary_rows(&aggregate(conn, filter, narrow)?, filter))
}

/// Both dashboard queries in one pass over the matching rows (3.88): the
/// top-level [`spend_by_category`] rows (as `dashboard` feeds the chart,
/// `parent` is `None`) and the [`monthly_summary`] grid, aggregating the
/// filtered rows once instead of twice. `narrow` is the view-wide
/// narrowing, shared by both queries (3.46); `chart_month` narrows the
/// chart rows only — the grid keeps its full month range, or the selected
/// month's highlight and drill-down would lose their grid.
pub fn dashboard(
    conn: &Connection,
    filter: &ViewFilter,
    narrow: &ViewNarrow,
    chart_month: Option<&str>,
) -> Result<(Vec<CategorySpend>, MonthlySummary)> {
    let agg = aggregate(conn, filter, narrow)?;
    Ok((
        spend_rows(&agg, None, chart_month),
        summary_rows(&agg, filter),
    ))
}

/// [`monthly_summary`]'s grid from an already-computed aggregate, so
/// [`dashboard`] can share one pass with [`spend_rows`].
fn summary_rows(agg: &Aggregate, filter: &ViewFilter) -> MonthlySummary {
    let months = month_grid(filter, agg);

    // (id, name, month values, total, child rows) per displayed parent.
    type ParentEntry = (Option<i64>, String, Vec<i64>, i64, Vec<MonthlySummaryRow>);
    let mut parents: Vec<ParentEntry> = agg
        .parents
        .iter()
        .map(|(id, p)| {
            let (values, total) = row_values(&months, &p.months, true);
            let mut children: Vec<(i64, &str, &BTreeMap<String, i64>)> = p
                .children
                .iter()
                .map(|(cid, c)| (*cid, c.name.as_str(), &c.months))
                .collect();
            children.sort_by(|a, b| net_spend(b.2).cmp(&net_spend(a.2)).then(a.1.cmp(b.1)));
            let children = children
                .into_iter()
                .map(|(cid, name, map)| {
                    let (values, total) = row_values(&months, map, true);
                    MonthlySummaryRow {
                        id: Some(cid),
                        name: name.to_string(),
                        months: values,
                        total,
                    }
                })
                .collect();
            (Some(*id), p.name.clone(), values, total, children)
        })
        .collect();
    if !agg.uncategorized.is_empty() {
        let (values, total) = row_values(&months, &agg.uncategorized, true);
        parents.push((None, UNCATEGORIZED.to_string(), values, total, Vec::new()));
    }
    parents.sort_by(|a, b| b.3.cmp(&a.3).then(a.1.cmp(&b.1)));

    let mut rows = Vec::new();
    for (id, name, months_values, total, children) in parents {
        rows.push(MonthlySummaryRow {
            id,
            name,
            months: months_values,
            total,
        });
        rows.extend(children);
    }

    let (income_values, income_total) = row_values(&months, &agg.income, false);
    let (spend_values, spend_total) = row_values(&months, &agg.spend, true);
    let net_months: Vec<i64> = income_values
        .iter()
        .zip(&spend_values)
        .map(|(i, s)| i - s)
        .collect();
    let net_total = income_total - spend_total;
    rows.push(MonthlySummaryRow {
        id: None,
        name: INCOME.to_string(),
        months: income_values,
        total: income_total,
    });
    rows.push(MonthlySummaryRow {
        id: None,
        name: SPEND.to_string(),
        months: spend_values,
        total: spend_total,
    });
    rows.push(MonthlySummaryRow {
        id: None,
        name: NET.to_string(),
        months: net_months,
        total: net_total,
    });
    MonthlySummary { months, rows }
}

/// One grouped row of the filtered transactions: raw `SUM(amount_cents)`
/// per `(kind, parent, child, month)`.
struct GroupedRow {
    kind: String,
    parent_id: Option<i64>,
    parent_name: Option<String>,
    child_id: Option<i64>,
    child_name: Option<String>,
    month: String,
    amount: i64,
}

fn grouped_rows(
    conn: &Connection,
    filter: &ViewFilter,
    narrow: &ViewNarrow,
) -> Result<Vec<GroupedRow>> {
    let fs = FilterSql::new(filter, narrow, None);
    let sql = format!(
        "SELECT COALESCE(c.kind, 'expense'), p.id, p.name, c.id, c.name,
                substr(t.posted_date, 1, 7), SUM(t.amount_cents)
           FROM transactions t
           LEFT JOIN categories c ON c.id = t.category_id
           LEFT JOIN categories p ON p.id = c.parent_id
          WHERE 1 = 1{}
          GROUP BY 1, 2, 3, 4, 5, 6",
        fs.sql
    );

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(fs.args), |r| {
        Ok(GroupedRow {
            kind: r.get(0)?,
            parent_id: r.get(1)?,
            parent_name: r.get(2)?,
            child_id: r.get(3)?,
            child_name: r.get(4)?,
            month: r.get(5)?,
            amount: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}

#[derive(Default)]
struct ChildAgg {
    name: String,
    months: BTreeMap<String, i64>,
}

#[derive(Default)]
struct ParentAgg {
    name: String,
    months: BTreeMap<String, i64>,
    children: BTreeMap<i64, ChildAgg>,
}

/// Raw `SUM(amount_cents)` per bucket; the spend buckets (`parents`,
/// `uncategorized`, `spend`) hold money-out as *negative* totals and are
/// negated for display. `spend` covers every spend-bucket row (parents,
/// children, uncategorized and — when the filter includes them —
/// transfers), `income` only income rows.
#[derive(Default)]
struct Aggregate {
    parents: BTreeMap<i64, ParentAgg>,
    uncategorized: BTreeMap<String, i64>,
    income: BTreeMap<String, i64>,
    spend: BTreeMap<String, i64>,
}

fn aggregate(conn: &Connection, filter: &ViewFilter, narrow: &ViewNarrow) -> Result<Aggregate> {
    let mut agg = Aggregate::default();
    for row in grouped_rows(conn, filter, narrow)? {
        if row.kind == "income" {
            *agg.income.entry(row.month).or_default() += row.amount;
            continue;
        }
        *agg.spend.entry(row.month.clone()).or_default() += row.amount;
        let Some(child_id) = row.child_id else {
            *agg.uncategorized.entry(row.month).or_default() += row.amount;
            continue;
        };
        let (parent_id, parent_name) = match (&row.parent_id, &row.parent_name) {
            (Some(id), Some(name)) => (*id, name.clone()),
            // Defensive: transactions normally hang off children only
            // (`ensure_assignable` refuses parents); treat a row filed
            // directly under a parent as its own parent row.
            _ => (child_id, row.child_name.clone().unwrap_or_default()),
        };
        let parent = agg.parents.entry(parent_id).or_insert_with(|| ParentAgg {
            name: parent_name,
            ..Default::default()
        });
        *parent.months.entry(row.month.clone()).or_default() += row.amount;
        if row.parent_id.is_some() {
            let child = parent.children.entry(child_id).or_insert_with(|| ChildAgg {
                name: row.child_name.clone().unwrap_or_default(),
                ..Default::default()
            });
            *child.months.entry(row.month).or_default() += row.amount;
        }
    }
    Ok(agg)
}

/// Months for the grid: every month between `from` and `to` inclusive. A
/// range wider than [`MAX_SUMMARY_MONTHS`] (an open-ended filter such as
/// [`ViewFilter::default`]) is clamped to the months the filtered data
/// spans, so the grid stays a sane size; no data means no months.
fn month_grid(filter: &ViewFilter, agg: &Aggregate) -> Vec<String> {
    let mut first = month_index(filter.from.year(), filter.from.month());
    let mut last = month_index(filter.to.year(), filter.to.month());
    if last < first {
        return Vec::new();
    }
    if last - first + 1 > MAX_SUMMARY_MONTHS {
        let Some((lo, hi)) = data_span(agg) else {
            return Vec::new();
        };
        first = first.max(lo);
        last = last.min(hi);
    }
    (first..=last).map(month_label).collect()
}

fn data_span(agg: &Aggregate) -> Option<(i64, i64)> {
    let mut span: Option<(i64, i64)> = None;
    let mut extend = |key: &str| {
        let Some(ix) = parse_month_index(key) else {
            return;
        };
        span = Some(match span {
            Some((lo, hi)) => (lo.min(ix), hi.max(ix)),
            None => (ix, ix),
        });
    };
    for key in agg.spend.keys().chain(agg.income.keys()) {
        extend(key);
    }
    span
}

fn month_index(year: i32, month: u32) -> i64 {
    year as i64 * 12 + month as i64 - 1
}

fn parse_month_index(key: &str) -> Option<i64> {
    let year: i32 = key.get(..4)?.parse().ok()?;
    let month: u32 = key.get(5..7)?.parse().ok()?;
    if (1..=12).contains(&month) {
        Some(month_index(year, month))
    } else {
        None
    }
}

fn month_label(index: i64) -> String {
    let year = index.div_euclid(12);
    let month = index.rem_euclid(12) + 1;
    format!("{year:04}-{month:02}")
}

/// Aligned per-month display values and the row total. `negate` turns the
/// raw `SUM(amount_cents)` of a spend bucket into a positive spend.
fn row_values(months: &[String], map: &BTreeMap<String, i64>, negate: bool) -> (Vec<i64>, i64) {
    let mut values = Vec::with_capacity(months.len());
    let mut total = 0;
    for month in months {
        let v = *map.get(month).unwrap_or(&0);
        let v = if negate { -v } else { v };
        total += v;
        values.push(v);
    }
    (values, total)
}

fn net_spend(months: &BTreeMap<String, i64>) -> i64 {
    -months.values().sum::<i64>()
}

/// [`net_spend`] over one `YYYY-MM` month; `None` is every month (3.46).
fn net_spend_in(months: &BTreeMap<String, i64>, month: Option<&str>) -> i64 {
    match month {
        None => net_spend(months),
        Some(m) => -months.get(m).copied().unwrap_or(0),
    }
}

/// Whether the bucket has a row in `month`; `None` is every month, and a
/// bucket with any row passes (3.46).
fn has_month(months: &BTreeMap<String, i64>, month: Option<&str>) -> bool {
    month.is_none_or(|m| months.contains_key(m))
}

fn sort_rows(rows: &mut [(Option<i64>, String, i64)]) {
    rows.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.cmp(&b.1)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categories::{card_payment_category, create_child, create_parent};
    use crate::import::{CommitOptions, commit_import};
    use crate::overrides::set_hidden;
    use crate::{create_account, open_in_memory, spend_by_parent_category};
    use financi_core::{AccountKind, CategoryKind, RawFile, read_raw_file};
    use rusqlite::Connection;

    fn account(conn: &Connection, key: &str) -> i64 {
        let kind = match key {
            "simplii" => AccountKind::Chequing,
            _ => AccountKind::CreditCard,
        };
        create_account(conn, key, &format!("acct-{key}"), kind).unwrap()
    }

    fn demo_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/demo")
    }

    fn import_bytes(
        conn: &mut Connection,
        account_id: i64,
        parser_id: &str,
        bytes: &[u8],
        name: &str,
    ) {
        let file: RawFile = read_raw_file(bytes).unwrap();
        let parser = financi_parsers::by_id(parser_id).unwrap();
        commit_import(
            conn,
            account_id,
            parser.as_ref(),
            &file,
            name,
            "2026-11-07T12:00:00",
            CommitOptions::default(),
        )
        .unwrap();
    }

    fn seed_import(conn: &Connection, account_id: i64) -> i64 {
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
            [account_id],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[allow(clippy::too_many_arguments)]
    fn add_txn(
        conn: &Connection,
        account_id: i64,
        import_id: i64,
        date: &str,
        cents: i64,
        category: Option<i64>,
    ) -> i64 {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                        row_hash, posted_date, amount_cents,
                                        description_raw, category_id)
             VALUES (?1, ?2, 0, X'00', ?3, ?4, ?5, 'ROW', ?6)",
            (
                account_id,
                import_id,
                uuid::Uuid::new_v4().to_string(),
                date,
                cents,
                category,
            ),
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn range(from: &str, to: &str, accounts: &[i64], transfers: bool) -> ViewFilter {
        ViewFilter {
            from: NaiveDate::parse_from_str(from, "%Y-%m-%d").unwrap(),
            to: NaiveDate::parse_from_str(to, "%Y-%m-%d").unwrap(),
            account_ids: accounts.to_vec(),
            include_transfers: transfers,
        }
    }

    fn named<'a>(summary: &'a MonthlySummary, name: &str) -> &'a MonthlySummaryRow {
        summary
            .rows
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("no row named {name:?} in {:?}", summary.rows))
    }

    fn transfers_parent(conn: &Connection) -> i64 {
        let card = card_payment_category(conn).unwrap();
        conn.query_row(
            "SELECT parent_id FROM categories WHERE id = ?1",
            [card],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    }

    #[test]
    fn demo_months_match_expected_json() {
        let path = demo_dir().join("expected.json");
        let expected: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for (file, parser, inst) in [
            ("amex-sep-oct.csv", "amex", "amex"),
            ("amex-sep-nov.csv", "amex", "amex"),
            ("simplii-chequing.csv", "simplii-chequing", "simplii"),
        ] {
            let mut conn = open_in_memory().unwrap();
            let acct = account(&conn, inst);
            let bytes = std::fs::read(demo_dir().join(file)).unwrap();
            import_bytes(&mut conn, acct, parser, &bytes, file);

            let mut want_months: Vec<String> = expected[file]["months"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
            want_months.sort();
            let summary = monthly_summary(
                &conn,
                &ViewFilter {
                    include_transfers: true,
                    ..Default::default()
                },
                &ViewNarrow::default(),
            )
            .unwrap();
            assert_eq!(summary.months, want_months, "{file}: month grid");

            let spend = named(&summary, "Spend");
            let income = named(&summary, "Income");
            let net = named(&summary, "Net");
            let uncategorized = named(&summary, "Uncategorized");
            let transfers = summary.rows.iter().find(|r| r.name == "Transfers");
            for (i, month) in summary.months.iter().enumerate() {
                let totals = &expected[file]["months"][month];
                let out = totals["money_out_cents"].as_i64().unwrap();
                let inn = totals["money_in_cents"].as_i64().unwrap();
                assert_eq!(spend.months[i], out - inn, "{file} {month}: spend");
                assert_eq!(income.months[i], 0, "{file} {month}: no categories");
                assert_eq!(net.months[i], inn - out, "{file} {month}: net");
                // With no categories every row but the card payments the
                // import detected lands in Uncategorized.
                let transfers_cents = transfers.map_or(0, |t| t.months[i]);
                assert_eq!(
                    uncategorized.months[i] + transfers_cents,
                    spend.months[i],
                    "{file} {month}: uncategorized + transfers = spend"
                );
                if parser == "amex" {
                    // Every money-in row in the Amex export is a card payment.
                    assert_eq!(transfers_cents, -inn, "{file} {month}: transfers");
                } else {
                    // The Simplii parser detects no transfers, so the bill
                    // pay rows are plain uncategorized spend.
                    assert!(transfers.is_none(), "{file} {month}: no transfers");
                    assert_eq!(uncategorized.months[i], out - inn, "{file} {month}");
                }
            }

            // With transfers excluded the card payments drop out of spend.
            let closed =
                monthly_summary(&conn, &ViewFilter::default(), &ViewNarrow::default()).unwrap();
            let closed_spend = named(&closed, "Spend");
            assert!(
                closed.rows.iter().all(|r| r.name != "Transfers"),
                "{file}: transfers row gone when excluded"
            );
            for (i, month) in closed.months.iter().enumerate() {
                let totals = &expected[file]["months"][month];
                let out = totals["money_out_cents"].as_i64().unwrap();
                let inn = totals["money_in_cents"].as_i64().unwrap();
                let want = if parser == "amex" { out } else { out - inn };
                assert_eq!(closed_spend.months[i], want, "{file} {month}: spend");
            }
        }
    }

    /// Expense categories, refunds, income, a transfer and a hidden row,
    /// laid out for every test below.
    struct Fixture {
        conn: Connection,
        account_id: i64,
        other_account_id: i64,
        import_id: i64,
        groceries: i64,
        dining: i64,
        payroll: i64,
        card_payment: i64,
    }

    fn fixture() -> Fixture {
        let conn = open_in_memory().unwrap();
        let account_id = account(&conn, "amex");
        let other_account_id = account(&conn, "simplii");
        let import_id = seed_import(&conn, account_id);
        let food = create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
        let groceries = create_child(&conn, food, "Groceries").unwrap();
        let dining = create_child(&conn, food, "Dining").unwrap();
        let payroll_parent = create_parent(&conn, "Income", CategoryKind::Income).unwrap();
        let payroll = create_child(&conn, payroll_parent, "Payroll").unwrap();
        let card_payment = card_payment_category(&conn).unwrap();
        Fixture {
            conn,
            account_id,
            other_account_id,
            import_id,
            groceries,
            dining,
            payroll,
            card_payment,
        }
    }

    #[test]
    fn default_filter_agrees_with_spend_by_parent_category() {
        let f = fixture();
        let add = |conn: &Connection, date, cents, cat| {
            add_txn(conn, f.account_id, f.import_id, date, cents, cat)
        };
        add(&f.conn, "2026-10-05", -5000, Some(f.groceries));
        add(&f.conn, "2026-10-06", 1200, Some(f.groceries)); // refund
        add(&f.conn, "2026-10-07", -3000, Some(f.dining));
        add(&f.conn, "2026-10-08", -700, None);
        add(&f.conn, "2026-10-09", 200, None); // uncategorized refund
        add(&f.conn, "2026-10-10", 450_000, Some(f.payroll)); // income
        let hidden = add(&f.conn, "2026-10-11", -9999, Some(f.dining));
        set_hidden(&f.conn, hidden, true).unwrap();
        add(&f.conn, "2026-10-12", -150_000, Some(f.card_payment));

        let mine: Vec<(String, i64)> = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            None,
        )
        .unwrap()
        .into_iter()
        .map(|r| (r.name, r.spend_cents))
        .collect();
        assert_eq!(
            mine,
            vec![
                ("Food".to_string(), 6800),
                ("Uncategorized".to_string(), 500)
            ],
            "refunds net against their category; income, transfers and hidden rows drop out"
        );
        let mut mine_sorted = mine;
        mine_sorted.sort();
        let mut theirs = spend_by_parent_category(&f.conn).unwrap();
        theirs.sort();
        assert_eq!(
            mine_sorted, theirs,
            "open filter matches the unfiltered query"
        );
    }

    /// 3.88: the row table, the spend chart and the monthly grid are all
    /// built from one [`FilterSql`], so for the same filter they must see
    /// the same rows and agree on the totals — covering the date range,
    /// month, account and category conditions at once.
    #[test]
    fn unified_filter_queries_agree_on_totals() {
        let f = fixture();
        let other_import = seed_import(&f.conn, f.other_account_id);
        let add = |account: i64, import: i64, date: &str, cents: i64, cat: Option<i64>| {
            add_txn(&f.conn, account, import, date, cents, cat)
        };
        add(
            f.account_id,
            f.import_id,
            "2026-09-10",
            -1000,
            Some(f.groceries),
        );
        add(
            f.account_id,
            f.import_id,
            "2026-09-20",
            -1500,
            Some(f.groceries),
        );
        add(
            f.account_id,
            f.import_id,
            "2026-10-05",
            -5000,
            Some(f.groceries),
        );
        add(
            f.account_id,
            f.import_id,
            "2026-10-06",
            1200,
            Some(f.groceries),
        );
        add(
            f.account_id,
            f.import_id,
            "2026-10-20",
            -3000,
            Some(f.dining),
        );
        add(f.account_id, f.import_id, "2026-10-31", -700, None);
        add(
            f.account_id,
            f.import_id,
            "2026-11-05",
            -2500,
            Some(f.dining),
        );
        add(
            f.account_id,
            f.import_id,
            "2026-11-10",
            450_000,
            Some(f.payroll),
        );
        let hidden = add(
            f.account_id,
            f.import_id,
            "2026-10-15",
            -9999,
            Some(f.dining),
        );
        set_hidden(&f.conn, hidden, true).unwrap();
        add(
            f.account_id,
            f.import_id,
            "2026-10-10",
            -150_000,
            Some(f.card_payment),
        );
        add(
            f.other_account_id,
            other_import,
            "2026-10-18",
            -800,
            Some(f.groceries),
        );

        // The shared filter: inclusive date range, both accounts, transfers
        // out (the chart's default).
        let filter = range(
            "2026-09-15",
            "2026-11-15",
            &[f.account_id, f.other_account_id],
            false,
        );
        let (spend, summary) = dashboard(&f.conn, &filter, &ViewNarrow::default(), None).unwrap();
        // The thin wrappers agree with the single-pass dashboard.
        assert_eq!(
            spend_by_category(&f.conn, &filter, None, &ViewNarrow::default(), None).unwrap(),
            spend
        );
        assert_eq!(
            monthly_summary(&f.conn, &filter, &ViewNarrow::default()).unwrap(),
            summary
        );
        // Chart rows and the grid's Spend row are the same total, and the
        // row table over the same filter nets to the Net row: the hidden,
        // transfer and out-of-range rows are out of all three.
        assert_eq!(named(&summary, "Spend").total, 12_300);
        assert_eq!(
            spend.iter().map(|r| r.spend_cents).sum::<i64>(),
            named(&summary, "Spend").total
        );
        assert_eq!(named(&summary, "Income").total, 450_000);
        let rows = list_transactions_filtered(&f.conn, &filter, &TxTableFilter::default()).unwrap();
        assert_eq!(rows.len(), 8);
        assert_eq!(
            rows.iter().map(|r| r.amount_cents).sum::<i64>(),
            named(&summary, "Net").total,
            "income minus spend over the same rows as the grid"
        );

        // A month in the table filter selects the same rows as the matching
        // date range in the shared filter, and the aggregate over that
        // range agrees with the month's amounts.
        let by_month = list_transactions_filtered(
            &f.conn,
            &filter,
            &TxTableFilter {
                month: Some("2026-10".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        let october = range(
            "2026-10-01",
            "2026-10-31",
            &[f.account_id, f.other_account_id],
            false,
        );
        let by_range =
            list_transactions_filtered(&f.conn, &october, &TxTableFilter::default()).unwrap();
        let ids = |rows: &[TransactionRow]| {
            let mut ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(&by_month), ids(&by_range), "month = its date range");
        assert_eq!(by_month.iter().map(|r| r.amount_cents).sum::<i64>(), -8_300);
        let (_, oct_sum) = dashboard(&f.conn, &october, &ViewNarrow::default(), None).unwrap();
        assert_eq!(named(&oct_sum, "Spend").total, 8_300);

        // A category selection narrows the table to that parent's rows,
        // matching the chart's spend for the same parent.
        let food = conn_food(&f.conn);
        let by_food = list_transactions_filtered(
            &f.conn,
            &october,
            &TxTableFilter {
                category_id: Some(food),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(by_food.iter().map(|r| r.amount_cents).sum::<i64>(), -7_600);
        let (oct_spend, _) = dashboard(&f.conn, &october, &ViewNarrow::default(), None).unwrap();
        let food_row = oct_spend
            .iter()
            .find(|r| r.id == Some(food))
            .expect("Food row in the chart");
        assert_eq!(
            food_row.spend_cents, 7_600,
            "the chart's Food spend is the table's Food rows"
        );

        // The sidebar counts every visible row whatever the dashboard
        // filter (transfers in, hidden out): 10 visible, 1 uncategorized.
        assert_eq!(crate::sidebar_counts(&f.conn).unwrap(), (10, 1));
    }

    /// 3.55: pages of `list_transactions_page` walk the full list in
    /// order, and `count_transactions_filtered` is the total behind the
    /// table's paging.
    #[test]
    fn paged_rows_match_the_full_list_and_the_count() {
        let f = fixture();
        for day in 1..=12 {
            add_txn(
                &f.conn,
                f.account_id,
                f.import_id,
                &format!("2026-10-{day:02}"),
                -100 * day,
                if day % 4 == 0 {
                    None
                } else {
                    Some(f.groceries)
                },
            );
        }
        let filter = range("2026-01-01", "2026-12-31", &[f.account_id], true);
        let table = TxTableFilter::default();
        let all = list_transactions_filtered(&f.conn, &filter, &table).unwrap();
        assert_eq!(all.len(), 12);
        assert_eq!(
            count_transactions_filtered(&f.conn, &filter, &table).unwrap(),
            12,
            "the count is the full list's length"
        );

        // Two pages of 7 walk the whole list in exactly the full order.
        let p1 = list_transactions_page(&f.conn, &filter, &table, Some(7), 0).unwrap();
        let p2 = list_transactions_page(&f.conn, &filter, &table, Some(7), 7).unwrap();
        assert_eq!(p1.len(), 7);
        assert_eq!(p2.len(), 5);
        let walked: Vec<i64> = p1.iter().chain(&p2).map(|r| r.id).collect();
        let all_ids: Vec<i64> = all.iter().map(|r| r.id).collect();
        assert_eq!(walked, all_ids);

        // A page fully past the end is empty; the count narrows with the
        // filters (hidden rows are out, as in the list).
        assert!(
            list_transactions_page(&f.conn, &filter, &table, Some(7), 50)
                .unwrap()
                .is_empty()
        );
        let uncategorized = TxTableFilter {
            narrow: ViewNarrow {
                uncategorized_only: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            count_transactions_filtered(&f.conn, &filter, &uncategorized).unwrap(),
            list_transactions_filtered(&f.conn, &filter, &uncategorized)
                .unwrap()
                .len() as i64
        );
    }

    #[test]
    fn refunds_net_against_their_category() {
        let f = fixture();
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-05",
            -5000,
            Some(f.groceries),
        );
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-06",
            1200,
            Some(f.groceries),
        );
        let rows = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].spend_cents, 3800, "the refund nets into Groceries");
        assert_eq!(rows[0].share, 1.0);

        // A refund larger than the charges makes the category net negative.
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-07",
            9000,
            Some(f.groceries),
        );
        let rows = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert_eq!(rows[0].spend_cents, -5200);
    }

    #[test]
    fn transfers_are_excluded_unless_requested() {
        let f = fixture();
        add_txn(&f.conn, f.account_id, f.import_id, "2026-10-05", -700, None);
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-06",
            -100_000,
            Some(f.card_payment),
        );
        let parent = transfers_parent(&f.conn);

        let closed = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert_eq!(closed.len(), 1, "the transfer row is not shown");
        assert_eq!(closed[0].name, "Uncategorized");
        assert!(
            spend_by_category(
                &f.conn,
                &ViewFilter::default(),
                Some(parent),
                &ViewNarrow::default(),
                None
            )
            .unwrap()
            .is_empty(),
            "drilling into Transfers with the toggle off has no rows"
        );

        let open = ViewFilter {
            include_transfers: true,
            ..Default::default()
        };
        let rows = spend_by_category(&f.conn, &open, None, &ViewNarrow::default(), None).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "Transfers");
        assert_eq!(rows[0].spend_cents, 100_000, "money out is positive spend");
        let children =
            spend_by_category(&f.conn, &open, Some(parent), &ViewNarrow::default(), None).unwrap();
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].name, "Card Payment");
        assert_eq!(children[0].spend_cents, 100_000);

        let summary = monthly_summary(&f.conn, &open, &ViewNarrow::default()).unwrap();
        assert_eq!(
            named(&summary, "Spend").total,
            100_700,
            "the transfer counts in the Spend row when included"
        );
        assert_eq!(named(&summary, "Transfers").total, 100_000);
    }

    #[test]
    fn hidden_rows_are_excluded() {
        let f = fixture();
        let a = add_txn(&f.conn, f.account_id, f.import_id, "2026-10-05", -700, None);
        let b = add_txn(&f.conn, f.account_id, f.import_id, "2026-10-06", -300, None);
        let spend = |conn: &Connection| {
            spend_by_category(
                conn,
                &ViewFilter::default(),
                None,
                &ViewNarrow::default(),
                None,
            )
            .unwrap()
            .iter()
            .map(|r| r.spend_cents)
            .sum::<i64>()
        };
        assert_eq!(spend(&f.conn), 1000);
        set_hidden(&f.conn, a, true).unwrap();
        assert_eq!(spend(&f.conn), 300);
        assert_eq!(
            named(
                &monthly_summary(&f.conn, &ViewFilter::default(), &ViewNarrow::default()).unwrap(),
                "Spend"
            )
            .total,
            300
        );
        set_hidden(&f.conn, a, false).unwrap();
        assert_eq!(spend(&f.conn), 1000);
        set_hidden(&f.conn, b, true).unwrap();
        assert_eq!(spend(&f.conn), 700, "only b is hidden now");
        set_hidden(&f.conn, a, true).unwrap();
        assert!(
            spend_by_category(
                &f.conn,
                &ViewFilter::default(),
                None,
                &ViewNarrow::default(),
                None
            )
            .unwrap()
            .is_empty(),
            "hiding every row leaves no Uncategorized row at all"
        );
    }

    #[test]
    fn account_filter_selects_accounts_empty_means_all() {
        let f = fixture();
        let other_import = seed_import(&f.conn, f.other_account_id);
        add_txn(&f.conn, f.account_id, f.import_id, "2026-10-05", -700, None);
        add_txn(
            &f.conn,
            f.other_account_id,
            other_import,
            "2026-10-06",
            -300,
            None,
        );
        let total = |filter: &ViewFilter| {
            spend_by_category(&f.conn, filter, None, &ViewNarrow::default(), None)
                .unwrap()
                .iter()
                .map(|r| r.spend_cents)
                .sum::<i64>()
        };
        assert_eq!(total(&ViewFilter::default()), 1000, "empty = all accounts");
        assert_eq!(
            total(&range("2026-01-01", "2026-12-31", &[f.account_id], false)),
            700
        );
        assert_eq!(
            total(&range(
                "2026-01-01",
                "2026-12-31",
                &[f.other_account_id],
                false
            )),
            300
        );
        assert_eq!(
            total(&range(
                "2026-01-01",
                "2026-12-31",
                &[f.account_id, f.other_account_id],
                false
            )),
            1000
        );
    }

    #[test]
    fn list_filtered_honours_accounts_and_transfers() {
        let f = fixture();
        let other_import = seed_import(&f.conn, f.other_account_id);
        let older = add_txn(&f.conn, f.account_id, f.import_id, "2026-10-05", -700, None);
        let other = add_txn(
            &f.conn,
            f.other_account_id,
            other_import,
            "2026-10-06",
            -300,
            None,
        );
        let transfer = add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-07",
            -5000,
            Some(f.card_payment),
        );
        let ids = |account_ids: &[i64], transfers: bool| -> Vec<i64> {
            let filter = ViewFilter {
                account_ids: account_ids.to_vec(),
                include_transfers: transfers,
                ..Default::default()
            };
            list_transactions_filtered(&f.conn, &filter, &TxTableFilter::default())
                .unwrap()
                .iter()
                .map(|r| r.id)
                .collect()
        };
        // Empty account ids mean every account; transfer rows are out.
        assert_eq!(ids(&[], false), vec![other, older], "newest first");
        assert_eq!(ids(&[], true), vec![transfer, other, older]);
        // Account selection narrows to that account's rows.
        assert_eq!(ids(&[f.account_id], false), vec![older]);
        assert_eq!(ids(&[f.other_account_id], false), vec![other]);
        assert_eq!(
            ids(&[f.account_id, f.other_account_id], false),
            vec![other, older]
        );
        // Hidden rows never appear, however the filter is set.
        set_hidden(&f.conn, older, true).unwrap();
        assert_eq!(ids(&[], true), vec![transfer, other]);
    }

    /// A transaction with its own description and merchant for the table's
    /// search, month and category tests.
    #[allow(clippy::too_many_arguments)]
    fn add_row(
        conn: &Connection,
        account_id: i64,
        import_id: i64,
        source_line: i64,
        date: &str,
        cents: i64,
        category: Option<i64>,
        description: &str,
        merchant: Option<&str>,
    ) -> i64 {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                        row_hash, posted_date, amount_cents,
                                        description_raw, merchant, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?8, ?9)",
            (
                account_id,
                import_id,
                source_line,
                uuid::Uuid::new_v4().to_string(),
                date,
                cents,
                description,
                merchant,
                category,
            ),
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn table_ids(conn: &Connection, table: &TxTableFilter) -> Vec<i64> {
        list_transactions_filtered(conn, &ViewFilter::default(), table)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect()
    }

    #[test]
    fn date_range_bounds_are_inclusive_in_the_table() {
        let f = fixture();
        let out_before = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-01-31",
            -100,
            None,
            "before",
            None,
        );
        let in_first = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-02-01",
            -200,
            None,
            "first",
            None,
        );
        let in_last = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-02-28",
            -300,
            None,
            "last",
            None,
        );
        let out_after = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-03-01",
            -400,
            None,
            "after",
            None,
        );
        let _ = (out_before, out_after);
        let filter = ViewFilter {
            from: NaiveDate::parse_from_str("2026-02-01", "%Y-%m-%d").unwrap(),
            to: NaiveDate::parse_from_str("2026-02-28", "%Y-%m-%d").unwrap(),
            ..Default::default()
        };
        let ids = list_transactions_filtered(&f.conn, &filter, &TxTableFilter::default())
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect::<Vec<_>>();
        assert_eq!(ids, vec![in_last, in_first], "both bounds in, newest first");
    }

    #[test]
    fn month_filter_matches_the_posted_month() {
        let f = fixture();
        let sep = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-09-30",
            -100,
            None,
            "sep",
            None,
        );
        let oct_first = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-01",
            -200,
            None,
            "oct1",
            None,
        );
        let oct_last = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-31",
            -300,
            None,
            "oct31",
            None,
        );
        let nov = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-11-01",
            -400,
            None,
            "nov",
            None,
        );
        let _ = (sep, nov);
        let oct = table_ids(
            &f.conn,
            &TxTableFilter {
                month: Some("2026-10".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(oct, vec![oct_last, oct_first], "whole month, newest first");
    }

    /// 3.88: the month condition is a half-open `posted_date` range (so it
    /// can use the date index), which must still cover December exactly —
    /// including the new year rollover.
    #[test]
    fn month_filter_covers_december_completely() {
        let f = fixture();
        let before = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-11-30",
            -100,
            None,
            "nov30",
            None,
        );
        let first = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-12-01",
            -200,
            None,
            "dec1",
            None,
        );
        let last = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-12-31",
            -300,
            None,
            "dec31",
            None,
        );
        let after = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2027-01-01",
            -400,
            None,
            "jan1",
            None,
        );
        let _ = (before, after);
        let dec = table_ids(
            &f.conn,
            &TxTableFilter {
                month: Some("2026-12".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(
            dec,
            vec![last, first],
            "the whole of December, New Year's Day excluded"
        );
    }

    /// A malformed month matched no rows under the old `substr` equality;
    /// the range rewrite keeps that.
    #[test]
    fn malformed_month_matches_no_rows() {
        let f = fixture();
        add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "row",
            None,
        );
        for month in ["2026-13", "2026-00", "20260-1", "banana", "2026-1"] {
            let ids = table_ids(
                &f.conn,
                &TxTableFilter {
                    month: Some(month.to_string()),
                    ..Default::default()
                },
            );
            assert!(ids.is_empty(), "{month:?} matches nothing");
        }
    }

    #[test]
    fn category_filter_matches_parent_and_child() {
        let f = fixture();
        let food = conn_food(&f.conn);
        let groceries = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            Some(f.groceries),
            "g",
            None,
        );
        let dining = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            -200,
            Some(f.dining),
            "d",
            None,
        );
        let plain = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-03",
            -300,
            None,
            "plain",
            None,
        );
        let _ = plain;

        let by_child = table_ids(
            &f.conn,
            &TxTableFilter {
                category_id: Some(f.groceries),
                ..Default::default()
            },
        );
        assert_eq!(by_child, vec![groceries], "a child selects only its rows");

        let by_parent = table_ids(
            &f.conn,
            &TxTableFilter {
                category_id: Some(food),
                ..Default::default()
            },
        );
        assert_eq!(
            by_parent,
            vec![dining, groceries],
            "a parent selects its children, not uncategorized"
        );
    }

    #[test]
    fn uncategorized_only_filter() {
        let f = fixture();
        let groceries = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            Some(f.groceries),
            "g",
            None,
        );
        let a = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            -200,
            None,
            "a",
            None,
        );
        let b = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-03",
            -300,
            None,
            "b",
            None,
        );
        let _ = groceries;
        let only = table_ids(
            &f.conn,
            &TxTableFilter {
                narrow: ViewNarrow {
                    uncategorized_only: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        assert_eq!(only, vec![b, a]);
    }

    #[test]
    fn search_is_case_insensitive_on_description_and_merchant() {
        let f = fixture();
        let cafe = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "CORNER CAFE",
            Some("Corner Cafe"),
        );
        let store = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            -200,
            None,
            "GROCER STORE",
            Some("Fresh Mart"),
        );
        let _payroll = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-03",
            999,
            None,
            "PAYROLL DEPOSIT",
            None,
        );

        let search = |term: &str| {
            table_ids(
                &f.conn,
                &TxTableFilter {
                    narrow: ViewNarrow {
                        search: Some(term.to_string()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
        };
        assert_eq!(
            search("cafe"),
            vec![cafe],
            "matches description, case-insensitive"
        );
        assert_eq!(search("CORNER"), vec![cafe]);
        assert_eq!(search("fresh"), vec![store], "matches the merchant column");
        assert_eq!(
            search("grocer store"),
            vec![store],
            "substring across words"
        );
        // 025 T2: notes and tag names join the match; `#tag` is tag-only.
        let noted = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-10-04",
            -400,
            None,
            "BOOK STORE",
            None,
        );
        crate::tags::set_note(&f.conn, noted, Some("Birthday gift for Sam")).unwrap();
        let tagged = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            4,
            "2026-10-05",
            -500,
            None,
            "FLOWER SHOP",
            None,
        );
        crate::tags::add_tag(&f.conn, tagged, "Gift").unwrap();
        assert_eq!(search("birthday"), vec![noted], "matches the note");
        assert_eq!(
            search("gift"),
            vec![tagged, noted],
            "matches tag names and notes, newest first"
        );
        assert_eq!(
            search("#gift"),
            vec![tagged],
            "a #tag term matches tag names exactly, case-insensitive"
        );
        assert_eq!(search("#GIFT"), vec![tagged], "case-insensitive");
        assert_eq!(
            search("#gift shop"),
            vec![tagged],
            "a #tag term combines with the free text"
        );
        assert_eq!(
            search("#cafe"),
            Vec::<i64>::new(),
            "a #tag term never matches descriptions"
        );
        let all = table_ids(&f.conn, &TxTableFilter::default());
        assert_eq!(all.len(), 5, "no search term matches everything");
    }

    /// 025 T2: [`ViewNarrow::tags`] keeps rows carrying any selected tag.
    #[test]
    fn tags_narrow_to_rows_carrying_any_selected_tag() {
        let f = fixture();
        let plain = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "plain",
            None,
        );
        let gifty = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            -200,
            None,
            "gifty",
            None,
        );
        let trip = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-03",
            -300,
            None,
            "trip",
            None,
        );
        let both = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-10-04",
            -400,
            None,
            "both",
            None,
        );
        let gift = crate::tags::add_tag(&f.conn, gifty, "gift").unwrap();
        let travel = crate::tags::add_tag(&f.conn, trip, "trip").unwrap();
        crate::tags::add_tag(&f.conn, both, "gift").unwrap();
        let _ = plain;
        let with_tags = |tag_ids: Vec<i64>| {
            table_ids(
                &f.conn,
                &TxTableFilter {
                    narrow: ViewNarrow {
                        tags: tag_ids,
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
        };
        assert_eq!(with_tags(vec![gift]), vec![both, gifty]);
        assert_eq!(with_tags(vec![travel]), vec![trip]);
        assert_eq!(with_tags(vec![gift, travel]), vec![both, trip, gifty]);
        assert_eq!(with_tags(Vec::new()).len(), 4, "empty means no narrowing");
    }

    #[test]
    fn show_hidden_toggle() {
        let f = fixture();
        let shown = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "shown",
            None,
        );
        let hidden = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            -200,
            None,
            "hidden",
            None,
        );
        set_hidden(&f.conn, hidden, true).unwrap();

        let off = table_ids(&f.conn, &TxTableFilter::default());
        assert_eq!(off, vec![shown], "hidden rows are out by default");
        let on = table_ids(
            &f.conn,
            &TxTableFilter {
                narrow: ViewNarrow {
                    show_hidden: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        assert_eq!(
            on,
            vec![hidden, shown],
            "show hidden brings them back, newest first"
        );
    }

    #[test]
    fn sort_by_date_and_amount() {
        let f = fixture();
        let small = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "small",
            None,
        );
        let refund = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            250,
            None,
            "refund",
            None,
        );
        let big = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-03",
            -900,
            None,
            "big",
            None,
        );
        let _ = refund;

        let sort = |column: TxSortColumn, descending: bool| {
            table_ids(
                &f.conn,
                &TxTableFilter {
                    sort: TxSort { column, descending },
                    ..Default::default()
                },
            )
        };
        assert_eq!(sort(TxSortColumn::Date, true), vec![big, refund, small]);
        assert_eq!(sort(TxSortColumn::Date, false), vec![small, refund, big]);
        assert_eq!(
            sort(TxSortColumn::Amount, true),
            vec![refund, small, big],
            "amount descending: money in (positive) first, then the smaller spend"
        );
        assert_eq!(
            sort(TxSortColumn::Amount, false),
            vec![big, small, refund],
            "amount ascending: the biggest money-out first"
        );
    }

    /// 3.44: Account sorts on the cell's `Institution · Account` text,
    /// case-insensitively; ties fall back to the newest-first date order.
    #[test]
    fn sort_by_account_both_directions() {
        let f = fixture();
        let apple = create_account(&f.conn, "amex", "apple", AccountKind::CreditCard).unwrap();
        let apple_import = seed_import(&f.conn, apple);
        let zebra = create_account(&f.conn, "amex", "Zebra", AccountKind::CreditCard).unwrap();
        let zebra_import = seed_import(&f.conn, zebra);
        let other_import = seed_import(&f.conn, f.other_account_id);
        // Two rows share the account key: they tie and fall back to date.
        let amex_old = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "old",
            None,
        );
        let amex_new = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-09",
            -100,
            None,
            "new",
            None,
        );
        let apple_row = add_row(
            &f.conn,
            apple,
            apple_import,
            0,
            "2026-10-02",
            -100,
            None,
            "apple",
            None,
        );
        let zebra_row = add_row(
            &f.conn,
            zebra,
            zebra_import,
            0,
            "2026-10-03",
            -100,
            None,
            "zebra",
            None,
        );
        let simplii_row = add_row(
            &f.conn,
            f.other_account_id,
            other_import,
            0,
            "2026-10-04",
            -100,
            None,
            "simplii",
            None,
        );

        let sort = |descending: bool| {
            table_ids(
                &f.conn,
                &TxTableFilter {
                    sort: TxSort {
                        column: TxSortColumn::Account,
                        descending,
                    },
                    ..Default::default()
                },
            )
        };
        // NOCASE: "apple" before "Zebra" (binary collation would put
        // "Zebra" first); the institution prefix orders first, so every
        // Simplii row follows every American Express row. The tied pair
        // keeps the newest-first date order in both directions.
        assert_eq!(
            sort(false),
            vec![amex_new, amex_old, apple_row, zebra_row, simplii_row]
        );
        assert_eq!(
            sort(true),
            vec![simplii_row, zebra_row, apple_row, amex_new, amex_old]
        );
    }

    /// 3.44: Description sorts on the trimmed raw description,
    /// case-insensitively; trimmed ties fall back to the date order.
    #[test]
    fn sort_by_description_both_directions() {
        let f = fixture();
        // The two "amazon" rows tie after trimming (one carries trailing
        // whitespace) and fall back to date.
        let amazon_old = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            None,
            "amazon",
            None,
        );
        let amazon_new = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-08",
            -100,
            None,
            "amazon ",
            None,
        );
        let best = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-02",
            -100,
            None,
            "Best Buy",
            None,
        );
        // Leading whitespace: untrimmed it would sort first; trimmed it
        // sorts as "corner cafe", after "Best Buy".
        let corner = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-10-03",
            -100,
            None,
            "  corner cafe  ",
            None,
        );

        let sort = |descending: bool| {
            table_ids(
                &f.conn,
                &TxTableFilter {
                    sort: TxSort {
                        column: TxSortColumn::Description,
                        descending,
                    },
                    ..Default::default()
                },
            )
        };
        // NOCASE: "amazon" before "Best Buy" (binary collation would put
        // "Best Buy" first). The tied pair keeps the newest-first date
        // order in both directions.
        assert_eq!(sort(false), vec![amazon_new, amazon_old, best, corner]);
        assert_eq!(sort(true), vec![corner, best, amazon_new, amazon_old]);
    }

    /// 3.44: Category sorts on the category name, `Uncategorized` included
    /// by its label, case-insensitively.
    #[test]
    fn sort_by_category_both_directions() {
        let f = fixture();
        let bath = create_parent(&f.conn, "bath", CategoryKind::Expense).unwrap();
        let water = create_parent(&f.conn, "water", CategoryKind::Expense).unwrap();
        let bath_row = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-10-01",
            -100,
            Some(bath),
            "bath",
            None,
        );
        let groceries_row = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-10-02",
            -100,
            Some(f.groceries),
            "groceries",
            None,
        );
        let uncat = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-10-03",
            -100,
            None,
            "uncategorized",
            None,
        );
        let water_row = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-10-04",
            -100,
            Some(water),
            "water",
            None,
        );

        let sort = |descending: bool| {
            table_ids(
                &f.conn,
                &TxTableFilter {
                    sort: TxSort {
                        column: TxSortColumn::Category,
                        descending,
                    },
                    ..Default::default()
                },
            )
        };
        // NOCASE: "bath" before "Groceries" (binary collation would put
        // "Groceries" first); the NULL row sorts as "Uncategorized", in
        // the middle in both directions — not first or last by NULL-ness.
        assert_eq!(sort(false), vec![bath_row, groceries_row, uncat, water_row]);
        assert_eq!(sort(true), vec![water_row, uncat, groceries_row, bath_row]);
    }

    #[test]
    fn date_bounds_are_inclusive() {
        let f = fixture();
        add_txn(&f.conn, f.account_id, f.import_id, "2026-01-31", -100, None);
        add_txn(&f.conn, f.account_id, f.import_id, "2026-02-01", -200, None);
        add_txn(&f.conn, f.account_id, f.import_id, "2026-02-28", -300, None);
        add_txn(&f.conn, f.account_id, f.import_id, "2026-03-01", -400, None);
        let filter = range("2026-02-01", "2026-02-28", &[], false);
        let rows = spend_by_category(&f.conn, &filter, None, &ViewNarrow::default(), None).unwrap();
        assert_eq!(rows.iter().map(|r| r.spend_cents).sum::<i64>(), 500);
        let summary = monthly_summary(&f.conn, &filter, &ViewNarrow::default()).unwrap();
        assert_eq!(summary.months, ["2026-02"]);
        assert_eq!(named(&summary, "Spend").months, [500]);
    }

    #[test]
    fn shares_sum_to_one_in_both_views() {
        let f = fixture();
        let fun = create_parent(&f.conn, "Fun", CategoryKind::Expense).unwrap();
        let games = create_child(&f.conn, fun, "Games").unwrap();
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-05",
            -4000,
            Some(f.groceries),
        );
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-06",
            -3000,
            Some(f.dining),
        );
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-07",
            -3000,
            Some(games),
        );

        let rows = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].name.as_str(), rows[0].spend_cents), ("Food", 7000));
        assert!((rows[0].share - 0.7).abs() < 1e-9);
        assert!((rows[1].share - 0.3).abs() < 1e-9);
        assert!((rows.iter().map(|r| r.share).sum::<f64>() - 1.0).abs() < 1e-9);

        let children = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            Some(f.groceries),
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert!(children.is_empty(), "Groceries is a child, not a parent");
        let food = conn_food(&f.conn);
        let children = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            Some(food),
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert_eq!(
            children
                .iter()
                .map(|r| (r.name.as_str(), r.spend_cents))
                .collect::<Vec<_>>(),
            vec![("Groceries", 4000), ("Dining", 3000)],
            "children sorted by spend descending, uncategorized rows left out"
        );
        assert!((children.iter().map(|r| r.share).sum::<f64>() - 1.0).abs() < 1e-9);
    }

    fn conn_food(conn: &Connection) -> i64 {
        conn.query_row(
            "SELECT id FROM categories WHERE name = 'Food' AND parent_id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn zero_total_gives_zero_shares() {
        let f = fixture();
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-05",
            -5000,
            Some(f.groceries),
        );
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-10-06",
            5000,
            Some(f.groceries),
        );
        let rows = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            None,
        )
        .unwrap();
        assert_eq!(rows.len(), 1, "a netted-to-zero category still has a row");
        assert_eq!((rows[0].spend_cents, rows[0].share), (0, 0.0));
    }

    #[test]
    fn monthly_summary_grid_children_and_net_rows() {
        let f = fixture();
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-01-15",
            -1000,
            Some(f.groceries),
        );
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-03-20",
            -3000,
            Some(f.groceries),
        );
        add_txn(
            &f.conn,
            f.account_id,
            f.import_id,
            "2026-02-14",
            45_000,
            Some(f.payroll),
        );
        let filter = range("2026-01-01", "2026-03-31", &[], false);
        let summary = monthly_summary(&f.conn, &filter, &ViewNarrow::default()).unwrap();
        assert_eq!(summary.months, ["2026-01", "2026-02", "2026-03"]);

        let food = named(&summary, "Food");
        assert_eq!(food.id, Some(conn_food(&f.conn)));
        assert_eq!(
            food.months,
            [1000, 0, 3000],
            "empty February is a zero column"
        );
        assert_eq!(food.total, 4000);
        let groceries = named(&summary, "Groceries");
        assert_eq!(groceries.id, Some(f.groceries));
        assert_eq!(groceries.months, [1000, 0, 3000]);
        // child rows sit directly under their parent
        let names: Vec<&str> = summary.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Food", "Groceries", "Income", "Spend", "Net"]);
        assert_eq!(named(&summary, "Income").months, [0, 45_000, 0]);
        assert_eq!(named(&summary, "Income").id, None);
        assert_eq!(named(&summary, "Spend").months, [1000, 0, 3000]);
        let net = named(&summary, "Net");
        assert_eq!(net.months, [-1000, 45_000, -3000], "Net = Income - Spend");
        assert_eq!(net.total, 41_000);
    }

    #[test]
    fn monthly_summary_open_filter_clamps_to_data_months() {
        let f = fixture();
        add_txn(&f.conn, f.account_id, f.import_id, "2026-09-30", -100, None);
        add_txn(&f.conn, f.account_id, f.import_id, "2026-11-01", -200, None);
        let summary =
            monthly_summary(&f.conn, &ViewFilter::default(), &ViewNarrow::default()).unwrap();
        assert_eq!(summary.months, ["2026-09", "2026-10", "2026-11"]);
        assert_eq!(named(&summary, "Spend").months, [100, 0, 200]);

        let conn = open_in_memory().unwrap();
        let summary =
            monthly_summary(&conn, &ViewFilter::default(), &ViewNarrow::default()).unwrap();
        assert!(summary.months.is_empty(), "no data, no month columns");
        assert_eq!(summary.rows.len(), 3, "Income, Spend and Net remain");
    }

    /// The same search, show-hidden and uncategorized-only state narrows
    /// the chart, the summary and the table alike: they are the
    /// dashboard's filters, not the table's alone (3.46).
    #[test]
    fn the_view_narrow_applies_to_chart_summary_and_table() {
        let f = fixture();
        let beans = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-01-20",
            -40_000,
            Some(f.groceries),
            "Coffee beans",
            None,
        );
        add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-01-05",
            -90_000,
            Some(f.groceries),
            "Coffee run",
            None,
        );
        let secret = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-01-21",
            -30_000,
            Some(f.dining),
            "Secret treat",
            None,
        );
        set_hidden(&f.conn, secret, true).unwrap();
        let odd = add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            3,
            "2026-01-22",
            -5_000,
            None,
            "Odd income",
            None,
        );

        // A search narrows the chart, the summary and the table alike.
        let narrow = ViewNarrow {
            search: Some("beans".into()),
            ..Default::default()
        };
        let chart =
            spend_by_category(&f.conn, &ViewFilter::default(), None, &narrow, None).unwrap();
        assert_eq!(chart.len(), 1, "only the searched category remains");
        assert_eq!(chart[0].name, "Food");
        assert_eq!(chart[0].spend_cents, 40_000, "and only the searched money");
        let summary = monthly_summary(&f.conn, &ViewFilter::default(), &narrow).unwrap();
        assert_eq!(named(&summary, "Spend").total, 40_000);
        assert_eq!(
            table_ids(
                &f.conn,
                &TxTableFilter {
                    narrow,
                    ..Default::default()
                }
            ),
            vec![beans]
        );

        // Show-hidden brings the hidden row back into all three.
        let narrow = ViewNarrow {
            show_hidden: true,
            ..Default::default()
        };
        let chart =
            spend_by_category(&f.conn, &ViewFilter::default(), None, &narrow, None).unwrap();
        let food = chart.iter().find(|r| r.name == "Food").unwrap();
        assert_eq!(food.spend_cents, 160_000, "the hidden spend counts again");
        let summary = monthly_summary(&f.conn, &ViewFilter::default(), &narrow).unwrap();
        assert_eq!(named(&summary, "Spend").total, 165_000);
        let ids = table_ids(
            &f.conn,
            &TxTableFilter {
                narrow,
                ..Default::default()
            },
        );
        assert!(ids.contains(&secret), "the hidden row is back in the table");

        // Uncategorized only keeps the uncategorised row in all three.
        let narrow = ViewNarrow {
            uncategorized_only: true,
            ..Default::default()
        };
        let chart =
            spend_by_category(&f.conn, &ViewFilter::default(), None, &narrow, None).unwrap();
        assert_eq!(
            chart.iter().filter(|r| r.name != UNCATEGORIZED).count(),
            0,
            "no named category survives"
        );
        assert_eq!(chart[0].spend_cents, 5_000);
        let summary = monthly_summary(&f.conn, &ViewFilter::default(), &narrow).unwrap();
        assert_eq!(named(&summary, "Uncategorized").total, 5_000);
        assert_eq!(named(&summary, "Spend").total, 5_000);
        assert_eq!(
            table_ids(
                &f.conn,
                &TxTableFilter {
                    narrow,
                    ..Default::default()
                }
            ),
            vec![odd]
        );
    }

    /// A chart month narrows the chart rows — categories without spending
    /// in that month drop out — while the summary grid keeps every month,
    /// or the selected month's highlight and drill-down would lose their
    /// grid (3.46).
    #[test]
    fn a_chart_month_narrows_the_chart_but_not_the_summary() {
        let f = fixture();
        let play = create_parent(&f.conn, "Play", CategoryKind::Expense).unwrap();
        let games = create_child(&f.conn, play, "Games").unwrap();
        add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            0,
            "2026-01-05",
            -90_000,
            Some(f.groceries),
            "January beans",
            None,
        );
        add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            1,
            "2026-02-05",
            -40_000,
            Some(f.groceries),
            "February beans",
            None,
        );
        add_row(
            &f.conn,
            f.account_id,
            f.import_id,
            2,
            "2026-01-08",
            -70_000,
            Some(games),
            "January games",
            None,
        );

        let chart = spend_by_category(
            &f.conn,
            &ViewFilter::default(),
            None,
            &ViewNarrow::default(),
            Some("2026-02"),
        )
        .unwrap();
        assert_eq!(chart.len(), 1, "the January-only category drops out");
        assert_eq!(chart[0].name, "Food");
        assert_eq!(chart[0].spend_cents, 40_000, "only February is spent");
        assert_eq!(chart[0].share, 1.0, "shares rebase on the month");

        let summary =
            monthly_summary(&f.conn, &ViewFilter::default(), &ViewNarrow::default()).unwrap();
        assert!(
            summary.months.contains(&"2026-01".to_string())
                && summary.months.contains(&"2026-02".to_string()),
            "the grid keeps its months"
        );
        assert_eq!(
            named(&summary, "Food").total,
            130_000,
            "the grid is not month-narrowed"
        );
    }

    #[test]
    fn selecting_a_transfer_category_overrides_the_exclusion() {
        let conn = open_in_memory().unwrap();
        let acc = account(&conn, "simplii");
        let imp = seed_import(&conn, acc);
        let tparent = create_parent(&conn, "WeTransfer", CategoryKind::Transfer).unwrap();
        let tchild = create_child(&conn, tparent, "Legs").unwrap();
        let food = create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
        let groceries = create_child(&conn, food, "Groceries").unwrap();
        let out = add_txn(&conn, acc, imp, "2026-11-02", -5_000, Some(tchild));
        let _ = add_txn(&conn, acc, imp, "2026-11-03", -1_500, Some(groceries));

        let filter = range("2026-01-01", "2026-12-31", &[], false);
        let table = TxTableFilter {
            narrow: ViewNarrow::default(),
            category_id: Some(tchild),
            month: None,
            sort: TxSort::default(),
        };
        let rows = list_transactions_filtered(&conn, &filter, &table).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![out],
            "a selected transfer child shows its legs with Include transfers off"
        );
        assert_eq!(
            count_transactions_filtered(&conn, &filter, &table).unwrap(),
            1,
            "the count agrees with the rows"
        );

        // A selected transfer *parent* matches its children's rows too.
        let table = TxTableFilter {
            category_id: Some(tparent),
            ..table
        };
        let rows = list_transactions_filtered(&conn, &filter, &table).unwrap();
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![out]);

        // Without a category selection the exclusion still stands, and an
        // expense selection never pulls transfers in.
        let table = TxTableFilter {
            category_id: None,
            ..table
        };
        let rows = list_transactions_filtered(&conn, &filter, &table).unwrap();
        assert!(rows.iter().all(|r| r.id != out));
        let table = TxTableFilter {
            category_id: Some(groceries),
            ..table
        };
        let rows = list_transactions_filtered(&conn, &filter, &table).unwrap();
        assert!(rows.iter().all(|r| r.id != out));
    }

    #[test]
    fn category_transactions_includes_children_and_skips_hidden() {
        let conn = open_in_memory().unwrap();
        let acc = account(&conn, "simplii");
        let imp = seed_import(&conn, acc);
        let food = create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
        let groceries = create_child(&conn, food, "Groceries").unwrap();
        let rent = create_parent(&conn, "Rent", CategoryKind::Expense).unwrap();

        let own = add_txn(&conn, acc, imp, "2026-11-01", -1_000, Some(food));
        let child = add_txn(&conn, acc, imp, "2026-11-02", -2_000, Some(groceries));
        let hidden = add_txn(&conn, acc, imp, "2026-11-03", -3_000, Some(groceries));
        set_hidden(&conn, hidden, true).unwrap();
        let _ = add_txn(&conn, acc, imp, "2026-11-04", -900, Some(rent));
        let _ = add_txn(&conn, acc, imp, "2026-11-05", -800, None);

        // A parent selection lists its own and its children's rows, and
        // never another category's or an uncategorized one; hidden rows
        // are excluded.
        let rows = list_category_transactions(&conn, food, 100).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![child, own],
            "parent lists its own and its child's non-hidden rows"
        );

        // A child selection lists only that child's rows.
        let rows = list_category_transactions(&conn, groceries, 100).unwrap();
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![child]);
    }

    #[test]
    fn category_transactions_orders_newest_first_and_caps_at_limit() {
        let conn = open_in_memory().unwrap();
        let acc = account(&conn, "simplii");
        let imp = seed_import(&conn, acc);
        let parent = create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
        let child = create_child(&conn, parent, "Groceries").unwrap();

        let old = add_txn(&conn, acc, imp, "2026-01-01", -100, Some(parent));
        let mid_newer = add_txn(&conn, acc, imp, "2026-06-01", -200, Some(child));
        // Same date on both rows: the later id (later import) sorts first.
        let tie_older = add_txn(&conn, acc, imp, "2026-11-02", -300, Some(child));
        let tie_newer = add_txn(&conn, acc, imp, "2026-11-02", -400, Some(parent));

        let rows = list_category_transactions(&conn, parent, 100).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![tie_newer, tie_older, mid_newer, old],
            "posted_date DESC, then id DESC"
        );

        // The cap keeps the newest rows.
        let rows = list_category_transactions(&conn, parent, 2).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![tie_newer, tie_older]
        );
    }
}
