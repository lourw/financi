//! Tests for `ui/flags.rs` (v1.2): the grouped flags list, the optimistic
//! Dismiss / Looks right actions and the *Show dismissed* toggle.

use super::*;

/// One Amex account, one import, three rows and one open flag per kind
/// (direct inserts, style: `financi-db/src/flags/tests.rs`). Returns the
/// flag ids `(large, new_merchant, fx_fee)`.
fn seed_flags(conn: &financi_db::rusqlite::Connection) -> (i64, i64, i64) {
    let account = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 3)",
        [account],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let large = seed_txn(
        conn,
        import,
        account,
        0,
        "2026-11-01",
        -90_000,
        "NOODLE HOUSE 88",
    );
    let new_merchant = seed_txn(conn, import, account, 1, "2026-11-02", -25_000, "BEANERY");
    let fx_fee = seed_txn(
        conn,
        import,
        account,
        2,
        "2026-11-03",
        -1_500,
        "CIRCUIT CENTRAL",
    );
    let insert = |txn: i64, kind: &str, detail: &str| {
        conn.execute(
            "INSERT INTO flags (transaction_id, kind, detail) VALUES (?1, ?2, ?3)",
            (txn, kind, detail),
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    (
        insert(large, "large", "3.4× the usual $42.10"),
        insert(new_merchant, "new_merchant", "First charge at BEANERY"),
        insert(fx_fee, "fx_fee", "Fee keyword \"foreign transaction\""),
    )
}

/// The sidebar pill's source: the open-flag count in the `Catalog`
/// snapshot (never the page, which defers applying while hidden).
fn open_count(shell: &Entity<Shell>, cx: &App) -> usize {
    shell
        .read(cx)
        .catalog
        .read(cx)
        .snap
        .flags
        .iter()
        .filter(|f| f.status == "open")
        .count()
}

/// AC6: the page lists the seeded flags in one `DataList` grouped by kind,
/// in the order Unusually large → New merchant → FX and fees, and the
/// pill's snapshot count matches the seed.
#[gpui::test]
fn flags_page_lists_seed_flags(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0);
    let (handle, shell) = open_shell(cx, |conn| ids = seed_flags(conn));
    let (large, new_merchant, fx_fee) = ids;
    wait_idle(cx, &shell);
    assert_eq!(
        cx.update(|cx| open_count(&shell, cx)),
        3,
        "the pill's source counts the three seeded open flags"
    );
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 3
    });
    settle(cx, handle);
    assert!(paints(cx, handle, "flags:list"), "the list paints");
    assert!(
        !paints(cx, handle, "flags:empty"),
        "flags exist, so the empty state is gone"
    );
    for sel in [
        "flags:group:large",
        "flags:group:new_merchant",
        "flags:group:fx_fee",
    ] {
        assert!(paints(cx, handle, sel), "{sel} paints");
    }
    for id in [large, new_merchant, fx_fee] {
        assert!(
            paints(cx, handle, format!("flags:row:{id}")),
            "flag {id} is listed"
        );
    }
    // The kind groups keep their fixed order.
    let mut y = |sel: &str| bounds(cx, handle, sel).origin.y.as_f32();
    assert!(y("flags:group:large") < y("flags:group:new_merchant"));
    assert!(y("flags:group:new_merchant") < y("flags:group:fx_fee"));
}

/// AC1 (036): a custom flag shows in its own group named after its rule
/// (`flags:group:rule:<rule name>`), placed after the three built-in
/// groups.
#[gpui::test]
fn custom_flags_group_by_rule(cx: &mut TestAppContext) {
    let mut custom = 0;
    let (handle, shell) = open_shell(cx, |conn| {
        let (large, _, _) = seed_flags(conn);
        let rule = financi_db::flag_rules::create_flag_rule(
            conn,
            &financi_db::flag_rules::NewFlagRule {
                name: "Big purchase".into(),
                min_amount_cents: 50_000,
                ..Default::default()
            },
        )
        .unwrap();
        let txn: i64 = conn
            .query_row(
                "SELECT transaction_id FROM flags WHERE id = ?1",
                [large],
                |r| r.get(0),
            )
            .unwrap();
        conn.execute(
            "INSERT INTO flags (transaction_id, kind, detail, rule_id)
             VALUES (?1, 'custom', 'Over the $500 threshold', ?2)",
            (txn, rule),
        )
        .unwrap();
        custom = conn.last_insert_rowid();
    });
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 4
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "flags:group:rule:Big purchase"),
        "the custom rule group paints"
    );
    assert!(
        paints(cx, handle, format!("flags:row:{custom}")),
        "the custom flag is listed"
    );
    // Custom groups sit after the built-in kind groups.
    let mut y = |sel: &str| bounds(cx, handle, sel).origin.y.as_f32();
    assert!(y("flags:group:fx_fee") < y("flags:group:rule:Big purchase"));
}

