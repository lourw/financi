use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};

use financi_core::{AccountKind, CategoryKind, RawFile, read_raw_file};
use financi_parsers::amex::Amex;

use crate::categories::{create_child, create_parent};
use crate::import::{CommitOptions, commit_import};
use crate::rules::add_rule;

use super::{RecurringSeries, detect_recurring, list_recurring};

/// A fixed "today" so date-relative assertions can never rot.
fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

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

/// Insert one expense row (`amount` is negative, money out).
fn tx(conn: &Connection, description: &str, date: &str, amount: i64) {
    let n: i64 = conn
        .query_row("SELECT count(*) FROM transactions", [], |r| r.get(0))
        .unwrap();
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                   row_hash, posted_date, amount_cents, description_raw)
         VALUES (1, 1, ?1, X'00', ?2, ?3, ?4, ?5)",
        params![n, format!("hash-{n}"), date, amount, description],
    )
    .unwrap();
}

/// The stored series for `merchant` plus its member count, if any.
fn series_for(conn: &Connection, merchant: &str) -> Option<(RecurringSeries, i64)> {
    let s = conn
        .query_row(
            "SELECT id, merchant, cadence_days, amount_cents, first_seen, last_seen, status
               FROM recurring_series
              WHERE merchant = ?1",
            [merchant],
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
        )
        .optional()
        .unwrap();
    s.map(|s| {
        let n = conn
            .query_row(
                "SELECT count(*) FROM recurring_members WHERE series_id = ?1",
                [s.id],
                |r| r.get(0),
            )
            .unwrap();
        (s, n)
    })
}

#[test]
fn detects_monthly_series() {
    let conn = setup();
    for date in [
        "2026-01-05",
        "2026-02-05",
        "2026-03-05",
        "2026-04-05",
        "2026-05-05",
    ] {
        tx(&conn, "NETFLIX.COM", date, -1299);
    }
    let found = detect_recurring(&conn).unwrap();
    assert_eq!(found.len(), 1);
    let (s, members) = series_for(&conn, "NETFLIX.COM").unwrap();
    assert_eq!(s.cadence_days, 30);
    assert_eq!(s.amount_cents, -1299);
    assert_eq!(
        (s.first_seen.as_str(), s.last_seen.as_str()),
        ("2026-01-05", "2026-05-05")
    );
    assert_eq!(s.status, "auto");
    assert_eq!(members, 5);
}

#[test]
fn detects_yearly_series() {
    let conn = setup();
    // 365 and 366 day gaps: both within 365 +/- 20 %.
    for date in ["2023-03-10", "2024-03-09", "2025-03-10"] {
        tx(&conn, "INSURANCE CO", date, -45000);
    }
    detect_recurring(&conn).unwrap();
    let (s, members) = series_for(&conn, "INSURANCE CO").unwrap();
    assert_eq!(s.cadence_days, 365);
    assert_eq!(members, 3);
}

#[test]
fn detects_weekly_series() {
    let conn = setup();
    for date in ["2026-09-01", "2026-09-08", "2026-09-15", "2026-09-22"] {
        tx(&conn, "COFFEE SHOP  VANCOUVER", date, -575);
    }
    detect_recurring(&conn).unwrap();
    let (s, members) = series_for(&conn, "COFFEE SHOP").unwrap();
    assert_eq!(s.cadence_days, 7);
    assert_eq!(members, 4);
}

#[test]
fn jittered_dates_still_match() {
    let conn = setup();
    // Gaps of 24, 36, 25, 36 days: all within 30 +/- 20 % (inclusive).
    for date in [
        "2025-01-01",
        "2025-01-25",
        "2025-03-02",
        "2025-03-27",
        "2025-05-02",
    ] {
        tx(&conn, "GYM MEMBERSHIP", date, -3999);
    }
    detect_recurring(&conn).unwrap();
    let (s, members) = series_for(&conn, "GYM MEMBERSHIP").unwrap();
    assert_eq!(s.cadence_days, 30);
    assert_eq!(members, 5);
}

