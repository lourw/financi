//! Tests for `ui/recurring.rs` (v1.3): the Recurring page — the series
//! `DataList` with the yearly total in the header summary (AC5), the
//! *price up* / *stopped* tags, the optimistic *Ignore* action whose
//! status survives a re-detection (AC6), *Confirm* tagging its row in
//! place (AC2), and the click-to-expand member charges under the
//! list (AC7).

use super::*;

fn insert_txn(
    conn: &financi_db::rusqlite::Connection,
    account: i64,
    import: i64,
    line: i64,
    date: &str,
    cents: i64,
    merchant: &str,
) -> i64 {
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                   row_hash, posted_date, processed_date, amount_cents,
                                   description_raw, merchant)
         VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?5, ?6, ?7, ?7)",
        (
            account,
            import,
            line,
            format!("hash-{account}-{line}"),
            date,
            cents,
            merchant,
        ),
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// A seeded scenario for one test (direct inserts, style:
/// `tests/flags.rs`): one Amex account, one import, and the series named
/// by `kinds`. `today` is pinned to [`PINNED_TODAY`] (2026-11-15) by
/// `open_shell`.
#[derive(Default)]
struct Seeds {
    /// `STREAMLINE` monthly: 4 charges of -1500 on the 25th Jul–Oct 2026.
    monthly: i64,
    /// `GROUPOUF` yearly: 3 charges of -12000, Feb 10th 2024–2026.
    yearly: i64,
    /// `PRICESTEP` monthly with a price rise: -5000, -5000, -5600.
    price_up: i64,
    /// `PARKED` weekly, last charge 2026-09-15 (>1.5 cadences ago).
    stopped: i64,
    /// The `STREAMLINE` member transaction ids, oldest first.
    monthly_charges: Vec<i64>,
}

/// One Amex account + import + the series requested via `kinds` (a
/// subset of `"monthly"`, `"yearly"`, `"price-up"`, `"stopped"`).
fn seed_recurring(conn: &financi_db::rusqlite::Connection, kinds: &[&str]) -> Seeds {
    let account = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 10)",
        [account],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let mut line = 0;
    let mut next = || {
        line += 1;
        line
    };
    let mut series = |merchant: &str, cadence: i64, dates: &[&str], amounts: &[i64]| -> i64 {
        let ids: Vec<i64> = dates
            .iter()
            .zip(amounts)
            .map(|(d, a)| {
                let l = next();
                insert_txn(conn, account, import, l, d, *a, merchant)
            })
            .collect();
        conn.execute(
            "INSERT INTO recurring_series (merchant, cadence_days, amount_cents,
                                           first_seen, last_seen, status)
             VALUES (?1, ?2, ?3, ?4, ?5, 'auto')",
            (
                merchant,
                cadence,
                amounts[amounts.len() - 1],
                dates[0],
                dates[dates.len() - 1],
            ),
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        for t in ids {
            conn.execute(
                "INSERT INTO recurring_members (series_id, transaction_id) VALUES (?1, ?2)",
                (id, t),
            )
            .unwrap();
        }
        id
    };
    let mut s = Seeds::default();
    for kind in kinds {
        match *kind {
            "monthly" => {
                s.monthly = series(
                    "STREAMLINE",
                    30,
                    &["2026-07-25", "2026-08-25", "2026-09-25", "2026-10-25"],
                    &[-1_500, -1_500, -1_500, -1_500],
                );
                // Member ids for the AC7 test: re-read them in order.
                s.monthly_charges = conn
                    .prepare(
                        "SELECT transaction_id FROM recurring_members
                          WHERE series_id = ?1 ORDER BY transaction_id",
                    )
                    .unwrap()
                    .query_map([s.monthly], |r| r.get(0))
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap();
            }
            "yearly" => {
                s.yearly = series(
                    "GROUPOUF",
                    365,
                    &["2024-02-10", "2025-02-10", "2026-02-10"],
                    &[-12_000, -12_000, -12_000],
                );
            }
            "price-up" => {
                s.price_up = series(
                    "PRICESTEP",
                    30,
                    &["2026-08-01", "2026-09-01", "2026-10-01"],
                    &[-5_000, -5_000, -5_600],
                );
            }
            "stopped" => {
                s.stopped = series(
                    "PARKED",
                    7,
                    &["2026-09-01", "2026-09-08", "2026-09-15"],
                    &[-2_000, -2_000, -2_000],
                );
            }
            other => unreachable!("unknown seed kind {other}"),
        }
    }
    s
}