/// AC7: Dismiss removes the row in the click's frame (optimistic), lowers
/// the open count, and the write lands as `dismissed` — the toast reads
/// "Dismissed." with no Undo button.
#[gpui::test]
fn dismiss_removes_row_and_lowers_pill(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0);
    let (handle, shell) = open_shell(cx, |conn| ids = seed_flags(conn));
    let (large, _, _) = ids;
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 3
    });
    settle(cx, handle);
    // The row actions are hover-revealed (ui-conventions *Lists*): move
    // over the row so the Dismiss button paints, then click it.
    let mut window = VisualTestContext::from_window(handle, cx);
    let row = bounds(cx, handle, format!("flags:row:{large}"));
    window.simulate_mouse_move(row.center(), None, Modifiers::default());
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(paints(cx, handle, format!("flags:dismiss:{large}")));
    // Deterministic optimistic window: hold the writer, so the write
    // cannot land and what the page shows after the click is exactly
    // the click's frame (3.84's "leaves in the click's frame").
    let block = block_worker(cx, &shell);
    click(cx, handle, format!("flags:dismiss:{large}"));
    // Optimistic: the row left the page's own list in the click's frame.
    assert!(
        !cx.update(|cx| shell
            .read(cx)
            .flags
            .read(cx)
            .flags
            .iter()
            .any(|f| f.id == large)),
        "the row left the list in the click's frame"
    );
    drop(block);
    wait_idle(cx, &shell);
    assert!(
        !paints(cx, handle, format!("flags:row:{large}")),
        "the dismissed row does not paint"
    );
    assert_eq!(
        cx.update(|cx| open_count(&shell, cx)),
        2,
        "the pill count dropped"
    );
    cx.update(|cx| {
        assert_eq!(
            last_toast(&shell, cx),
            Some(("Dismissed.".into(), false)),
            "the toast has no undo affordance"
        );
    });
}

/// AC9 fixture: an account with three COFFEE charges (median $20.00) and
/// one open `large` flag from an earlier import. Returns the account id.
fn seed_threshold_history(conn: &financi_db::rusqlite::Connection) -> i64 {
    let account = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 4)",
        [account],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let row = |line: i64, cents: i64, merchant: &str| {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents, description_raw,
                                       merchant)
             VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-01', ?5, ?6, ?7)",
            (
                account,
                import,
                line,
                format!("thr-hash-{line}"),
                cents,
                merchant,
                merchant,
            ),
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    row(0, -1000, "COFFEE");
    row(1, -2000, "COFFEE");
    row(2, -3000, "COFFEE");
    let big = row(3, -7000, "COFFEE");
    conn.execute(
        "INSERT INTO flags (transaction_id, kind, detail)
         VALUES (?1, 'large', '3.5× the usual $20.00')",
        [big],
    )
    .unwrap();
    account
}