#[test]
fn price_change_stays_in_one_series() {
    let conn = setup();
    // 10.00/month then 11.50/month: the new price is exactly 15 % off the
    // median, so all five rows stay in one series.
    for date in ["2026-01-10", "2026-02-10", "2026-03-10"] {
        tx(&conn, "STREAMING", date, -1000);
    }
    for date in ["2026-04-10", "2026-05-10"] {
        tx(&conn, "STREAMING", date, -1150);
    }
    detect_recurring(&conn).unwrap();
    let (s, members) = series_for(&conn, "STREAMING").unwrap();
    assert_eq!(s.cadence_days, 30);
    assert_eq!(members, 5);
    let n: i64 = conn
        .query_row("SELECT count(*) FROM recurring_series", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1, "the price step must not split the merchant in two");
}

#[test]
fn irregular_merchant_is_not_a_series() {
    let conn = setup();
    for date in [
        "2026-01-01",
        "2026-01-03",
        "2026-01-20",
        "2026-02-01",
        "2026-05-17",
    ] {
        tx(&conn, "CORNER STORE", date, -1200);
    }
    // Income (positive amounts) never forms a series either.
    tx(&conn, "PAYROLL", "2026-01-31", 500_000);
    tx(&conn, "PAYROLL", "2026-03-15", 500_000);
    tx(&conn, "PAYROLL", "2026-08-02", 500_000);
    let found = detect_recurring(&conn).unwrap();
    assert!(found.is_empty(), "expected no series, got {found:?}");
}

#[test]
fn rerun_keeps_non_auto_status() {
    let conn = setup();
    for date in ["2026-01-15", "2026-02-15", "2026-03-15"] {
        tx(&conn, "HELPER APP", date, -990);
    }
    detect_recurring(&conn).unwrap();
    conn.execute(
        "UPDATE recurring_series SET status = 'confirmed' WHERE merchant = 'HELPER APP'",
        [],
    )
    .unwrap();
    // A later run sees one more occurrence and must not reset the status.
    tx(&conn, "HELPER APP", "2026-04-15", -990);
    detect_recurring(&conn).unwrap();
    let (s, members) = series_for(&conn, "HELPER APP").unwrap();
    assert_eq!(s.status, "confirmed");
    assert_eq!(s.last_seen, "2026-04-15");
    assert_eq!(members, 4);
}

const HEADER: &str = "Date,Date Processed,Description,Amount";

fn csv(rows: &[&str]) -> RawFile {
    let text = std::iter::once(HEADER)
        .chain(rows.iter().copied())
        .collect::<Vec<_>>()
        .join("\n");
    read_raw_file(text.as_bytes()).unwrap()
}

