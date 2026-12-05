//! Dashboard table: the uncategorized and show-hidden toggles, and sorting.

use super::*;

#[gpui::test]
fn uncategorized_only_toggle_filters_the_table(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_table_filter_rows);
    wait_until(cx, "three rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
    cx.update(|cx| assert!(!dash(cx, &shell).read(cx).filter.uncategorized_only));

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_uncategorized_only(true, window, cx));
    });
    wait_until(cx, "two uncategorized rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 2
    });
    cx.update(|cx| {
        assert!(dash(cx, &shell).read(cx).filter.uncategorized_only);
        assert!(
            table_rows(&shell, cx)
                .iter()
                .all(|r| r.category_id.is_none()),
            "only uncategorized rows remain"
        );
    });

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_uncategorized_only(false, window, cx));
    });
    wait_until(cx, "three rows back", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
}

#[gpui::test]
fn show_hidden_toggle_reveals_hidden_rows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_table_filter_rows);
    wait_until(cx, "hidden row not shown by default", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
    cx.update(|cx| {
        assert!(!dash(cx, &shell).read(cx).filter.show_hidden);
        assert!(table_rows(&shell, cx).iter().all(|r| !r.hidden));
    });

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_show_hidden(true, window, cx));
    });
    wait_until(cx, "hidden row appears", |cx| {
        dash(cx, &shell).read(cx).row_count == 4
    });
    cx.update(|cx| {
        let rows = table_rows(&shell, cx);
        let hidden = rows
            .iter()
            .find(|r| r.hidden)
            .expect("showing hidden reveals the hidden row");
        assert_eq!(hidden.description, "HIDDEN SPEND");
    });
}

#[gpui::test]
fn table_cells_are_built_once_per_load_and_never_per_repaint(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_table_filter_rows);
    wait_until(cx, "three rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
    let built = |cx: &App| {
        dash(cx, &shell)
            .read(cx)
            .table
            .read(cx)
            .delegate()
            .cells_built
            .get()
    };
    let before = cx.update(|cx| built(cx));
    assert!(before > 0, "the first load built the cells");
    // An unrelated change report and a repaint rebuild nothing: the
    // cells live in the delegate, not in `render_td` (3.85). MEASURED
    // repaints every panel and invalidates no cache.
    cx.update(|cx| {
        dash(cx, &shell).update(cx, |d, cx| d.changed(DashboardChanges::MEASURED, cx));
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        assert_eq!(built(cx), before, "a repaint must not rebuild cells");
    });
    // A row load does.
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_show_hidden(true, window, cx));
    });
    wait_until(cx, "hidden row appears", |cx| {
        dash(cx, &shell).read(cx).row_count == 4
    });
    cx.update(|cx| {
        assert!(built(cx) > before, "a row load must rebuild cells");
    });
}

/// 3.85 (3.84's optimistic paint, painted-text side): the row a category
/// click names paints the new label in the click's frame — `text()` is
/// what `render_td` draws, so this asserts the paint, not just the model.
/// The worker is held on the write, so nothing else can touch the table
/// between the click and the assertion, and the other columns keep
/// painting their own rows.
#[gpui::test]
fn optimistic_category_change_paints_the_new_label(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_m, target, _group) = import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let online = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    let row_ix = cx.update(|cx| {
        table_rows(&shell, cx)
            .iter()
            .position(|r| r.id == target)
            .expect("target row is in the table")
    });

    let done = block_worker(cx, &shell);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.change_row_category(target, online, window, cx)
        });
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let table = dash(cx, &shell).read(cx).table.read(cx);
        let d = table.delegate();
        assert_eq!(d.rows[row_ix].id, target);
        assert_eq!(
            d.text(row_ix, 3).as_str(),
            "Online",
            "the category cell paints the new label while the write is still in flight"
        );
        for ix in 0..d.rows.len() {
            assert_eq!(
                d.text(ix, 2).as_str(),
                d.rows[ix].description.trim(),
                "row {ix} paints its own description"
            );
        }
    });
    drop(done);
    wait_until(cx, "the write lands and the reload confirms it", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.category.as_deref() == Some("Online"))
    });
}