/// AC9: the *Flag rules* section's Save writes the two settings, and
/// the *next* detection run obeys them — 3.5× the median is not large at
/// 10×, and the custom keyword list replaces the defaults. The save itself
/// re-runs nothing: the seeded flag stands as it was.
#[gpui::test]
fn threshold_change_applies_to_next_import(cx: &mut TestAppContext) {
    let mut account = 0;
    let (handle, shell) = open_shell(cx, |conn| account = seed_threshold_history(conn));
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 1
    });
    settle(cx, handle);
    // Expand the section; both fields paint, seeded with the stored
    // (default) values the first opening reads in.
    assert!(paints(cx, handle, "flags:thresholds"));
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(paints(cx, handle, "flags:thresholds-multiple"));
    assert!(paints(cx, handle, "flags:thresholds-keywords"));
    assert_eq!(
        cx.update(|cx| shell
            .read(cx)
            .flags
            .read(cx)
            .threshold_multiple
            .read(cx)
            .value()
            .to_string()),
        "3",
        "the draft opens with the default multiple"
    );
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.flags.update(cx, |p, cx| {
                p.threshold_multiple
                    .update(cx, |i, cx| i.set_value("10", window, cx));
                p.threshold_keywords
                    .update(cx, |i, cx| i.set_value("late fee", window, cx));
            });
        });
    });
    click(cx, handle, "flags:thresholds-save");
    wait_idle(cx, &shell);
    assert_eq!(
        db_setting(cx, &shell, "flags.large_multiple").as_deref(),
        Some("10"),
        "the save writes the multiple setting"
    );
    assert_eq!(
        db_setting(cx, &shell, "flags.fee_keywords").as_deref(),
        Some("late fee"),
        "the save writes the keywords setting"
    );
    // No re-run: the save is a settings write only, flags untouched.
    let db = shell.update(cx, |s, _| s.db.clone());
    let count = block_on(db.call(|c| {
        c.query_row("SELECT COUNT(*) FROM flags", [], |r| r.get::<_, i64>(0))
            .unwrap()
    }))
    .unwrap();
    assert_eq!(count, 1, "saving thresholds re-ran no detection");
    // The next import detects under the new thresholds.
    let acct = account;
    let (large, fx, merchants) = block_on(db.call(move |c| {
        c.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'next.csv', '2026-11-09', X'00', 'utf-8', 0, 'lf', 0, 3)",
            [acct],
        )
        .unwrap();
        let next = c.last_insert_rowid();
        let add = |line: i64, cents: i64, desc: &str, merchant: &str| {
            c.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents,
                                           description_raw, merchant)
                 VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-09', ?5, ?6, ?7)",
                (
                    acct,
                    next,
                    line,
                    format!("next-hash-{line}"),
                    cents,
                    desc,
                    merchant,
                ),
            )
            .unwrap();
        };
        add(0, -7000, "COFFEE SHOP", "COFFEE");
        add(1, -3500, "LATE FEE 35.00", "BANK");
        add(2, -899, "INTEREST CHARGE", "BANK");
        financi_db::detect_flags(c, next).unwrap();
        let q = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        (
            q("SELECT COUNT(*) FROM flags WHERE kind = 'large'"),
            q("SELECT COUNT(*) FROM flags WHERE kind = 'fx_fee'"),
            q("SELECT COUNT(*) FROM flags WHERE kind = 'new_merchant'"),
        )
    }))
    .unwrap();
    assert_eq!(
        large, 1,
        "at 10× the new $70 COFFEE charge is not large (the seeded flag stays the only one)"
    );
    assert_eq!(
        fx, 1,
        "only the LATE FEE row matches the custom keyword list"
    );
    assert_eq!(
        merchants, 1,
        "BANK is the only new merchant; COFFEE was seen before"
    );
}

/// AC7: with a flag dismissed, the *Show dismissed* toggle brings the row
/// back — the toggle filters locally, it costs no query.
#[gpui::test]
fn show_dismissed_brings_it_back(cx: &mut TestAppContext) {
    let mut ids = (0, 0, 0);
    let (handle, shell) = open_shell(cx, |conn| ids = seed_flags(conn));
    let (_, new_merchant, _) = ids;
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 3
    });
    settle(cx, handle);
    let mut window = VisualTestContext::from_window(handle, cx);
    let row = bounds(cx, handle, format!("flags:row:{new_merchant}"));
    window.simulate_mouse_move(row.center(), None, Modifiers::default());
    cx.run_until_parked();
    draw_frame(cx, handle);
    click(cx, handle, format!("flags:dismiss:{new_merchant}"));
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        !paints(cx, handle, format!("flags:row:{new_merchant}")),
        "the dismissed row is hidden"
    );
    // Flip the toggle: the row paints again.
    click(cx, handle, "flags:show-dismissed");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        paints(cx, handle, format!("flags:row:{new_merchant}")),
        "Show dismissed brings the row back"
    );
    assert_eq!(
        cx.update(|cx| open_count(&shell, cx)),
        2,
        "showing dismissed rows does not change the pill"
    );
}

