//! Tests for `ui/transfers.rs` (3.62 split from `ui_tests.rs`).

use super::dashboard::dash;
use super::*;
/// A minimal import row. The parser id must be a real one: unpairing rewrites
/// the account's master CSV, which resolves the parser of the account's
/// earliest import.
fn seed_import(conn: &financi_db::rusqlite::Connection, account: i64) -> i64 {
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [account],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Chequing → savings tie: one debit on Alpha could pair with either of two
/// equal credits on Beta, so the engine opens exactly one review (on the
/// debit) and pairs nothing. Returns `(debit, credit_a, credit_b)`.
pub(super) fn seed_transfer_tie(conn: &financi_db::rusqlite::Connection) -> (i64, i64, i64) {
    let alpha = create_account(conn, "simplii", "Alpha Chequing", AccountKind::Chequing).unwrap();
    let beta = create_account(conn, "simplii", "Beta Savings", AccountKind::Savings).unwrap();
    let ai = seed_import(conn, alpha);
    let bi = seed_import(conn, beta);
    let debit = seed_txn(
        conn,
        ai,
        alpha,
        0,
        "2026-11-05",
        -50_000,
        "INTERAC TRANSFER SEND",
    );
    let credit_a = seed_txn(
        conn,
        bi,
        beta,
        0,
        "2026-11-05",
        50_000,
        "INTERAC TRANSFER RECEIVE",
    );
    let credit_b = seed_txn(
        conn,
        bi,
        beta,
        1,
        "2026-11-06",
        50_000,
        "INTERAC TRANSFER RECEIVE",
    );
    financi_db::run_transfer_pairing(conn).unwrap();
    (debit, credit_a, credit_b)
}

/// Two accounts, one clean mutual transfer, paired by the engine at seed
/// time. Returns `(outgoing, incoming)`.
fn seed_paired_transfer(conn: &financi_db::rusqlite::Connection) -> (i64, i64) {
    let alpha = create_account(conn, "simplii", "Alpha Chequing", AccountKind::Chequing).unwrap();
    let beta = create_account(conn, "simplii", "Beta Savings", AccountKind::Savings).unwrap();
    let ai = seed_import(conn, alpha);
    let bi = seed_import(conn, beta);
    let out = seed_txn(
        conn,
        ai,
        alpha,
        0,
        "2026-11-05",
        -75_000,
        "INTERAC TRANSFER OUT",
    );
    let incoming = seed_txn(
        conn,
        bi,
        beta,
        0,
        "2026-11-06",
        75_000,
        "INTERAC TRANSFER IN",
    );
    financi_db::run_transfer_pairing(conn).unwrap();
    (out, incoming)
}

/// 3.26: `n` independent ties — each debit has two equal credits, so the
/// engine opens one review per tie and the review list overflows.
/// 015 T1: `pub(super)` so `perf.rs` seeds its scale fixture with it.
pub(super) fn seed_transfer_ties(conn: &financi_db::rusqlite::Connection, n: usize) {
    let alpha = create_account(conn, "simplii", "Alpha Chequing", AccountKind::Chequing).unwrap();
    let beta = create_account(conn, "simplii", "Beta Savings", AccountKind::Savings).unwrap();
    let ai = seed_import(conn, alpha);
    let bi = seed_import(conn, beta);
    for i in 0..n {
        let amount = ((i + 1) * 10_000) as i64;
        seed_txn(
            conn,
            ai,
            alpha,
            i as i64,
            "2026-11-05",
            -amount,
            "INTERAC TRANSFER SEND",
        );
        seed_txn(
            conn,
            bi,
            beta,
            (2 * i) as i64,
            "2026-11-05",
            amount,
            "INTERAC TRANSFER RECEIVE",
        );
        seed_txn(
            conn,
            bi,
            beta,
            (2 * i + 1) as i64,
            "2026-11-06",
            amount,
            "INTERAC TRANSFER RECEIVE",
        );
    }
    financi_db::run_transfer_pairing(conn).unwrap();
}

/// 3.26: while the review list overflows, its scrollbar paints inside the
/// list's bounds and the rows stop short of it; `set_offset` moves the
/// rows and the offset survives an unrelated `cx.notify()`.
#[gpui::test]
fn the_transfers_list_shows_a_scrollbar_while_it_overflows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| seed_transfer_ties(c, 40));
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "40 reviews", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 40
    });
    resize_and_draw(cx, handle, 900., 560.);

    let list = bounds(cx, handle, "transfers:list");
    let bar = bounds(cx, handle, "transfers:list-vscrollbar");
    assert_eq!(f32::from(bar.size.width), 16.0, "the gutter's width");
    assert!(
        f32::from(bar.left()) >= f32::from(list.left())
            && f32::from(bar.right()) <= f32::from(list.right()) + 1.0
            && f32::from(bar.top()) >= f32::from(list.top()) - 1.0
            && f32::from(bar.bottom()) <= f32::from(list.bottom()) + 1.0,
        "the bar sits inside the list's bounds: {bar:?} in {list:?}"
    );
    let max = cx.update(|cx| shell.read(cx).transfers.read(cx).scroll.max_offset().y);
    assert!(f32::from(max) > 0., "40 reviews overflow the list");
    let first =
        cx.update(|cx| shell.read(cx).transfers.read(cx).transfer_reviews[0].transaction_id);
    let row = bounds(cx, handle, format!("transfers:review:{first}"));
    assert!(
        f32::from(row.right()) <= f32::from(bar.left()) + 1.0,
        "row right {} vs bar left {}",
        f32::from(row.right()),
        f32::from(bar.left())
    );

    let before = f32::from(row.origin.y);
    cx.update(|cx| {
        shell
            .read(cx)
            .transfers
            .read(cx)
            .scroll
            .set_offset(point(px(0.), px(-24.)));
    });
    draw_frame(cx, handle);
    let moved = bounds(cx, handle, format!("transfers:review:{first}"));
    assert!(
        (f32::from(moved.origin.y) - (before - 24.0)).abs() < 1.0,
        "the rows scrolled up with the bar"
    );
    cx.update(|cx| shell.update(cx, |_, cx| cx.notify()));
    draw_frame(cx, handle);
    let held = bounds(cx, handle, format!("transfers:review:{first}"));
    assert_eq!(f32::from(held.origin.y), f32::from(moved.origin.y));
}