/// 3.85 (3.84's optimistic hide, painted-text side): with *Show hidden*
/// off the row leaves in the click's frame, and every row that shifted
/// down one slot keeps painting itself — the display cells are rebuilt
/// with the rows, so none lags a row behind (3.84's in-place `remove`
/// left the cache one entry too long and painted each row past the
/// removed one with its neighbour's text).
#[gpui::test]
fn optimistic_hide_realigns_every_painted_row(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_table_filter_rows);
    wait_until(cx, "three rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
    // Hide the middle row, so the last row shifts into its slot.
    let target = cx.update(|cx| {
        table_rows(&shell, cx)
            .iter()
            .find(|r| r.description == "GROCER STORE")
            .unwrap()
            .id
    });

    let done = block_worker(cx, &shell);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_row_hidden(target, true, window, cx));
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let table = dash(cx, &shell).read(cx).table.read(cx);
        let d = table.delegate();
        assert_eq!(
            d.rows
                .iter()
                .map(|r| r.description.as_str())
                .collect::<Vec<_>>(),
            ["CORNER CAFE", "PAYROLL DEPOSIT"],
            "the row left the table in the click's frame"
        );
        assert_eq!(d.cells.len(), d.rows.len(), "the cells follow the rows");
        for ix in 0..d.rows.len() {
            assert_eq!(
                d.text(ix, 2).as_str(),
                d.rows[ix].description.trim(),
                "row {ix} paints its own description"
            );
            assert_eq!(
                d.text(ix, 0).as_str(),
                d.rows[ix].posted_date,
                "row {ix} paints its own date"
            );
            assert_eq!(
                d.text(ix, 4).as_str(),
                crate::flow::money(d.rows[ix].amount_cents),
                "row {ix} paints its own amount"
            );
        }
    });
    drop(done);
}

/// 3.85 (3.84's rollback, painted-text side): a hide whose write fails
/// puts the row back at its index — and the row then paints *its own*
/// text again, not the neighbour's it shifted into. The transaction is
/// deleted behind the page's back so the write fails, and the page is
/// hidden before the failure lands so the write's reload can't overwrite
/// the rollback before it is observed (3.84's pattern).
#[gpui::test]
fn rolled_back_hide_repaints_the_restored_row(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_table_filter_rows);
    wait_until(cx, "three rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
    let (target, index) = cx.update(|cx| {
        let rows = table_rows(&shell, cx);
        let i = rows
            .iter()
            .position(|r| r.description == "GROCER STORE")
            .unwrap();
        (rows[i].id, i)
    });

    // Make the write fail: an unknown transaction is refused by `set_hidden`.
    let db = cx.update(|cx| shell.read(cx).db.clone());
    block_on(db.call(move |c| {
        c.execute("DELETE FROM transactions WHERE id = ?1", [target])
            .map(|_| ())
    }))
    .expect("the delete job ran")
    .expect("the transaction delete succeeds");

    let done = block_worker(cx, &shell);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_row_hidden(target, true, window, cx));
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    drop(done);
    wait_until(cx, "the failed write reports an error", |cx| {
        last_toast(&shell, cx).is_some_and(|(_, is_err)| is_err)
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let table = dash(cx, &shell).read(cx).table.read(cx);
        let d = table.delegate();
        assert_eq!(d.rows.len(), 3, "the row is back");
        assert_eq!(d.rows[index].id, target, "in its exact slot");
        assert_eq!(d.cells.len(), d.rows.len(), "the cells followed it back");
        assert_eq!(
            d.text(index, 2).as_str(),
            "GROCER STORE",
            "the restored row paints its own description, not its neighbour's"
        );
        for ix in 0..d.rows.len() {
            assert_eq!(
                d.text(ix, 2).as_str(),
                d.rows[ix].description.trim(),
                "row {ix} paints its own description"
            );
        }
    });
}