/// 037 AC1: a custom rule is listed under the built-ins (`flags:rule:<id>`);
/// its switch writes `set_flag_rule_enabled` at once, and the two-click
/// **Delete** removes the rule and cascades its flags (list and pill update).
#[gpui::test]
fn custom_rule_toggles_and_deletes(cx: &mut TestAppContext) {
    let mut rule = 0;
    let (handle, shell) = open_shell(cx, |conn| {
        let (large, _, _) = seed_flags(conn);
        rule = financi_db::flag_rules::create_flag_rule(
            conn,
            &financi_db::flag_rules::NewFlagRule {
                name: "Big purchase".into(),
                min_amount_cents: 50_000,
                merchant_pattern: Some("amzn".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let txn: i64 = conn
            .query_row(
                "SELECT transaction_id FROM flags WHERE id = ?1",
                [large],
                |r| r.get(0),
            )
            .unwrap();
        conn.execute(
            "INSERT INTO flags (transaction_id, kind, detail, rule_id)
             VALUES (?1, 'custom', 'Over the $500 threshold', ?2)",
            (txn, rule),
        )
        .unwrap();
    });
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 4
    });
    settle(cx, handle);
    // Open the section: the rule's row paints under the built-in rows.
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        paints(cx, handle, format!("flags:rule:{rule}")),
        "the custom rule row paints"
    );
    let mut y = |sel: String| bounds(cx, handle, sel).origin.y.as_f32();
    assert!(
        y("flags:builtin:fx_fee".into()) < y(format!("flags:rule:{rule}")),
        "the custom row sits under the built-ins"
    );
    // The switch writes at once — no Save.
    click(cx, handle, format!("flags:rule-switch:{rule}"));
    wait_idle(cx, &shell);
    let db = shell.update(cx, |s, _| s.db.clone());
    let enabled = block_on(db.call(move |c| {
        financi_db::flag_rules::list_flag_rules(c)
            .unwrap()
            .iter()
            .find(|r| r.id == rule)
            .map(|r| r.enabled)
    }))
    .unwrap();
    assert_eq!(
        enabled,
        Some(false),
        "the switch wrote set_flag_rule_enabled(false)"
    );
    // Two-click delete: the first click arms, the row survives.
    click(cx, handle, format!("flags:rule-delete:{rule}"));
    settle(cx, handle);
    assert!(
        paints(cx, handle, format!("flags:rule:{rule}")),
        "the first delete click only arms"
    );
    // The second click deletes the rule; its flag cascades with it.
    click(cx, handle, format!("flags:rule-delete:{rule}"));
    wait_idle(cx, &shell);
    settle(cx, handle);
    let left = block_on(db.call(move |c| {
        financi_db::flag_rules::list_flag_rules(c)
            .unwrap()
            .iter()
            .filter(|r| r.id == rule)
            .count()
    }))
    .unwrap();
    assert_eq!(left, 0, "the rule is gone from the DB");
    assert!(
        !paints(cx, handle, format!("flags:rule:{rule}")),
        "the deleted rule's row is gone"
    );
    assert!(
        !paints(cx, handle, "flags:group:rule:Big purchase"),
        "the cascaded flag left the list"
    );
    assert_eq!(
        cx.update(|cx| open_count(&shell, cx)),
        3,
        "the pill dropped with the cascaded flag"
    );
}

/// 036 AC2: the *Flag rules* section's built-in switches persist —
/// flipping *New merchant* off and **Save** writes
/// `set_builtin_flag_enabled("new_merchant", false)`; the other kinds
/// stay on.
#[gpui::test]
fn builtin_switch_saves_off(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        seed_flags(conn);
    });
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    wait_until(cx, "the flags page applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 3
    });
    settle(cx, handle);
    // Open the section; the three built-in switches paint.
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(paints(cx, handle, "flags:builtin:large"));
    assert!(paints(cx, handle, "flags:builtin:new_merchant"));
    assert!(paints(cx, handle, "flags:builtin:fx_fee"));
    // Flip one off and save.
    click(cx, handle, "flags:builtin:new_merchant");
    wait_idle(cx, &shell);
    settle(cx, handle);
    click(cx, handle, "flags:thresholds-save");
    wait_idle(cx, &shell);
    // Read the setting back through the shell's db (the threshold
    // test's pattern).
    let db = shell.update(cx, |s, _| s.db.clone());
    let (on, large_on) = block_on(db.call(|c| {
        (
            financi_db::flags::builtin_flag_enabled(c, "new_merchant").unwrap(),
            financi_db::flags::builtin_flag_enabled(c, "large").unwrap(),
        )
    }))
    .unwrap();
    assert!(!on, "the switch-off wrote set_builtin_flag_enabled(false)");
    assert!(large_on, "the other built-ins stay on");
    // Reopening the section shows it off: the draft keeps the stored
    // state across a collapse.
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(!paints(cx, handle, "flags:thresholds-multiple"));
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(paints(cx, handle, "flags:builtin:new_merchant"));
    assert!(
        !cx.update(|cx| shell.read(cx).flags.read(cx).builtin_on[1]),
        "the reopened section shows New merchant off"
    );
}

