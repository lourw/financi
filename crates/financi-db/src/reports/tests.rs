//! Seeded tests for the report queries: a target month with a trailing
//! half-year of spend, and a year with a prior year for Δ.

use super::*;
use crate::categories::{card_payment_category, create_child, create_parent};
use crate::{create_account, open_in_memory};
use financi_core::{AccountKind, CategoryKind};
use rusqlite::Connection;

struct Fixture {
    conn: Connection,
    acct: i64,
    imp: i64,
}

impl Fixture {
    fn new() -> Self {
        let conn = open_in_memory().unwrap();
        let acct = create_account(&conn, "amex", "acct-amex", AccountKind::CreditCard).unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
            [acct],
        )
        .unwrap();
        Self {
            imp: conn.last_insert_rowid(),
            conn,
            acct,
        }
    }

    fn txn(&self, date: &str, cents: i64, cat: Option<i64>, merchant: &str, hidden: bool) {
        self.conn
            .execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                            row_hash, posted_date, amount_cents,
                                            description_raw, merchant, category_id, hidden)
                 VALUES (?1, ?2, 0, X'00', ?3, ?4, ?5, 'ROW', ?6, ?7, ?8)",
                (
                    self.acct,
                    self.imp,
                    uuid::Uuid::new_v4().to_string(),
                    date,
                    cents,
                    merchant,
                    cat,
                    hidden,
                ),
            )
            .unwrap();
    }
}

#[test]
fn monthly_review_totals_changes_merchants_and_top_expenses() {
    let f = Fixture::new();
    let food = create_parent(&f.conn, "Food", CategoryKind::Expense).unwrap();
    let fun = create_parent(&f.conn, "Fun", CategoryKind::Expense).unwrap();
    let salary = create_parent(&f.conn, "Salary", CategoryKind::Income).unwrap();
    // A transfer-kind parent already exists from the seed; file under it.
    let card = card_payment_category(&f.conn).unwrap();
    let transfers = f
        .conn
        .query_row(
            "SELECT parent_id FROM categories WHERE id = ?1",
            [card],
            |r| r.get::<_, i64>(0),
        )
        .unwrap();
    // Trailing six months (2025-09 .. 2026-02): Food 100.00, Fun 200.00.
    for m in [
        "2025-09", "2025-10", "2025-11", "2025-12", "2026-01", "2026-02",
    ] {
        f.txn(&format!("{m}-15"), -10_000, Some(food), "OLD CO", false);
        f.txn(&format!("{m}-16"), -20_000, Some(fun), "OLD CO", false);
    }
    // Review month 2026-03: spend 315.00, income 1000.00.
    f.txn("2026-03-02", -20_000, Some(food), "NEW CO", false);
    f.txn("2026-03-03", -5_000, Some(food), "OLD CO", false);
    f.txn("2026-03-04", -5_000, Some(fun), "OLD CO", false);
    f.txn("2026-03-05", -1_500, None, "NEW CO", false);
    f.txn("2026-03-01", 100_000, Some(salary), "PAYROLL", false);
    // Never counted: a transfer row and a hidden row.
    f.txn("2026-03-06", -999_999, Some(transfers), "BANK", false);
    f.txn("2026-03-07", -500_000, Some(food), "OLD CO", true);

    let r = monthly_review(&f.conn, "2026-03").unwrap();
    assert_eq!(
        (r.spend_cents, r.income_cents, r.net_cents),
        (31_500, 100_000, 68_500)
    );
    assert_eq!(r.avg6_spend_cents, 30_000.0);
    assert_eq!(r.spend_vs_avg_cents, 1_500);
    let changes: Vec<(&str, i64, Option<f64>)> = r
        .category_changes
        .iter()
        .map(|c| (c.name.as_str(), c.change_cents, c.change_pct))
        .collect();
    assert_eq!(
        changes,
        vec![
            ("Food", 15_000, Some(150.0)),
            ("Fun", -15_000, Some(-75.0)),
            ("Uncategorized", 1_500, None),
        ]
    );
    // New = spend rows in 2026-03 whose merchant never appeared before.
    assert_eq!(r.new_merchants, ["NEW CO"]);
    let top: Vec<i64> = r.top_expenses.iter().map(|e| e.cents).collect();
    assert_eq!(top, [20_000, 5_000, 5_000, 1_500]);
    assert_eq!(r.top_expenses[0].merchant.as_deref(), Some("NEW CO"));
}