/// A database with one real account; imports create their own rows.
fn setup_import() -> (Connection, i64) {
    let conn = crate::open_in_memory().unwrap();
    let account = crate::create_account(&conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    (conn, account)
}

fn import(conn: &mut Connection, account: i64, file: &RawFile) {
    commit_import(
        conn,
        account,
        &Amex,
        file,
        "activity.csv",
        "2026-11-07T12:00:00",
        CommitOptions::default(),
    )
    .unwrap();
}

#[test]
fn ignored_series_stays_ignored_after_import() {
    let (mut conn, account) = setup_import();
    let file = csv(&[
        "05 Mar 2026,05 Mar 2026,NETFLIX.COM               VANCOUVER,12.99",
        "05 Feb 2026,05 Feb 2026,NETFLIX.COM               VANCOUVER,12.99",
        "05 Jan 2026,05 Jan 2026,NETFLIX.COM               VANCOUVER,12.99",
    ]);
    import(&mut conn, account, &file);
    // The import itself detected the series.
    let (s, members) = series_for(&conn, "NETFLIX.COM").unwrap();
    assert_eq!(s.status, "auto");
    assert_eq!(members, 3);
    conn.execute(
        "UPDATE recurring_series SET status = 'ignored' WHERE merchant = 'NETFLIX.COM'",
        [],
    )
    .unwrap();
    // A later import adds a fourth occurrence: detection re-runs, rebuilds
    // the members, and must leave the user's 'ignored' status alone.
    let file2 = csv(&["05 Apr 2026,05 Apr 2026,NETFLIX.COM               VANCOUVER,12.99"]);
    import(&mut conn, account, &file2);
    let (s, members) = series_for(&conn, "NETFLIX.COM").unwrap();
    assert_eq!(s.status, "ignored");
    assert_eq!(s.last_seen, "2026-04-05");
    assert_eq!(members, 4);
}

#[test]
fn rule_change_reruns_detection() {
    let conn = setup();
    for date in ["2026-01-20", "2026-02-20", "2026-03-20"] {
        tx(&conn, "GYM MEMBERSHIP", date, -3999);
    }
    // Nothing has run detection yet.
    let n: i64 = conn
        .query_row("SELECT count(*) FROM recurring_series", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
    // A rule write (add) re-runs detection inside its own transaction.
    let parent = create_parent(&conn, "Software", CategoryKind::Expense).unwrap();
    let child = create_child(&conn, parent, "Membership").unwrap();
    add_rule(&conn, "GYM MEMBERSHIP", false, child).unwrap();
    let (s, members) = series_for(&conn, "GYM MEMBERSHIP").unwrap();
    assert_eq!(s.status, "auto");
    assert_eq!(s.cadence_days, 30);
    assert_eq!(members, 3);
}

#[test]
fn lists_series_with_signals() {
    let conn = setup();
    // Exact 30-day gaps, 2026-01-05 through 2026-05-05.
    for day in [
        "2026-01-05",
        "2026-02-04",
        "2026-03-06",
        "2026-04-05",
        "2026-05-05",
    ] {
        tx(&conn, "NETFLIX.COM", day, -1299);
    }
    detect_recurring(&conn).unwrap();
    let rows = list_recurring(&conn, date(2026, 5, 20), false).unwrap();
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(r.merchant, "NETFLIX.COM");
    assert_eq!(r.cadence_days, 30);
    assert_eq!(r.last_amount_cents, -1299);
    assert_eq!(r.last_date, "2026-05-05");
    assert_eq!(r.next_expected, "2026-06-04");
    assert_eq!(r.yearly_cost_cents, -1299 * 365 / 30);
    assert!(!r.price_up);
    assert!(!r.stopped);
    assert_eq!(r.status, "auto");
}

#[test]
fn price_up_signal() {
    let conn = setup();
    let days = ["2026-01-10", "2026-02-09", "2026-03-11"];
    // +8 % on the last charge: flagged.
    for (day, amount) in days.iter().zip([-1000, -1000, -1080]) {
        tx(&conn, "ALPHA CO", day, amount);
    }
    // Exactly +5 % is not "more than" 5 %.
    for (day, amount) in days.iter().zip([-1000, -1000, -1050]) {
        tx(&conn, "BETA CO", day, amount);
    }
    // A price drop is never a price increase.
    for (day, amount) in days.iter().zip([-1200, -1200, -1100]) {
        tx(&conn, "GAMMA CO", day, amount);
    }
    detect_recurring(&conn).unwrap();
    let rows = list_recurring(&conn, date(2026, 3, 20), false).unwrap();
    let flags: Vec<(&str, bool)> = rows
        .iter()
        .map(|r| (r.merchant.as_str(), r.price_up))
        .collect();
    assert_eq!(
        flags,
        vec![("ALPHA CO", true), ("BETA CO", false), ("GAMMA CO", false)],
        "price_up only for a last charge more than 5 % above the previous"
    );
}

#[test]
fn stopped_signal() {
    let conn = setup();
    for day in [
        "2026-01-05",
        "2026-02-04",
        "2026-03-06",
        "2026-04-05",
        "2026-05-05",
    ] {
        tx(&conn, "MAGAZINE", day, -899);
    }
    detect_recurring(&conn).unwrap();
    // Last charge 2026-05-05, next expected 2026-06-04: exactly 1.5 monthly
    // cadences (45 days) past the last charge is not stopped yet, a day
    // later is.
    let rows = list_recurring(&conn, date(2026, 6, 19), false).unwrap();
    assert!(!rows[0].stopped, "1.5 cadences exactly is not stopped");
    let rows = list_recurring(&conn, date(2026, 6, 20), false).unwrap();
    assert!(rows[0].stopped, "more than 1.5 cadences is stopped");
}

#[test]
fn ignored_excluded_unless_requested() {
    let conn = setup();
    for day in ["2026-01-15", "2026-02-14", "2026-03-16"] {
        tx(&conn, "HELPER APP", day, -990);
    }
    detect_recurring(&conn).unwrap();
    conn.execute("UPDATE recurring_series SET status = 'ignored'", [])
        .unwrap();
    let rows = list_recurring(&conn, date(2026, 3, 20), false).unwrap();
    assert!(rows.is_empty(), "ignored series are hidden by default");
    let rows = list_recurring(&conn, date(2026, 3, 20), true).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, "ignored");
}