/// Open the shell seeded with `kinds` and switch to the Recurring page,
/// waiting for the page to apply the snapshot.
fn open_recurring(
    cx: &mut TestAppContext,
    kinds: &[&str],
) -> (Seeds, AnyWindowHandle, Entity<Shell>) {
    let mut seeds = Seeds::default();
    let kinds = kinds.to_vec();
    let (handle, shell) = open_shell(cx, |conn| seeds = seed_recurring(conn, &kinds));
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Recurring, cx)));
    let want = kinds.len();
    wait_until(cx, "the recurring page applies", |cx| {
        shell.read(cx).recurring.read(cx).series.len() == want
    });
    settle(cx, handle);
    (seeds, handle, shell)
}

/// AC5: the page lists the seeded series and the `PageHeader` summary
/// reads "<n> subscriptions · <Σ yearly cost> a year" — monthly $15.00
/// (-$182.50/yr) plus yearly $120.00 (-$120.00/yr) is -$302.50.
#[gpui::test]
fn rows_and_total_match(cx: &mut TestAppContext) {
    let (s, handle, shell) = open_recurring(cx, &["monthly", "yearly"]);
    assert!(paints(cx, handle, "recurring:list"), "the list paints");
    assert!(
        !paints(cx, handle, "recurring:empty"),
        "series exist, so the empty state is gone"
    );
    assert!(
        paints(cx, handle, format!("recurring:row:{}", s.monthly)),
        "the monthly series is listed"
    );
    assert!(
        paints(cx, handle, format!("recurring:row:{}", s.yearly)),
        "the yearly series is listed"
    );
    // Cadence labels: 30 → Monthly, 365 → Yearly.
    assert!(
        paints(
            cx,
            handle,
            format!("recurring:cadence:{}:Monthly", s.monthly)
        ),
        "cadence 30 renders Monthly"
    );
    assert!(
        paints(cx, handle, format!("recurring:cadence:{}:Yearly", s.yearly)),
        "cadence 365 renders Yearly"
    );
    // The header summary: count and the summed yearly cost (AC4 math:
    // -1500 · 365/30 + -12000 = -30250).
    let total = cx.update(|cx| {
        shell
            .read(cx)
            .recurring
            .read(cx)
            .series
            .iter()
            .map(|r| r.yearly_cost_cents)
            .sum::<i64>()
    });
    assert_eq!(total, -30_250);
    assert!(
        paints(
            cx,
            handle,
            "recurring:summary:2 subscriptions · -$302.50 a year"
        ),
        "the header summary counts the series and sums the yearly cost"
    );
}

/// AC4/AC5: the trailing tags — *price up* on the series whose last
/// charge rose more than 5 %, *stopped* on the one whose last charge is
/// more than 1.5 cadences before the pinned today; none on the rest.
#[gpui::test]
fn tags_show(cx: &mut TestAppContext) {
    let (s, handle, _shell) = open_recurring(cx, &["monthly", "price-up", "stopped"]);
    assert!(
        paints(cx, handle, format!("recurring:tag:price-up:{}", s.price_up)),
        "the price-stepped series carries the price-up tag"
    );
    assert!(
        paints(cx, handle, format!("recurring:tag:stopped:{}", s.stopped)),
        "the long-silent weekly carries the stopped tag"
    );
    assert!(
        !paints(cx, handle, format!("recurring:tag:price-up:{}", s.monthly)),
        "the flat monthly has no price-up tag"
    );
    assert!(
        !paints(cx, handle, format!("recurring:tag:stopped:{}", s.monthly)),
        "the current monthly has no stopped tag"
    );
}

