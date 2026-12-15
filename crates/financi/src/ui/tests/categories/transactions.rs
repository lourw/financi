//! The detail panel's Transactions region (21 T6): selecting a category
//! lists its non-hidden rows and its children's, under the Rules section.

use crate::ui::{catalog::Domains, page::PageEvent};

use super::*;

/// Seed for the detail's Transactions region: one account, parent
/// "Drinks" with child "First", and four rows — one on the parent, one
/// on the child, one *hidden* on the child, and one on an unrelated
/// category. Returns
/// `(parent, child, parent_row, child_row, hidden_row, outside_row)`.
fn seed_detail_fixture(conn: &financi_db::rusqlite::Connection) -> (i64, i64, i64, i64, i64, i64) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let parent =
        financi_db::categories::create_parent(conn, "Drinks", CategoryKind::Expense).unwrap();
    let child = financi_db::categories::create_child(conn, parent, "First").unwrap();
    let other = financi_db::categories::create_parent(conn, "Home", CategoryKind::Expense).unwrap();
    let mut ids = Vec::new();
    // (category, posted_date, amount_cents, hidden): the dates differ so
    // the newest-first order is observable in the mirror.
    for (n, (cat, date, amount, hidden)) in [
        (parent, "2026-11-01", -1_000i64, 0),
        (child, "2026-11-02", -2_000, 0),
        (child, "2026-11-03", -3_000, 1),
        (other, "2026-11-04", -4_000, 0),
    ]
    .into_iter()
    .enumerate()
    {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents, description_raw,
                                       category_id, hidden)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?8, ?9)",
            (
                acct,
                import,
                n as i64,
                format!("cat-txns-hash-{n}"),
                date,
                amount,
                format!("MERCHANT {n} COFFEE"),
                cat,
                hidden,
            ),
        )
        .unwrap();
        ids.push(conn.last_insert_rowid());
    }
    assert_eq!(ids.len(), 4);
    (parent, child, ids[0], ids[1], ids[2], ids[3])
}

/// 21 T6: selecting a parent lists the non-hidden rows of the parent and
/// its child (Date, Merchant, Account, Amount) under Rules; the hidden
/// row and another category's row never appear. Selecting the child
/// leaves only the child's own row.
#[gpui::test]
fn categories_detail_lists_transactions(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0, 0, 0, 0);
    let (handle, shell) = open_shell(cx, |c| ids = seed_detail_fixture(c));
    let (parent, child, parent_row, child_row, hidden_row, outside_row) = ids;
    wait_until(cx, "the tree loads", |cx| {
        shell
            .read(cx)
            .categories
            .iter()
            .any(|p| p.id == parent && p.children.iter().any(|c| c.id == child))
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));

    // The parent's rows: its own plus the child's, hidden excluded.
    select_parent(cx, handle, &shell, "Drinks");
    wait_until(cx, "the parent's transactions", |cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .cat_txns
            .iter()
            .any(|r| r.id == parent_row)
    });
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "cat:txns-section"),
        "the Transactions region paints under the rules"
    );
    assert!(
        paints(cx, handle, "label:Transactions"),
        "the region carries its title"
    );
    assert!(paints(cx, handle, format!("cat:txn-row:{parent_row}")));
    assert!(paints(cx, handle, format!("cat:txn-row:{child_row}")));
    assert!(
        !paints(cx, handle, format!("cat:txn-row:{hidden_row}")),
        "the hidden row never appears"
    );
    assert!(
        !paints(cx, handle, format!("cat:txn-row:{outside_row}")),
        "another category's row never appears"
    );
    // The rows carry Date, Merchant, Account and Amount, newest first.
    let rows = cx.update(|cx| shell.read(cx).categories_view.read(cx).cat_txns.clone());
    assert_eq!(rows.len(), 2, "the parent's own row plus the child's");
    assert_eq!(rows[0].id, child_row, "newest first");
    assert_eq!(rows[0].posted_date, "2026-11-02");
    assert_eq!(rows[0].account, "American Express · Cobalt");
    assert_eq!(rows[0].amount_cents, -2_000);
    assert_eq!(
        financi_core::parse::merchant(&rows[0].description),
        "MERCHANT 1 COFFEE",
        "the Merchant column has a name to show"
    );
    assert_eq!(rows[1].id, parent_row);

    // The child: only its own row remains.
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| s.select_category(child, window, cx));
    });
    wait_until(cx, "the child's transactions", |cx| {
        let view = shell.read(cx).categories_view.read(cx);
        view.selected_category == Some(child) && view.cat_txns.len() == 1
    });
    draw_frame(cx, handle);
    let ids = cx.update(|cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .cat_txns
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(ids, vec![child_row], "the child lists only its own row");
    assert!(paints(cx, handle, format!("cat:txn-row:{child_row}")));
    assert!(!paints(cx, handle, format!("cat:txn-row:{parent_row}")));
    assert!(!paints(cx, handle, format!("cat:txn-row:{hidden_row}")));
}

