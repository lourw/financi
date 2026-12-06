use chrono::NaiveDate;
use rusqlite::{Connection, params};

use financi_core::CategoryKind;

use crate::DbError;
use crate::categories::{create_child, create_parent};
use crate::forecast::forecast;
use crate::recurring::{detect_recurring, set_recurring_status};

/// A fixed "today" so date-relative assertions can never rot.
fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

const TODAY: NaiveDate = match NaiveDate::from_ymd_opt(2026, 12, 5) {
    Some(d) => d,
    None => panic!("fixed fixture date"),
};

/// A database with one account, one import and no transactions.
fn setup() -> Connection {
    let conn = crate::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO accounts (account_key, institution_id, name, kind)
         VALUES ('acct-1', 1, 'Cobalt', 'credit_card')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [],
    )
    .unwrap();
    conn
}

/// Insert one signed-cent row and return its id.
fn tx(conn: &Connection, description: &str, day: &str, amount: i64) -> i64 {
    let n: i64 = conn
        .query_row("SELECT count(*) FROM transactions", [], |r| r.get(0))
        .unwrap();
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                   row_hash, posted_date, amount_cents, description_raw)
         VALUES (1, 1, ?1, X'00', ?2, ?3, ?4, ?5)",
        params![n, format!("hash-{n}"), day, amount, description],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Insert one expense row into `category_id`.
fn tx_in(conn: &Connection, category_id: i64, description: &str, day: &str, amount: i64) {
    let id = tx(conn, description, day, amount);
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        params![category_id, id],
    )
    .unwrap();
}

/// Seed a monthly Netflix series last charged 2026-11-05 (next 2026-12-05).
fn netflix(conn: &Connection, amount: i64) {
    for day in ["2026-08-05", "2026-09-05", "2026-10-05", "2026-11-05"] {
        tx(conn, "NETFLIX.COM", day, amount);
    }
}

#[test]
fn forecast_projects_bills_per_month() {
    let conn = setup();
    netflix(&conn, -1299);
    detect_recurring(&conn).unwrap();
    let months = forecast(&conn, 3, TODAY).unwrap();
    let labels: Vec<&str> = months.iter().map(|m| m.month.as_str()).collect();
    assert_eq!(labels, ["2026-12", "2027-01", "2027-02"]);
    // One projected occurrence per month at the latest amount, on the
    // expected dates (11-05 + 30d steps).
    for (m, day) in months
        .iter()
        .zip([date(2026, 12, 5), date(2027, 1, 4), date(2027, 2, 3)])
    {
        assert_eq!(m.bills, vec![("NETFLIX.COM".to_string(), -1299, day)]);
    }
    assert_eq!(months[0].recurring_income_cents, 0);
}

#[test]
fn forecast_excludes_stopped_and_ignored_series() {
    let conn = setup();
    netflix(&conn, -1299);
    // Stopped: last charged 2026-06-01, more than 1.5 monthly cadences ago.
    for day in ["2026-04-01", "2026-05-01", "2026-06-01"] {
        tx(&conn, "GYM", day, -2500);
    }
    // Ignored: an otherwise-active series the user dismissed.
    for day in ["2026-08-15", "2026-09-15", "2026-10-15", "2026-11-15"] {
        tx(&conn, "HULU", day, -1799);
    }
    detect_recurring(&conn).unwrap();
    let hulu: i64 = conn
        .query_row(
            "SELECT id FROM recurring_series WHERE merchant = 'HULU'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    set_recurring_status(&conn, hulu, "ignored").unwrap();

    let months = forecast(&conn, 3, TODAY).unwrap();
    let merchants: Vec<String> = months
        .iter()
        .flat_map(|m| m.bills.iter().map(|b| b.0.clone()))
        .collect();
    assert!(
        merchants.iter().all(|m| m == "NETFLIX.COM"),
        "{merchants:?}"
    );
    assert_eq!(merchants.len(), 3); // Netflix in each month, nothing else
}

#[test]
fn forecast_uses_latest_amount_after_price_increase() {
    let conn = setup();
    for day in ["2026-08-05", "2026-09-05", "2026-10-05"] {
        tx(&conn, "NETFLIX.COM", day, -1299);
    }
    tx(&conn, "NETFLIX.COM", "2026-11-05", -1449);
    detect_recurring(&conn).unwrap();
    let months = forecast(&conn, 1, TODAY).unwrap();
    assert_eq!(
        months[0].bills,
        vec![("NETFLIX.COM".to_string(), -1449, date(2026, 12, 5))]
    );
}

#[test]
fn forecast_variable_spend_is_trailing_median_per_category() {
    let conn = setup();
    let parent = create_parent(&conn, "Groceries", CategoryKind::Expense).unwrap();
    let groceries = create_child(&conn, parent, "Supermarkets").unwrap();
    // Groceries: one total per month Jun-Nov; median (upper middle) -300.
    for (day, cents) in [
        ("2026-06-10", -100),
        ("2026-07-10", -200),
        ("2026-08-10", -300),
        ("2026-09-10", -400),
        ("2026-10-10", -500),
        ("2026-11-10", -600),
    ] {
        tx_in(&conn, groceries, "GROCER", day, cents);
    }
    // Uncategorized bucket: one November row only -> its median is -50.
    tx(&conn, "CORNER SHOP", "2026-11-20", -50);
    // Excluded: older than the trailing six months, income, and hidden.
    tx_in(&conn, groceries, "GROCER", "2026-05-31", -9999);
    let income_parent = create_parent(&conn, "Pay", CategoryKind::Income).unwrap();
    let salary = create_child(&conn, income_parent, "Salary").unwrap();
    tx_in(&conn, salary, "PAYROLL", "2026-11-25", 20_000);
    let hidden = tx(&conn, "GHOST", "2026-11-21", -777);
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [hidden])
        .unwrap();

    let months = forecast(&conn, 3, TODAY).unwrap();
    for m in &months {
        // Groceries median -300 (upper middle of six totals) + uncategorized -50.
        assert_eq!(m.variable_spend_cents, -350);
        assert!(m.bills.is_empty());
        assert_eq!(m.net_cents, -350);
    }
}

