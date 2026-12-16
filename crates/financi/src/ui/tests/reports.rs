//! Tests for the Reports page (024 AC3/AC4): the Monthly review tab —
//! the default month (the previous calendar month) and the biggest-
//! change category with its amount — and the Year in review tab: the
//! category grid's Δ vs last year and the CSV export through the save
//! dialog.

use super::*;

use crate::ui::widgets::{LIST_HEADING_HEIGHT, LIST_ROW_HEIGHT};

/// Seed for the Monthly review tests: Groceries ran -10 000 Apr–Sep
/// 2026 (trailing avg 10 000) and -50 000 in October (change +40 000);
/// flat Coffee (zero change) is never listed.
fn seed_monthly(conn: &financi_db::rusqlite::Connection) {
    let account = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 13)",
        [account],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let groceries =
        financi_db::categories::create_parent(conn, "Groceries", CategoryKind::Expense).unwrap();
    let coffee =
        financi_db::categories::create_parent(conn, "Coffee", CategoryKind::Expense).unwrap();
    // Direct inserts, categorized so the review groups them under
    // real categories (style: `tests/recurring.rs`).
    let mut line = 0i64;
    let mut insert = |date: &str, cents: i64, merchant: &str, category: i64| {
        line += 1;
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, processed_date, amount_cents,
                                       description_raw, merchant, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?5, ?6, ?7, ?7, ?8)",
            (
                account,
                import,
                line,
                format!("hash-{account}-{line}"),
                date,
                cents,
                merchant,
                category,
            ),
        )
        .unwrap();
    };
    // Groceries: -10 000 on the 5th, Apr–Sep 2026; -50 000 in Oct.
    for m in 4..=9 {
        insert(&format!("2026-{m:02}-05"), -10_000, "GROCER", groceries);
    }
    insert("2026-10-05", -50_000, "GROCER", groceries);
    // Coffee: flat -5 000 on the 6th, Apr–Oct 2026 (zero change).
    for m in 4..=10 {
        insert(&format!("2026-{m:02}-06"), -5_000, "CAFE", coffee);
    }
}

/// AC3: opening Reports shows the Monthly review of the last full month
/// (Oct 2026 under the pinned 2026-11-15 clock), and the biggest change
/// against the trailing 6-month average paints with its amount:
/// Groceries ran -10 000 Apr–Sep (avg 10 000) and -50 000 in October,
/// so its row carries a +40 000 change; flat Coffee (change 0) is not
/// listed at all.
#[gpui::test]
fn monthly_review_shows_biggest_changes(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_monthly);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the monthly review loads", |cx| {
        shell.read(cx).reports.read(cx).review.is_some()
    });
    settle(cx, handle);
    // Default month: the previous calendar month of the pinned today
    // (2026-11-15), i.e. Oct 2026.
    assert_eq!(
        cx.update(|cx| shell.read(cx).reports.read(cx).month.clone()),
        "2026-10",
        "the review opens on the last full month"
    );
    assert!(
        paints(cx, handle, "reports:monthly"),
        "the Monthly review tab body paints"
    );
    assert!(
        paints(cx, handle, "reports:month:2026-10"),
        "the month picker shows the default month"
    );
    assert!(
        paints(cx, handle, "reports:change:Groceries:40000"),
        "the biggest-change category paints with its change amount"
    );
    assert!(
        !paints(cx, handle, "reports:change:Coffee:0"),
        "a category with no change is not listed"
    );
}