/// 3.26: one review fits, so nothing scrolls and the bar paints no thumb.
#[gpui::test]
fn the_transfers_list_shows_no_scrollbar_when_it_fits(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        seed_transfer_tie(c);
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "one review", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 1
    });
    resize_and_draw(cx, handle, 900., 560.);
    let max = cx.update(|cx| shell.read(cx).transfers.read(cx).scroll.max_offset().y);
    assert_eq!(f32::from(max), 0.0, "one review fits, so nothing scrolls");
}

#[gpui::test]
fn the_transfers_page_offers_every_candidate_for_a_tie_and_pairs_the_chosen_one(
    cx: &mut TestAppContext,
) {
    let mut seeded = None;
    let (handle, shell) = open_shell(cx, |c| seeded = Some(seed_transfer_tie(c)));
    let Some((debit, credit_a, credit_b)) = seeded else {
        unreachable!()
    };

    // The tie is not guessed: one review, carried by the debit, listing both
    // credits in (posted_date, id) order; the pill counts it. 3.79: the
    // hidden page defers applying, so show it first.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "review appears", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 1
    });
    let review = cx.update(|cx| shell.read(cx).transfers.read(cx).transfer_reviews[0].clone());
    assert_eq!(review.transaction_id, debit);
    assert_eq!(
        review.candidates.iter().map(|c| c.id).collect::<Vec<_>>(),
        [credit_a, credit_b]
    );

    // The page opens with the review panel and one row per candidate.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    let mut window = VisualTestContext::from_window(handle, cx);
    draw_frame(cx, handle);
    assert!(window.debug_bounds("page:page-transfers").is_some());
    assert!(paints(cx, handle, format!("transfers:review:{debit}")));
    assert!(paints(
        cx,
        handle,
        format!("transfers:candidate:{debit}:{credit_a}")
    ));
    assert!(paints(
        cx,
        handle,
        format!("transfers:candidate:{debit}:{credit_b}")
    ));

    // Choosing a candidate pairs exactly that couple, categorizes both sides
    // *Between Accounts*, and clears the review (and the pill).
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.transfers
                .update(cx, |p, cx| p.pair_transfer(debit, credit_b, window, cx))
        });
    });
    wait_until(cx, "review cleared", |cx| {
        shell
            .read(cx)
            .transfers
            .read(cx)
            .transfer_reviews
            .is_empty()
    });
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_include_transfers(true, window, cx));
    });
    // Wait for the paired content, not just the count: the pre-pairing
    // table also holds three rows, so `len() == 3` alone can be satisfied
    // by that stale snapshot while the dashboard's now-separate reload
    // (3.56) is still in flight.
    wait_until(cx, "the paired rows in the table", |cx| {
        let rows = table_rows(&shell, cx);
        rows.len() == 3
            && rows
                .iter()
                .any(|r| r.id == debit && r.transfer_pair_id == Some(credit_b))
            && rows
                .iter()
                .any(|r| r.id == credit_b && r.transfer_pair_id == Some(debit))
    });
    cx.update(|cx| {
        assert_eq!(
            last_toast(&shell, cx),
            Some(("Paired transfer.".into(), false))
        );
        let rows = table_rows(&shell, cx);
        let find = |id: i64| rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!(find(debit).transfer_pair_id, Some(credit_b));
        assert_eq!(find(credit_b).transfer_pair_id, Some(debit));
        assert_eq!(find(debit).category.as_deref(), Some("Between Accounts"));
        assert_eq!(find(credit_b).category.as_deref(), Some("Between Accounts"));
        // The rejected candidate stays alone and uncategorized.
        assert_eq!(find(credit_a).transfer_pair_id, None);
        assert_eq!(find(credit_a).category, None);
    });
}