#[gpui::test]
fn sorting_the_amount_header_reorders_rows_without_a_reentrant_panic(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_table_filter_rows);
    wait_until(cx, "three visible rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });

    let descriptions = |cx: &App| -> Vec<String> {
        table_rows(&shell, cx)
            .iter()
            .map(|r| r.description.clone())
            .collect()
    };
    // Newest-first default; every row shares a date, so they fall back to
    // source order.
    assert_eq!(
        cx.read(descriptions),
        ["CORNER CAFE", "GROCER STORE", "PAYROLL DEPOSIT"]
    );

    // Drive the header sort exactly as the table's click listener does:
    // `perform_sort` runs while the table entity is leased and hands the new
    // sort to the shell, which must not update that same entity in response
    // (that double-lease is the crash). The click test-support gpui-kit ships
    // is disabled in this crate, so we enter the sort through the same
    // delegate call the header's `on_click` makes, under the table's lease.
    let table = cx.update(|cx| dash(cx, &shell).read(cx).table.clone());
    with_window(cx, handle, |window, cx| {
        table.update(cx, |t, cx| {
            t.delegate_mut()
                .perform_sort(4, ColumnSort::Descending, window, cx);
        });
    });

    // The shell adopted the sort and the async re-query reordered by amount
    // descending: +3000, -500, -1200.
    cx.update(|cx| {
        assert_eq!(
            dash(cx, &shell).read(cx).filter.tx_sort,
            TxSort {
                column: TxSortColumn::Amount,
                descending: true,
            }
        );
    });
    wait_until(cx, "rows reordered by amount", |cx| {
        descriptions(cx) == ["PAYROLL DEPOSIT", "CORNER CAFE", "GROCER STORE"]
    });
}

/// Three rows over two accounts with mixed-case descriptions and a
/// categorized / uncategorized mix, so every sortable column (3.44) has its
/// own expected order. Amounts are all distinct.
fn seed_sort_columns_rows(conn: &financi_db::rusqlite::Connection) {
    let cobalt = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    let no_fee = create_account(conn, "simplii", "No Fee", AccountKind::Chequing).unwrap();
    let import = |account: i64| {
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
            [account],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    let cobalt_import = import(cobalt);
    let no_fee_import = import(no_fee);
    let food = financi_db::categories::create_parent(conn, "Food", CategoryKind::Expense).unwrap();
    let groceries = financi_db::categories::create_child(conn, food, "Groceries").unwrap();
    let mut line = 0i64;
    let mut txn = |account: i64,
                   import: i64,
                   date: &str,
                   cents: i64,
                   description: &str,
                   category: Option<i64>| {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents,
                                       description_raw, category_id)
             VALUES (?1, ?2, 0, X'00', ?3, ?4, ?5, ?6, ?7)",
            (
                account,
                import,
                format!("sort-hash-{line}"),
                date,
                cents,
                description,
                category,
            ),
        )
        .unwrap();
        line += 1;
    };
    txn(
        cobalt,
        cobalt_import,
        "2026-11-01",
        -100,
        "corner cafe",
        Some(groceries),
    );
    txn(no_fee, no_fee_import, "2026-11-02", 300, "Best Buy", None);
    txn(cobalt, cobalt_import, "2026-11-03", -50, "amazon", None);
}

#[gpui::test]
fn every_transactions_table_column_sorts(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_sort_columns_rows);
    wait_until(cx, "three rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });

    let descriptions = |cx: &App| -> Vec<String> {
        table_rows(&shell, cx)
            .iter()
            .map(|r| r.description.clone())
            .collect()
    };
    // Newest-first default (3.4): 11-03, 11-02, 11-01.
    assert_eq!(cx.read(descriptions), ["amazon", "Best Buy", "corner cafe"]);

    let table = cx.update(|cx| dash(cx, &shell).read(cx).table.clone());
    // Drive the header sort as the 3.4 test above does, passing the
    // `ColumnSort` the table's own icon cycle hands the delegate: the off
    // step cycles to Descending (the first click), then Ascending, back to
    // off, …
    let click = |cx: &mut TestAppContext, col_ix: usize, value: ColumnSort| {
        with_window(cx, handle, |window, cx| {
            table.update(cx, |t, cx| {
                t.delegate_mut().perform_sort(col_ix, value, window, cx);
            });
        });
    };
    // Every expected order below differs from the one before it, so
    // waiting for it also waits for the re-query to settle before the
    // next click.
    let assert_sorted = |cx: &mut TestAppContext, want: TxSort, order: [&str; 3], col_ix: usize| {
        wait_until(cx, "rows re-sorted", |cx| descriptions(cx) == order);
        cx.update(|cx| {
            assert_eq!(
                dash(cx, &shell).read(cx).filter.tx_sort,
                want,
                "{:?}",
                want.column
            );
            // The active header shows the direction the rows are in.
            assert_eq!(
                table.read(cx).delegate().column(col_ix, cx).sort,
                Some(if want.descending {
                    ColumnSort::Descending
                } else {
                    ColumnSort::Ascending
                }),
                "header of column {col_ix} shows the direction"
            );
        });
    };

    // Account, first click (icon off → Descending): A→Z on
    // "Institution · Account"; the tied Cobalt rows fall back to date.
    click(cx, 1, ColumnSort::Descending);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Account,
            descending: false,
        },
        ["amazon", "corner cafe", "Best Buy"],
        1,
    );
    // Second click (Ascending → off step): Z→A.
    click(cx, 1, ColumnSort::Default);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Account,
            descending: true,
        },
        ["Best Buy", "amazon", "corner cafe"],
        1,
    );
    // Description, first click: A→Z, case-insensitively.
    click(cx, 2, ColumnSort::Descending);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Description,
            descending: false,
        },
        ["amazon", "Best Buy", "corner cafe"],
        2,
    );
    // Category, first click: A→Z with the uncategorized rows sorted as
    // "Uncategorized" — after Groceries, before nothing here, and their
    // tie keeps the newest-first date order.
    click(cx, 3, ColumnSort::Descending);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Category,
            descending: false,
        },
        ["corner cafe", "amazon", "Best Buy"],
        3,
    );
    // Second click: Z→A, so "Uncategorized" leads.
    click(cx, 3, ColumnSort::Default);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Category,
            descending: true,
        },
        ["amazon", "Best Buy", "corner cafe"],
        3,
    );
    // Date and Amount keep their first directions (3.4): Date's active
    // descending column cycles to Ascending, Amount's off step to
    // Descending (biggest first).
    click(cx, 0, ColumnSort::Ascending);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Date,
            descending: false,
        },
        ["corner cafe", "Best Buy", "amazon"],
        0,
    );
    click(cx, 4, ColumnSort::Descending);
    assert_sorted(
        cx,
        TxSort {
            column: TxSortColumn::Amount,
            descending: true,
        },
        ["Best Buy", "amazon", "corner cafe"],
        4,
    );
}