/// AC6: *Ignore* removes the row optimistically and writes `ignored`;
/// running `detect_recurring` again keeps the status `ignored` and the
/// series out of the page's list across a reload.
#[gpui::test]
fn ignore_hides_and_survives_rerun(cx: &mut TestAppContext) {
    let (s, handle, shell) = open_recurring(cx, &["monthly", "yearly"]);
    // Row actions are hover-revealed (ui-conventions *Lists*).
    let mut window = VisualTestContext::from_window(handle, cx);
    let row = bounds(cx, handle, format!("recurring:row:{}", s.monthly));
    window.simulate_mouse_move(row.center(), None, Modifiers::default());
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(paints(
        cx,
        handle,
        format!("recurring:ignore:{}", s.monthly)
    ));
    click(cx, handle, format!("recurring:ignore:{}", s.monthly));
    // Optimistic: the row left the page's own list in the click's frame.
    assert!(
        !cx.update(|cx| shell
            .read(cx)
            .recurring
            .read(cx)
            .series
            .iter()
            .any(|r| r.id == s.monthly)),
        "the ignored row is gone in the click's frame"
    );
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        !paints(cx, handle, format!("recurring:row:{}", s.monthly)),
        "the ignored series is hidden"
    );
    // Re-detect over the same rows: the merchant is found again, but the
    // user status survives and the series stays out of the list.
    let db = cx.update(|cx| shell.update(cx, |sh, _| sh.db.clone()));
    block_on(db.call(|c| financi_db::detect_recurring(c)))
        .unwrap()
        .unwrap();
    let status = block_on(db.call(|c| {
        c.query_row(
            "SELECT status FROM recurring_series WHERE merchant = 'STREAMLINE'",
            [],
            |r| r.get::<_, String>(0),
        )
    }))
    .unwrap()
    .unwrap();
    assert_eq!(status, "ignored", "re-detection keeps the ignored status");
    let listed = block_on(db.call(|c| {
        financi_db::list_recurring(c, PINNED_TODAY, false)
            .map(|rows| rows.into_iter().map(|r| r.id).collect::<Vec<_>>())
    }))
    .unwrap()
    .unwrap();
    assert!(
        !listed.contains(&s.monthly),
        "list_recurring excludes the ignored series"
    );
    // A reload keeps the page's list free of it too.
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |sh, cx| sh.refresh(window, cx));
    });
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        !paints(cx, handle, format!("recurring:row:{}", s.monthly)),
        "the ignored series stays out of the list after re-detection"
    );
    assert!(
        paints(cx, handle, format!("recurring:row:{}", s.yearly)),
        "the other series is untouched"
    );
}