/// 21 T6 fix: the region tracks data changes, not just the selection.
/// The finding's round-trip: select the parent, leave to the dashboard,
/// hide one listed row (the dashboard's hide write: flag in the DB, then
/// `Changed(TX)`), come back — the hidden row drops out of the region on
/// the return's refresh, without re-selecting the category.
#[gpui::test]
fn categories_detail_transactions_refresh_after_a_hide(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0, 0, 0, 0);
    let (handle, shell) = open_shell(cx, |c| ids = seed_detail_fixture(c));
    let (parent, _child, parent_row, child_row, _hidden_row, _outside_row) = ids;
    wait_until(cx, "the tree loads", |cx| {
        shell
            .read(cx)
            .categories
            .iter()
            .any(|p| p.id == parent && p.children.iter().any(|c| c.id == _child))
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    select_parent(cx, handle, &shell, "Drinks");
    wait_until(cx, "the parent's transactions", |cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .cat_txns
            .iter()
            .any(|r| r.id == child_row)
    });

    // Leave the page, then land the dashboard's hide of one listed row
    // exactly as the dashboard does: the write, then `Changed(TX)` on a
    // page entity the shell listens to.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    let db = cx.update(|cx| shell.read(cx).db.clone());
    block_on(db.call(move |c| {
        c.execute(
            "UPDATE transactions SET hidden = 1 WHERE id = ?1",
            [child_row],
        )
        .map(|_| ())
    }))
    .expect("the hide job ran")
    .expect("the row can be hidden");
    with_window(cx, handle, |_window, cx| {
        dash(cx, &shell).update(cx, |_d, cx| cx.emit(PageEvent::Changed(Domains::TX)));
    });
    wait_idle(cx, &shell);

    // Back on Categories the region reloaded with the refresh: the hidden
    // row is gone, the parent's own row stays.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    wait_until(cx, "the hidden row drops out of the region", |cx| {
        let rows = shell.read(cx).categories_view.read(cx).cat_txns.clone();
        !rows.iter().any(|r| r.id == child_row) && rows.iter().any(|r| r.id == parent_row)
    });
    draw_frame(cx, handle);
    assert!(paints(cx, handle, format!("cat:txn-row:{parent_row}")));
    assert!(
        !paints(cx, handle, format!("cat:txn-row:{child_row}")),
        "the row hidden while the page was away is no longer listed"
    );
}

/// 21 T6: a category with no transactions omits the region entirely —
/// the Rules section fills the detail as before.
#[gpui::test]
fn categories_detail_omits_the_transactions_region_when_empty(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        financi_db::categories::create_parent(c, "Drinks", CategoryKind::Expense).unwrap();
    });
    wait_until(cx, "the tree loads", |cx| {
        shell.read(cx).categories.iter().any(|p| p.name == "Drinks")
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    select_parent(cx, handle, &shell, "Drinks");
    wait_idle(cx, &shell);
    draw_frame(cx, handle);
    assert!(
        !paints(cx, handle, "cat:txns-section"),
        "an empty list omits the region, no empty-state row"
    );
}

/// 30 T2: with the Transactions region shown, the Rules section gets the
/// larger share of the detail panel: its height is at least 1.4 × the
/// Transactions section's height.
#[gpui::test]
fn the_rules_section_outweighs_the_transactions_section(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0, 0, 0, 0);
    let (handle, shell) = open_shell(cx, |c| ids = seed_detail_fixture(c));
    let (parent, child, _parent_row, child_row, _hidden_row, _outside_row) = ids;
    wait_until(cx, "the tree loads", |cx| {
        shell
            .read(cx)
            .categories
            .iter()
            .any(|p| p.id == parent && p.children.iter().any(|c| c.id == child))
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    select_parent(cx, handle, &shell, "Drinks");
    wait_until(cx, "the parent's transactions", |cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .cat_txns
            .iter()
            .any(|r| r.id == child_row)
    });
    draw_frame(cx, handle);
    let rules = bounds(cx, handle, "cat:rules-section");
    let txns = bounds(cx, handle, "cat:txns-section");
    let (rules_h, txns_h) = (f32::from(rules.size.height), f32::from(txns.size.height));
    assert!(
        rules_h >= txns_h * 1.4,
        "Rules takes the larger share: rules {rules_h:?} vs txns {txns_h:?}"
    );
}