/// 029 AC1: *Biggest changes* and *New merchants* share one row (same
/// top edge, changes on the left, no overlap) and *Largest expenses*
/// sits full width below both.
#[gpui::test]
fn monthly_cards_share_a_row(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_monthly);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the monthly review loads", |cx| {
        shell.read(cx).reports.read(cx).review.is_some()
    });
    settle(cx, handle);
    let changes = bounds(cx, handle, "reports:changes");
    let merchants = bounds(cx, handle, "reports:new-merchants");
    let expenses = bounds(cx, handle, "reports:expenses");
    assert!(
        (changes.origin.y - merchants.origin.y).abs() < px(0.5),
        "changes and new merchants share the same top edge: {changes:?} vs {merchants:?}"
    );
    assert!(
        changes.origin.x + changes.size.width <= merchants.origin.x,
        "changes sits left of new merchants: {:?}..{:?} vs {:?}",
        changes.origin.x,
        changes.origin.x + changes.size.width,
        merchants.origin.x,
    );
    assert!(
        expenses.origin.y >= changes.origin.y + changes.size.height
            && expenses.origin.y >= merchants.origin.y + merchants.size.height,
        "expenses starts below both row cards: {expenses:?} vs {changes:?} {merchants:?}"
    );
}

/// 028 AC1: the year stepper on the Monthly review picker moves the
/// reviewed month by ±12 keeping the month number — Oct 2026 → Oct 2027
/// → back — reloading the review each time, with the year label
/// following (`reports:monthly-year:<YYYY>`).
#[gpui::test]
fn monthly_year_stepper_moves_by_a_year(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_monthly);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the monthly review loads", |cx| {
        shell.read(cx).reports.read(cx).review.is_some()
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "reports:monthly-year:2026"),
        "the year stepper shows the reviewed year"
    );

    click(cx, handle, "reports:monthly-next-year");
    wait_until(cx, "the 2027 review loads", |cx| {
        let reports = shell.read(cx).reports.read(cx);
        reports.month == "2027-10" && reports.review.is_some()
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "reports:monthly-year:2027"),
        "next year keeps the month number and moves the year"
    );
    assert!(
        paints(cx, handle, "reports:month:2027-10"),
        "the picker row carries the new month"
    );

    click(cx, handle, "reports:monthly-prev-year");
    wait_until(cx, "the 2026 review reloads", |cx| {
        let reports = shell.read(cx).reports.read(cx);
        reports.month == "2026-10" && reports.review.is_some()
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "reports:monthly-year:2026"),
        "prev year returns to 2026-10"
    );
}

/// 028 AC2: the month buttons beside the year stepper — from the default
/// 2026-10, clicking `reports:month-chip:03` reviews March of the shown
/// year, and the picked chip reads selected (the `:active` suffix, the
/// codebase's selected-row convention) while October's chip stops.
#[gpui::test]
fn monthly_month_chip_picks_that_month(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_monthly);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the monthly review loads", |cx| {
        shell.read(cx).reports.read(cx).review.is_some()
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "reports:month-chip:03"),
        "the twelve month buttons paint beside the stepper"
    );
    assert!(
        paints(cx, handle, "reports:month-chip:10:active"),
        "the default month's chip reads selected"
    );

    click(cx, handle, "reports:month-chip:03");
    wait_until(cx, "the 2026-03 review loads", |cx| {
        let reports = shell.read(cx).reports.read(cx);
        reports.month == "2026-03" && reports.review.is_some()
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "reports:month:2026-03"),
        "the picker row carries the picked month"
    );
    assert!(
        paints(cx, handle, "reports:month-chip:03:active"),
        "the picked chip reads selected"
    );
    assert!(
        !paints(cx, handle, "reports:month-chip:10:active"),
        "the October chip stops reading selected"
    );
}