#[gpui::test]
fn marking_a_review_not_a_transfer_clears_it_and_blocks_re_pairing(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (handle, shell) = open_shell(cx, |c| seeded = Some(seed_transfer_tie(c)));
    let Some((debit, _, _)) = seeded else {
        unreachable!()
    };
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "review appears", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 1
    });

    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.transfers
                .update(cx, |p, cx| p.mark_not_transfer(debit, window, cx))
        });
    });
    wait_until(cx, "review gone", |cx| {
        shell
            .read(cx)
            .transfers
            .read(cx)
            .transfer_reviews
            .is_empty()
    });
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_include_transfers(true, window, cx));
    });
    // These rows look the same with the toggle on or off, so no content
    // distinguishes the reload's rows from the ones already on screen —
    // settle the worker instead of waiting on a row count that the
    // dashboard's now-separate reload (3.56) could satisfy with a stale
    // snapshot before it lands.
    wait_idle(cx, &shell);
    cx.update(|cx| {
        assert_eq!(
            last_toast(&shell, cx),
            Some(("Marked as not a transfer.".into(), false))
        );
        let rows = table_rows(&shell, cx);
        assert_eq!(rows.len(), 3, "all three rows in the table");
        assert!(
            rows.iter().all(|r| r.transfer_pair_id.is_none()),
            "a marked-as-not-a-transfer row never pairs again"
        );
        assert!(rows.iter().all(|r| r.category.is_none()));
    });
}