#[test]
fn monthly_review_keeps_biggest_changes_and_handles_empty_months() {
    let f = Fixture::new();
    for i in 1..=7i64 {
        let c = create_parent(&f.conn, &format!("C{i}"), CategoryKind::Expense).unwrap();
        f.txn(&format!("2026-03-{i:02}"), -i * 1_000, Some(c), "M", false);
    }
    let r = monthly_review(&f.conn, "2026-03").unwrap();
    assert_eq!(r.category_changes.len(), 5);
    assert_eq!(r.category_changes[0].name, "C7");

    // A month with no data anywhere returns zeroes and no rows.
    let e = monthly_review(&f.conn, "2020-01").unwrap();
    assert_eq!(e.month, "2020-01");
    assert_eq!(
        (
            e.spend_cents,
            e.income_cents,
            e.net_cents,
            e.spend_vs_avg_cents
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(e.avg6_spend_cents, 0.0);
    assert!(
        e.category_changes.is_empty() && e.new_merchants.is_empty() && e.top_expenses.is_empty()
    );
}

#[test]
fn year_review_grid_merchants_and_previous_year() {
    let f = Fixture::new();
    let food = create_parent(&f.conn, "Food", CategoryKind::Expense).unwrap();
    let groceries = create_child(&f.conn, food, "Groceries").unwrap();
    let restaurants = create_child(&f.conn, food, "Restaurants").unwrap();
    let salary = create_parent(&f.conn, "Salary", CategoryKind::Income).unwrap();
    f.txn("2026-01-10", -10_000, Some(groceries), "MARKET", false);
    f.txn("2026-02-10", -20_000, Some(groceries), "MARKET", false);
    f.txn("2026-02-11", -5_000, Some(restaurants), "DINE", false);
    f.txn("2026-01-05", 50_000, Some(salary), "PAYROLL", false);
    f.txn("2026-06-05", 50_000, Some(salary), "PAYROLL", false);
    // 21 more merchants in March: M00 spends 1.00, M20 spends 21.00.
    for i in 0..21i64 {
        f.txn(
            "2026-03-10",
            -(100 + i * 100),
            None,
            &format!("M{i:02}"),
            false,
        );
    }
    // Prior year: spend 300.00, income 400.00.
    f.txn("2025-05-10", -30_000, Some(groceries), "MARKET", false);
    f.txn("2025-05-05", 40_000, Some(salary), "PAYROLL", false);

    let y = year_review(&f.conn, 2026).unwrap();
    assert_eq!(y.year, 2026);
    let months: Vec<String> = (1..=12).map(|m| format!("2026-{m:02}")).collect();
    assert_eq!(y.totals.summary.months, months);

    let row = |t: &YearTotals, name: &str| {
        t.summary
            .rows
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("no row named {name:?}"))
            .clone()
    };
    let food = row(&y.totals, "Food");
    assert_eq!(food.total, 35_000);
    assert_eq!((food.months[0], food.months[1]), (10_000, 25_000));
    // Children follow their parent in the grid.
    let names: Vec<&str> = y
        .totals
        .summary
        .rows
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(
        names.iter().position(|n| *n == "Groceries"),
        names.iter().position(|n| *n == "Food").map(|i| i + 1)
    );
    assert_eq!(row(&y.totals, "Groceries").total, 30_000);

    // Income per month, and the Spend/Net totals over the year.
    let income = row(&y.totals, "Income");
    assert_eq!(
        (income.months[0], income.months[5], income.total),
        (50_000, 50_000, 100_000)
    );
    assert_eq!(row(&y.totals, "Spend").total, 58_100);
    assert_eq!(row(&y.totals, "Net").total, 41_900);

    // Top merchants: 20 of 23, MARKET first (netted, counted), M02 dropped.
    assert_eq!(y.totals.top_merchants.len(), 20);
    assert_eq!(
        (
            y.totals.top_merchants[0].merchant.as_str(),
            y.totals.top_merchants[0].total_cents,
            y.totals.top_merchants[0].count
        ),
        ("MARKET", 30_000, 2)
    );
    assert_eq!(y.totals.top_merchants[19].merchant, "M03");

    // Previous year carries the same totals for 2025 so Δ can be computed.
    assert_eq!(y.previous.summary.months[0], "2025-01");
    assert_eq!(row(&y.previous, "Groceries").total, 30_000);
    assert_eq!(row(&y.previous, "Income").total, 40_000);
    assert_eq!(y.previous.top_merchants[0].merchant, "MARKET");
    assert_eq!(y.previous.top_merchants[0].count, 1);
}