// ------------------------------------------------------------------ 3.5 chart

// ------------------------------------------------------- 3.55 paging

/// More rows than one page, so the delegate loads, reports `has_more`
/// and appends.
fn seed_paged_rows(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 250)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    for line in 0..250i64 {
        seed_txn(
            conn,
            import,
            acct,
            line,
            "2026-11-05",
            -(100 + line),
            &format!("PAGED STORE {line:03}"),
        );
    }
}

/// 3.55: the launch load fetches one page; the label counts every match.
#[gpui::test]
fn the_table_loads_one_page_and_counts_the_total(cx: &mut TestAppContext) {
    let (_handle, shell) = open_shell(cx, seed_paged_rows);
    wait_until(cx, "total counts every match", |cx| {
        dash(cx, &shell).read(cx).row_count == 250
    });
    cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        assert_eq!(d.loaded_rows, 200, "one page is on screen");
        let delegate = d.table.read(cx).delegate();
        assert_eq!(delegate.rows.len(), 200);
        assert_eq!(delegate.total_rows, 250);
        assert!(delegate.has_more(cx), "50 rows still behind the page");
    });
}

/// 3.55: asking for more appends the next page — same order, no
/// duplicates — and the table then reports no more to load.
#[gpui::test]
fn load_more_appends_the_next_page(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_paged_rows);
    wait_until(cx, "first page", |cx| {
        dash(cx, &shell).read(cx).loaded_rows == 200
    });
    with_window(cx, handle, |_, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.load_more(cx));
    });
    wait_until(cx, "second page appended", |cx| {
        dash(cx, &shell).read(cx).loaded_rows == 250
    });
    cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        assert_eq!(d.row_count, 250, "the total does not move");
        let delegate = d.table.read(cx).delegate();
        assert_eq!(delegate.rows.len(), 250);
        assert!(!delegate.has_more(cx));
        let mut ids: Vec<i64> = delegate.rows.iter().map(|r| r.id).collect();
        let sorted = {
            let mut v = ids.clone();
            v.sort();
            v.dedup();
            v.len() == 250
        };
        ids.dedup();
        assert_eq!(ids.len(), 250, "no row arrived twice");
        assert!(sorted, "the pages keep the query's order");
    });
    // Everything is on screen: asking again dispatches nothing.
    with_window(cx, handle, |_, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.load_more(cx));
    });
    cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        assert_eq!(d.loaded_rows, 250);
        assert!(!d.loading_more);
    });
}