/// 21 T2: a paired between-accounts transfer and a paired card payment,
/// with no open reviews left behind. Returns
/// `(out, into, pay_out, pay_in)`; the pairing categorized and locked
/// both pairs at seed time. 21 T3: shared with the dashboard tests.
pub(super) fn seed_paired_transfers_and_card_payment(
    conn: &financi_db::rusqlite::Connection,
) -> (i64, i64, i64, i64) {
    let alpha = create_account(conn, "simplii", "Alpha Chequing", AccountKind::Chequing).unwrap();
    let beta = create_account(conn, "simplii", "Beta Savings", AccountKind::Savings).unwrap();
    let card = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    let ai = seed_import(conn, alpha);
    let bi = seed_import(conn, beta);
    let ci = seed_import(conn, card);
    let out = seed_txn(
        conn,
        ai,
        alpha,
        0,
        "2026-11-05",
        -75_000,
        "INTERAC TRANSFER OUT",
    );
    let into = seed_txn(
        conn,
        bi,
        beta,
        0,
        "2026-11-06",
        75_000,
        "INTERAC TRANSFER IN",
    );
    let pay_out = seed_txn(
        conn,
        ai,
        alpha,
        1,
        "2026-11-08",
        -30_000,
        "CREDIT CARD PAYMENT",
    );
    let pay_in = seed_txn(
        conn,
        ci,
        card,
        0,
        "2026-11-08",
        30_000,
        "PAYMENT RECEIVED - THANK YOU",
    );
    // The credit-card side arrives as a locked Card Payment row (2.5) —
    // that is what makes the card-payment match eligible.
    let card_payment = financi_db::categories::card_payment_category(conn).unwrap();
    conn.execute(
        "UPDATE transactions SET category_id = ?1, category_locked = 1 WHERE id = ?2",
        (card_payment, pay_in),
    )
    .unwrap();
    financi_db::run_transfer_pairing(conn).unwrap();
    (out, into, pay_out, pay_in)
}

/// 21 T2 regression: with paired transfers and card payments and no open
/// reviews, the Transfers page lists the transfers — not the empty state.
#[gpui::test]
fn transfers_page_lists_paired_transfers_without_reviews(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (handle, shell) = open_shell(cx, |c| {
        seeded = Some(seed_paired_transfers_and_card_payment(c))
    });
    let Some((out, _, pay_out, _)) = seeded else {
        unreachable!()
    };
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "both transfers listed", |cx| {
        shell.read(cx).transfers.read(cx).transfers.len() == 2
    });
    // No reviews were open, so nothing is under review and the page's
    // review list stayed empty.
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .transfers
                .read(cx)
                .transfer_reviews
                .is_empty()
        );
    });
    resize_and_draw(cx, handle, 900., 560.);
    assert!(
        !paints(cx, handle, "transfers:empty"),
        "transfers exist, so the empty state is gone"
    );
    assert!(paints(cx, handle, "transfers:pairs"), "the list paints");
    assert!(
        paints(cx, handle, format!("transfers:pair:{out}")),
        "the between-accounts pair is listed"
    );
    assert!(
        paints(cx, handle, format!("transfers:pair:{pay_out}")),
        "the card-payment pair is listed"
    );
}

/// 21 T2: the pair row's Unpair action clears the link (both sides back
/// under the rules), the row leaves the list, and with no reviews either
/// the page falls back to the "No transfers yet." empty state.
#[gpui::test]
fn unpair_from_transfers_page(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (handle, shell) = open_shell(cx, |c| seeded = Some(seed_paired_transfer(c)));
    let Some((out, _)) = seeded else {
        unreachable!()
    };
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "the pair listed", |cx| {
        shell.read(cx).transfers.read(cx).transfers.len() == 1
    });
    resize_and_draw(cx, handle, 900., 560.);
    // The Unpair button is hover-revealed (ui-conventions *Lists*): move
    // the mouse over the row so it paints, then click it.
    let mut window = VisualTestContext::from_window(handle, cx);
    let row = bounds(cx, handle, format!("transfers:pair:{out}"));
    window.simulate_mouse_move(row.center(), None, Modifiers::default());
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(paints(cx, handle, format!("transfers:unpair:{out}")));
    click(cx, handle, format!("transfers:unpair:{out}"));
    wait_until(cx, "pair gone from the list", |cx| {
        shell.read(cx).transfers.read(cx).transfers.is_empty()
    });
    cx.update(|cx| {
        assert_eq!(
            last_toast(&shell, cx),
            Some(("Unpaired transaction.".into(), false))
        );
    });
    // Both sections are empty now: the empty state paints.
    resize_and_draw(cx, handle, 900., 560.);
    assert!(paints(cx, handle, "transfers:empty"));
}