/// A scratch path beside a fresh per-test directory (the export files
/// land here, never in the repository; the Imports tests' pattern).
fn scratch_file(name: &str) -> PathBuf {
    let dir = temp_db_path()
        .parent()
        .expect("scratch db path has a parent")
        .to_path_buf();
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// Two years of spend rows for the Year tab: Groceries −30 000 in each
/// of Jan and Feb 2026 (year total 60 000) against −20 000 in June 2025
/// (Δ +40 000); Coffee −5 000 in Mar 2026 and nothing in 2025 (Δ 5 000).
fn seed_years(conn: &financi_db::rusqlite::Connection) {
    let account = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 4)",
        [account],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let groceries =
        financi_db::categories::create_parent(conn, "Groceries", CategoryKind::Expense).unwrap();
    let coffee =
        financi_db::categories::create_parent(conn, "Coffee", CategoryKind::Expense).unwrap();
    let mut line = 0i64;
    let mut insert = |date: &str, cents: i64, category: i64| {
        line += 1;
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, processed_date, amount_cents,
                                       description_raw, merchant, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?5, ?6, ?7, ?7, ?8)",
            (
                account,
                import,
                line,
                format!("hash-{account}-{line}"),
                date,
                cents,
                "SHOP",
                category,
            ),
        )
        .unwrap();
    };
    insert("2025-06-05", -20_000, groceries);
    insert("2026-01-05", -30_000, groceries);
    insert("2026-02-05", -30_000, groceries);
    insert("2026-03-05", -5_000, coffee);
}

/// AC3: the Year in review tab lists each category with its year total
/// and the Δ against last year — Groceries ran 60 000 in 2026 against
/// 20 000 in 2025, so its row carries +40 000.
#[gpui::test]
fn year_review_lists_categories_with_delta(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_years);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the year review loads", |cx| {
        shell.read(cx).reports.read(cx).year_review.is_some()
    });
    settle(cx, handle);
    assert_eq!(
        cx.update(|cx| shell.read(cx).reports.read(cx).year),
        2026,
        "the year picker opens on the pinable today's year"
    );
    click(cx, handle, "reports:tab:year");
    settle(cx, handle);
    assert!(
        paints(cx, handle, "reports:year"),
        "the Year in review tab body paints"
    );
    assert!(
        paints(cx, handle, "reports:year:2026"),
        "the year picker shows 2026"
    );
    assert!(
        paints(cx, handle, "reports:year-category:Groceries:40000"),
        "Groceries paints with its Δ vs last year"
    );
    assert!(
        paints(cx, handle, "reports:year-category:Coffee:5000"),
        "a category new this year carries its full total as Δ"
    );
}

/// AC2 (029 T2): the Year grid panel is only as tall as its rows — with
/// the two seeded categories the Top merchants card's top sits within
/// 24 px of the grid's bottom (the `gap_3` plus the panel border), and
/// the grid's rows still paint inside the sized panel.
#[gpui::test]
fn year_grid_fits_its_rows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_years);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the year review loads", |cx| {
        shell.read(cx).reports.read(cx).year_review.is_some()
    });
    click(cx, handle, "reports:tab:year");
    settle(cx, handle);
    let grid = bounds(cx, handle, "reports:year-grid");
    let merchants = bounds(cx, handle, "reports:year-merchants");
    assert!(
        merchants.origin.y <= grid.origin.y + grid.size.height + px(24.),
        "the merchants card hugs the grid's bottom: grid {grid:?}, merchants {merchants:?}"
    );
    // The grid is exactly the summary's rows plus the heading (the
    // panel's 2 px of border sit outside the DataList's own bounds),
    // not a stretched panel filling the viewport.
    let rows = cx.update(|cx| {
        shell
            .read(cx)
            .reports
            .read(cx)
            .year_review
            .clone()
            .expect("the year review loaded")
            .totals
            .summary
            .rows
            .len()
    });
    let fitted = px(LIST_HEADING_HEIGHT + rows as f32 * LIST_ROW_HEIGHT);
    assert!(
        grid.size.height <= fitted + px(1.),
        "the grid panel is only as tall as its rows: {grid:?} vs fitted {fitted:?}"
    );
    assert!(
        paints(cx, handle, "reports:year-category:Groceries:40000"),
        "the grid rows still paint in the fitted panel"
    );
    assert!(
        paints(cx, handle, "reports:year-category:Coffee:5000"),
        "the grid rows still paint in the fitted panel"
    );
}

