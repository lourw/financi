//! The Forecast panel (026 T2, AC2): the next three months as stacked
//! bars (bills | variable spend) with an income marker and the
//! projected net under each month, and the list of bills due in the
//! next 30 days. The panel loads `financi_db::forecast::forecast`
//! through the dashboard's one load, so the tests seed a chequing
//! account with variable spend and three recurring series — monthly
//! PAYROLL (next 2026-11-19), monthly RENT (next 2026-11-24, nine
//! days out from the pinned today) and a 60-day INTERNET series whose
//! next charge (2026-12-30) lands inside the bars but outside the
//! 30-day bills list.

use super::*;

fn seed_forecast(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "simplii", "Chequing", AccountKind::Chequing).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'simplii', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let mut line = 0i64;
    let mut txn = |merchant: &str, date: &str, cents: i64| -> i64 {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents,
                                       description_raw, merchant)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?7)",
            (
                acct,
                import,
                line,
                format!("hash-{line}"),
                date,
                cents,
                merchant,
            ),
        )
        .unwrap();
        line += 1;
        conn.last_insert_rowid()
    };
    // Variable spend: one $42 coffee in each of the six months before
    // the pinned today's month would need — Aug, Sep and Oct give the
    // median a non-zero sample without touching a series.
    for date in ["2026-08-10", "2026-09-10", "2026-10-10"] {
        txn("COFFEE SHOP", date, -4200);
    }
    let mut series = |merchant: &str, cadence_days: i64, cents: i64, first: &str, last: &str| {
        let member = txn(merchant, last, cents);
        conn.execute(
            "INSERT INTO recurring_series (merchant, cadence_days, amount_cents,
                                           first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (merchant, cadence_days, cents, first, last),
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recurring_members (series_id, transaction_id) VALUES (?1, ?2)",
            (conn.last_insert_rowid(), member),
        )
        .unwrap();
    };
    series("PAYROLL", 30, 320_000, "2026-09-20", "2026-10-20");
    series("RENT", 30, -145_000, "2026-09-25", "2026-10-25");
    series("INTERNET", 60, -5_000, "2026-08-31", "2026-10-31");
}

/// AC2: the panel paints one stacked bar, income marker and net line
/// per projected month — three of each — and the state carries the
/// three months from the pinned today forward.
#[gpui::test]
fn forecast_panel_shows_three_months(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_forecast);
    wait_until(cx, "the forecast landed on the state", |cx| {
        dash(cx, &shell).read(cx).forecast.len() == 3
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "panel:forecast"),
        "the Forecast panel is in the default dock"
    );
    assert!(
        paints(cx, handle, "forecast:chart"),
        "the forecast chart paints"
    );
    for ix in 0..3 {
        assert!(
            paints(cx, handle, format!("forecast:bar:{ix}")),
            "month {ix} paints its stacked bar"
        );
        assert!(
            paints(cx, handle, format!("forecast:income:{ix}")),
            "month {ix} paints its income marker"
        );
        assert!(
            paints(cx, handle, format!("forecast:net:{ix}")),
            "month {ix} paints its projected net"
        );
    }
    let months: Vec<String> = cx.update(|cx| {
        dash(cx, &shell)
            .read(cx)
            .forecast
            .iter()
            .map(|m| m.month.clone())
            .collect()
    });
    assert_eq!(months, ["2026-11", "2026-12", "2027-01"]);
    let first = cx.update(|cx| dash(cx, &shell).read(cx).forecast[0].clone());
    assert_eq!(first.recurring_income_cents, 320_000);
    // One rent (−145 000) and the variable-spend median (Aug–Oct,
    // −4 200) against one payroll: net is exactly their sum.
    assert_eq!(first.variable_spend_cents, -4_200);
    assert_eq!(first.net_cents, 320_000 - 145_000 - 4_200);
}

/// AC2: the bills list holds the occurrences due within 30 days of
/// today — the rent on the 24th — and not the 60-day series whose
/// next charge is further out.
#[gpui::test]
fn upcoming_bills_listed(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_forecast);
    wait_until(cx, "the forecast landed on the state", |cx| {
        dash(cx, &shell).read(cx).forecast.len() == 3
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "forecast:bills"),
        "the upcoming-bills list paints"
    );
    assert!(
        paints(cx, handle, "forecast:bill:0"),
        "the rent due 2026-11-24 is listed"
    );
    assert!(
        !paints(cx, handle, "forecast:bill:1"),
        "only bills due in the next 30 days are listed"
    );
}