/// AC2: *Confirm* keeps the row in place (it never leaves the list),
/// tags it with a muted *confirmed* after the merchant and drops its
/// *Confirm* button — and a series loaded with `status == "confirmed"`
/// (the reload from the database) shows the same tag.
#[gpui::test]
fn confirm_tags_the_row_in_place(cx: &mut TestAppContext) {
    let (s, handle, shell) = open_recurring(cx, &["monthly", "yearly"]);
    // Row actions are hover-revealed (ui-conventions *Lists*).
    let mut window = VisualTestContext::from_window(handle, cx);
    let row = bounds(cx, handle, format!("recurring:row:{}", s.monthly));
    window.simulate_mouse_move(row.center(), None, Modifiers::default());
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(paints(
        cx,
        handle,
        format!("recurring:confirm:{}", s.monthly)
    ));
    click(cx, handle, format!("recurring:confirm:{}", s.monthly));
    // The row never leaves the page's list, not even for a frame: it is
    // still there in the click's frame, optimistically confirmed.
    assert!(
        cx.update(|cx| shell
            .read(cx)
            .recurring
            .read(cx)
            .series
            .iter()
            .any(|r| r.id == s.monthly && r.status == "confirmed")),
        "the confirmed row stays in place in the click's frame"
    );
    settle(cx, handle);
    assert!(
        paints(cx, handle, format!("recurring:row:{}", s.monthly)),
        "the confirmed series keeps its row"
    );
    assert!(
        paints(cx, handle, format!("recurring:tag:confirmed:{}", s.monthly)),
        "the confirmed row carries the tag"
    );
    assert!(
        !paints(cx, handle, format!("recurring:confirm:{}", s.monthly)),
        "the confirmed row no longer offers *Confirm*"
    );
    // The write landed: after the reload the page's rows come from the
    // snapshot, and the loaded `confirmed` status paints the same tag.
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        paints(cx, handle, format!("recurring:row:{}", s.monthly)),
        "the row survives the reload"
    );
    assert!(
        paints(cx, handle, format!("recurring:tag:confirmed:{}", s.monthly)),
        "the loaded confirmed series shows the tag"
    );
    assert!(
        !paints(cx, handle, format!("recurring:confirm:{}", s.monthly)),
        "the loaded confirmed row hides *Confirm* too"
    );
}

/// AC7: clicking a series row lists its member charges (date, merchant,
/// amount) under the list; clicking the row again closes the panel.
#[gpui::test]
fn click_lists_charges(cx: &mut TestAppContext) {
    let (s, handle, shell) = open_recurring(cx, &["monthly", "yearly"]);
    assert!(
        !paints(cx, handle, "recurring:charges"),
        "no charges panel before the click"
    );
    click(cx, handle, format!("recurring:row:{}", s.monthly));
    wait_until(cx, "the charges load", |cx| {
        shell.read(cx).recurring.read(cx).charges.len() == 4
    });
    settle(cx, handle);
    assert!(paints(cx, handle, "recurring:charges"), "the panel paints");
    assert!(paints(cx, handle, "recurring:charges-list"));
    for id in &s.monthly_charges {
        assert!(
            paints(cx, handle, format!("recurring:charge:{id}")),
            "member charge {id} is listed"
        );
    }
    // Click again closes it (the `toggle_rule_focus` shape).
    click(cx, handle, format!("recurring:row:{}", s.monthly));
    wait_until(cx, "the charges panel closes", |cx| {
        shell.read(cx).recurring.read(cx).focused.is_none()
    });
    settle(cx, handle);
    assert!(
        !paints(cx, handle, "recurring:charges"),
        "the second click closes the panel"
    );
}

/// 033 AC1: the empty state explains how series get detected — the
/// "No subscriptions yet." line plus the muted help line — and shows
/// no list hint.
#[gpui::test]
fn empty_state_explains_detection(cx: &mut TestAppContext) {
    let (_s, handle, _shell) = open_recurring(cx, &[]);
    assert!(
        paints(cx, handle, "recurring:empty"),
        "the empty state paints"
    );
    assert!(
        paints(cx, handle, "recurring:empty-help"),
        "the empty state explains detection"
    );
    assert!(
        !paints(cx, handle, "recurring:hint"),
        "no list hint while the list is empty"
    );
}

/// 033 AC1: with series listed, the muted hint line paints above the
/// list and the empty state is gone.
#[gpui::test]
fn list_shows_the_hint(cx: &mut TestAppContext) {
    let (_s, handle, _shell) = open_recurring(cx, &["monthly"]);
    assert!(paints(cx, handle, "recurring:list"), "the list paints");
    assert!(
        paints(cx, handle, "recurring:hint"),
        "the hint line above the list paints"
    );
    assert!(
        !paints(cx, handle, "recurring:empty"),
        "series exist, so the empty state is gone"
    );
}