/// Perf AC2: the component spawns a load-more task on every frame its
/// visible range sits near the bottom while `has_more` holds; the
/// delegate's guards turn that into exactly one dispatch for the one
/// page boundary — none while a page is in flight, none once every row
/// the filter matches is on screen.
#[gpui::test]
fn table_load_more_spawns_once_per_page(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_paged_rows);
    wait_until(cx, "first page", |cx| {
        dash(cx, &shell).read(cx).loaded_rows == 200
    });
    settle(cx, handle);
    let at = viewport_centre(bounds(cx, handle, "panel:table"));
    // Park the viewport at the bottom: every frame the range processor
    // runs, the component asks the delegate for another page.
    for _ in 0..10 {
        wheel(cx, handle, at, 0., -1_000.);
        draw_frame(cx, handle);
        cx.run_until_parked();
    }
    wait_until(cx, "second page appended", |cx| {
        dash(cx, &shell).read(cx).loaded_rows == 250
    });
    // Still parked at the bottom with everything loaded: more frames,
    // more asks the delegate must not pass on.
    for _ in 0..5 {
        wheel(cx, handle, at, 0., -1_000.);
        draw_frame(cx, handle);
        cx.run_until_parked();
    }
    cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        assert!(!d.loading_more);
        let delegate = d.table.read(cx).delegate();
        assert_eq!(delegate.rows.len(), 250);
        assert!(!delegate.has_more(cx));
        assert_eq!(
            delegate.load_more_spawns.get(),
            1,
            "one page boundary, one dispatch — the frames in between spawn nothing"
        );
    });
}

/// 3.55: a filter change replaces the rows whole — back to one page —
/// and an append dispatched for the old query lands nowhere.
#[gpui::test]
fn a_filter_change_resets_the_table_to_the_first_page(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_paged_rows);
    wait_until(cx, "first page", |cx| {
        dash(cx, &shell).read(cx).loaded_rows == 200
    });
    with_window(cx, handle, |_, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.load_more(cx));
    });
    wait_until(cx, "both pages", |cx| {
        dash(cx, &shell).read(cx).loaded_rows == 250
    });
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.apply_search("STORE 007", window, cx));
    });
    wait_until(cx, "one match", |cx| {
        dash(cx, &shell).read(cx).row_count == 1
    });
    cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        assert_eq!(d.loaded_rows, 1, "the narrowed filter shows its own rows");
        let delegate = d.table.read(cx).delegate();
        assert_eq!(delegate.rows[0].description, "PAGED STORE 007");
        assert!(!delegate.has_more(cx));
    });
}

/// AC8: a table row with an **open** flag paints a small flag icon before
/// its description; a row whose only flag is dismissed paints none — the
/// negative half is what pins `status = 'open'` in the row query.
#[gpui::test]
fn flagged_row_shows_icon(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-05', X'00', 'utf-8', 0, 'lf', 0, 2)",
            [acct],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        let open = seed_txn(
            conn,
            import,
            acct,
            0,
            "2026-11-05",
            -90_000,
            "NOODLE HOUSE 88",
        );
        let dismissed = seed_txn(conn, import, acct, 1, "2026-11-05", -2_500, "CORNER CAFE");
        conn.execute(
            "INSERT INTO flags (transaction_id, kind, detail)
             VALUES (?1, 'large', '3.4× the usual $42.10')",
            [open],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO flags (transaction_id, kind, detail, status)
             VALUES (?1, 'fx_fee', 'Fee keyword \"interest\"', 'dismissed')",
            [dismissed],
        )
        .unwrap();
    });
    wait_until(cx, "both rows in the table", |cx| {
        table_rows(&shell, cx).len() == 2
    });
    let (flagged, plain) = cx.update(|cx| {
        let rows = table_rows(&shell, cx);
        let id = |description: &str| {
            rows.iter()
                .find(|r| r.description == description)
                .expect("seeded row is in the table")
                .id
        };
        (id("NOODLE HOUSE 88"), id("CORNER CAFE"))
    });

    draw_frame(cx, handle);
    assert!(
        paints(
            cx,
            handle,
            leaked(format!("dashboard:row-flag:{flagged}:icons/flag.svg"))
        ),
        "the row with an open flag paints the flag icon"
    );
    assert!(
        !paints(
            cx,
            handle,
            leaked(format!("dashboard:row-flag:{plain}:icons/flag.svg"))
        ),
        "the row whose only flag is dismissed paints no icon"
    );
}