/// 037 AC2: the *New flag* form creates the rule and rescans history —
/// the seeded -60 000 expense lands in the new
/// `flags:group:rule:Big purchase` group, the form closes and the toast
/// reads "Flagged 1 transactions".
#[gpui::test]
fn new_flag_rule_flags_history(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        let account = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 1)",
            [account],
        )
        .unwrap();
        seed_txn(
            conn,
            conn.last_insert_rowid(),
            account,
            0,
            "2026-11-01",
            -60_000,
            "BIG PURCHASE",
        );
    });
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    settle(cx, handle);
    // Open the section, then the form; the closed section shows neither.
    assert!(!paints(cx, handle, "flags:new-rule"));
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        !paints(cx, handle, "flags:new-rule-form"),
        "the form starts closed"
    );
    click(cx, handle, "flags:new-rule");
    settle(cx, handle);
    assert!(paints(cx, handle, "flags:new-rule-form"), "the form paints");
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.flags.update(cx, |p, cx| {
                p.new_rule_name
                    .update(cx, |i, cx| i.set_value("Big purchase", window, cx));
                p.new_rule_amount
                    .update(cx, |i, cx| i.set_value("500", window, cx));
            });
        });
    });
    click(cx, handle, "flags:new-rule-add");
    wait_idle(cx, &shell);
    wait_until(cx, "the rescanned flag applies", |cx| {
        shell.read(cx).flags.read(cx).flags.len() == 1
    });
    settle(cx, handle);
    assert!(
        paints(cx, handle, "flags:group:rule:Big purchase"),
        "the rescanned flag paints in its rule group"
    );
    assert!(
        !paints(cx, handle, "flags:new-rule-form"),
        "a successful add closes the form"
    );
    assert_eq!(
        cx.update(|cx| last_toast(&shell, cx)),
        Some(("Flagged 1 transactions".into(), false)),
        "the toast counts the history flags the rescan created"
    );
}

/// 037 AC2: a duplicate rule name reads under the form
/// (`flags:new-rule-error`); the form stays open, keeps its inputs, and
/// the DB keeps the one rule.
#[gpui::test]
fn duplicate_flag_name_shows_error(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        financi_db::flag_rules::create_flag_rule(
            conn,
            &financi_db::flag_rules::NewFlagRule {
                name: "Big purchase".into(),
                min_amount_cents: 50_000,
                ..Default::default()
            },
        )
        .unwrap();
    });
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Flags, cx)));
    settle(cx, handle);
    click(cx, handle, "flags:thresholds");
    wait_idle(cx, &shell);
    settle(cx, handle);
    click(cx, handle, "flags:new-rule");
    settle(cx, handle);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.flags.update(cx, |p, cx| {
                p.new_rule_name
                    .update(cx, |i, cx| i.set_value("Big purchase", window, cx));
                p.new_rule_amount
                    .update(cx, |i, cx| i.set_value("500", window, cx));
            });
        });
    });
    click(cx, handle, "flags:new-rule-add");
    wait_idle(cx, &shell);
    settle(cx, handle);
    assert!(
        paints(cx, handle, "flags:new-rule-error"),
        "the error paints under the form"
    );
    assert!(
        paints(cx, handle, "flags:new-rule-form"),
        "the form stays open"
    );
    assert_eq!(
        cx.update(|cx| shell
            .read(cx)
            .flags
            .read(cx)
            .new_rule_amount
            .read(cx)
            .value()
            .to_string()),
        "500",
        "the inputs are kept"
    );
    let db = shell.update(cx, |s, _| s.db.clone());
    let rules =
        block_on(db.call(|c| financi_db::flag_rules::list_flag_rules(c).unwrap().len())).unwrap();
    assert_eq!(rules, 1, "the duplicate name created no rule");
}