#[test]
fn forecast_variable_excludes_series_members() {
    let conn = setup();
    let parent = create_parent(&conn, "Dining", CategoryKind::Expense).unwrap();
    let dining = create_child(&conn, parent, "Restaurants").unwrap();
    netflix(&conn, -1299);
    // Two grocery rows only: below the 3-occurrence series threshold.
    tx_in(&conn, dining, "DINER", "2026-06-15", -5000);
    tx_in(&conn, dining, "DINER", "2026-11-15", -5000);
    detect_recurring(&conn).unwrap();
    let months = forecast(&conn, 1, TODAY).unwrap();
    // The Netflix rows are series members and must not inflate the median.
    assert_eq!(months[0].variable_spend_cents, -5000);
}

#[test]
fn forecast_net_arithmetic() {
    let conn = setup();
    netflix(&conn, -1299);
    // A seeded income series (detection only tracks expenses): +3500.00
    // monthly, last paid 2026-11-25, so the next one lands 2026-12-25.
    let p1 = tx(&conn, "ACME PAYROLL", "2026-10-25", 350_000);
    let p2 = tx(&conn, "ACME PAYROLL", "2026-11-25", 350_000);
    conn.execute(
        "INSERT INTO recurring_series
            (merchant, cadence_days, amount_cents, first_seen, last_seen, status)
         VALUES ('ACME PAYROLL', 30, 350000, '2026-10-25', '2026-11-25', 'auto')",
        [],
    )
    .unwrap();
    let sid = conn.last_insert_rowid();
    for id in [p1, p2] {
        conn.execute(
            "INSERT INTO recurring_members (series_id, transaction_id) VALUES (?1, ?2)",
            params![sid, id],
        )
        .unwrap();
    }
    // Variable spend for December: one -450 November row (June too).
    tx(&conn, "MARKET", "2026-06-10", -450);
    tx(&conn, "MARKET", "2026-11-10", -450);
    detect_recurring(&conn).unwrap();

    let months = forecast(&conn, 1, TODAY).unwrap();
    let m = &months[0];
    assert_eq!(m.recurring_income_cents, 350_000);
    assert_eq!(
        m.bills,
        vec![("NETFLIX.COM".to_string(), -1299, date(2026, 12, 5))]
    );
    assert_eq!(m.variable_spend_cents, -450);
    assert_eq!(m.net_cents, 350_000 - 1299 - 450);
}

#[test]
fn forecast_rejects_out_of_range_months() {
    let conn = setup();
    assert!(matches!(
        forecast(&conn, 0, TODAY),
        Err(DbError::BadForecastMonths(0))
    ));
    assert!(matches!(
        forecast(&conn, 4, TODAY),
        Err(DbError::BadForecastMonths(4))
    ));
    assert_eq!(forecast(&conn, 1, TODAY).unwrap().len(), 1);
    assert_eq!(forecast(&conn, 2, TODAY).unwrap().len(), 2);
    assert_eq!(forecast(&conn, 3, TODAY).unwrap().len(), 3);
}