#[gpui::test]
fn unpairing_a_row_clears_both_sides_and_they_stay_apart(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (handle, shell) = open_shell(cx, |c| seeded = Some(seed_paired_transfer(c)));
    let Some((out, incoming)) = seeded else {
        unreachable!()
    };

    // The pair is linked (the table would hide it without the toggle).
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_include_transfers(true, window, cx));
    });
    wait_until(cx, "paired rows in the table", |cx| {
        let rows = table_rows(&shell, cx);
        rows.len() == 2 && rows.iter().all(|r| r.transfer_pair_id.is_some())
    });

    // Unpair from one side: both partners are cleared…
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.unpair_row(out, window, cx));
    });
    wait_until(cx, "unpaired", |cx| {
        let rows = table_rows(&shell, cx);
        rows.len() == 2 && rows.iter().all(|r| r.transfer_pair_id.is_none())
    });
    cx.update(|cx| {
        assert_eq!(
            last_toast(&shell, cx),
            Some(("Unpaired transaction.".into(), false))
        );
        assert!(
            shell
                .read(cx)
                .transfers
                .read(cx)
                .transfer_reviews
                .is_empty()
        );
        let rows = table_rows(&shell, cx);
        let find = |id: i64| rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!(find(out).category, None);
        assert_eq!(find(incoming).category, None);
    });

    // …and the engine's re-run leaves them apart: no new review, no pair.
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .transfers
                .read(cx)
                .transfer_reviews
                .is_empty()
        );
        let rows = table_rows(&shell, cx);
        assert!(rows.iter().all(|r| r.transfer_pair_id.is_none()));
    });
}

/// 015 T1 AC1: a pure scroll rebuilds neither the review list's items nor
/// its size table. The page caches the pair behind a generation bumped
/// only when the reviews or the collapsed set move, so the first transfers
/// frame builds exactly once (`DATALIST_SIZES_BUILT` is the size-table
/// build counter — items, sizes, the candidate list and the amounts map
/// are all built together inside `DataListCache::get_or_build`) and
/// wheel/repaint frames reuse the `Rc`s.
#[gpui::test]
fn transfers_scroll_does_not_rebuild_items(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_transfer_ties(conn, 2_000));
    wait_until(cx, "2000 reviews", |cx| {
        shell.read(cx).catalog.read(cx).snap.reviews.len() == 2_000
    });
    let before = crate::ui::widgets::DATALIST_SIZES_BUILT.with(|c| c.get());
    // The page has never been shown: showing it renders it — one build
    // of the items and the size table for the 2 000 review groups.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    draw_frame(cx, handle);
    assert_eq!(
        crate::ui::widgets::DATALIST_SIZES_BUILT.with(|c| c.get()) - before,
        1,
        "showing the reviews builds the items and the size table exactly once"
    );
    // A real wheel over the list moves it…
    let at = viewport_centre(bounds(cx, handle, "transfers:list"));
    wheel(cx, handle, at, 0., -400.);
    draw_frame(cx, handle);
    assert!(
        f32::from(cx.update(|cx| shell.read(cx).transfers.read(cx).scroll.offset().y)) < 0.,
        "the list actually scrolled"
    );
    // …and an unrelated redraw follows: the reviews did not change, so
    // neither frame rebuilt the items, the size table, the candidates or
    // the amounts.
    cx.update(|cx| shell.update(cx, |_, cx| cx.notify()));
    draw_frame(cx, handle);
    assert_eq!(
        crate::ui::widgets::DATALIST_SIZES_BUILT.with(|c| c.get()),
        before + 1,
        "scroll and repaint frames must rebuild neither the items nor the sizes"
    );
}