/// AC4: the Export menu writes the year's CSV — one row per summary
/// row with every month column, the year Total and the Δ vs last year
/// in plain decimal units — through a save dialog, and the toast
/// carries the path.
#[gpui::test]
fn year_review_exports_csv(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_years);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "the year review loads", |cx| {
        shell.read(cx).reports.read(cx).year_review.is_some()
    });
    settle(cx, handle);
    click(cx, handle, "reports:tab:year");
    settle(cx, handle);
    let csv = scratch_file("year.csv");

    click(cx, handle, "reports:export");
    draw_frame(cx, handle);
    click(cx, handle, "reports:export-csv");
    assert!(
        cx.did_prompt_for_new_path(),
        "the Export menu opened the save dialog"
    );
    let dest = csv.clone();
    cx.simulate_new_path_selection(move |_| Some(dest));
    let expect = format!("Exported to {}", csv.display());
    wait_until(cx, "exported toast", |cx| {
        last_toast(&shell, cx) == Some((expect.clone(), false))
    });
    let written = std::fs::read_to_string(&csv).expect("the CSV was written");
    assert_eq!(
        written.lines().next().unwrap(),
        "Category,2026-01,2026-02,2026-03,2026-04,2026-05,2026-06,2026-07,2026-08,2026-09,\
         2026-10,2026-11,2026-12,Total,Δ vs 2025",
        "the category × month + totals header"
    );
    assert!(
        written.contains(
            "Groceries,300.00,300.00,0.00,0.00,0.00,0.00,0.00,0.00,0.00,0.00,0.00,0.00,\
             600.00,400.00"
        ),
        "Groceries' grid row with its total and Δ:\n{written}"
    );
}

/// 027 AC1/AC2: the tab bar paints at its natural height on both tabs —
/// each tab's bounds lie fully inside the `reports:tabs` wrapper — and
/// the Year body lays out as a flex column so the grid panel's bottom
/// stays inside the viewport.
#[gpui::test]
fn reports_tabs_paint_unclipped(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_years);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Reports, cx)));
    wait_until(cx, "both reviews load", |cx| {
        let reports = shell.read(cx).reports.read(cx);
        reports.review.is_some() && reports.year_review.is_some()
    });
    settle(cx, handle);

    // AC1 on the current tab: every tab lies fully inside the wrapper
    // and the wrapper is at least as tall as the tabs themselves.
    let tabs_unclipped = |cx: &mut TestAppContext| {
        let wrap = bounds(cx, handle, "reports:tabs");
        for sel in ["reports:tab:monthly", "reports:tab:year"] {
            let tab = bounds(cx, handle, sel);
            assert!(
                tab.origin.y >= wrap.origin.y - px(0.5),
                "{sel} starts inside the tabs wrapper: tab top {} vs wrapper top {}",
                tab.origin.y,
                wrap.origin.y,
            );
            assert!(
                tab.origin.y + tab.size.height <= wrap.origin.y + wrap.size.height + px(0.5),
                "{sel} ends inside the tabs wrapper: tab bottom {} vs wrapper bottom {}",
                tab.origin.y + tab.size.height,
                wrap.origin.y + wrap.size.height,
            );
            assert!(
                wrap.size.height >= tab.size.height - px(0.5),
                "the tabs wrapper is at least as tall as {sel}: wrapper {} vs tab {}",
                wrap.size.height,
                tab.size.height,
            );
        }
    };
    tabs_unclipped(cx);

    // AC1 again on the Year tab, plus AC2: nothing hangs past the body.
    click(cx, handle, "reports:tab:year");
    settle(cx, handle);
    tabs_unclipped(cx);
    let body = bounds(cx, handle, "reports:year");
    let grid = bounds(cx, handle, "reports:year-grid");
    assert!(
        grid.origin.y + grid.size.height <= body.origin.y + body.size.height + px(0.5),
        "the grid panel stays inside the Year body: grid bottom {} vs body bottom {}",
        grid.origin.y + grid.size.height,
        body.origin.y + body.size.height,
    );
}
