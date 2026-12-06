//! Dashboard row menu: hide/unhide, category lock and the rule offer.

use financi_core::rules::CompiledRules;
use gpui_kit::component::menu::PopupMenu;

use super::*;

/// A minimal row for the pure menu-model test.
fn browse_row(hidden: bool, paired: bool) -> TransactionRow {
    TransactionRow {
        id: 1,
        account: "American Express · Cobalt".into(),
        posted_date: "2026-10-31".into(),
        description: "COFFEE    VANCOUVER".into(),
        merchant: Some("COFFEE".into()),
        category: None,
        category_id: None,
        amount_cents: -450,
        hidden,
        transfer_pair_id: paired.then_some(2),
        category_locked: false,
        has_open_flag: false,
        flag_detail: None,
        note: None,
        tags: Vec::new(),
    }
}

#[test]
fn menu_shows_hide_for_a_visible_row_and_unhide_only_for_a_hidden_one() {
    assert_eq!(
        row_menu_items(&browse_row(false, false)),
        [
            RowMenuItem::ChangeCategory,
            RowMenuItem::EditNote,
            RowMenuItem::Tags,
            RowMenuItem::Hide
        ],
        "a visible row offers Hide, never Unhide"
    );
    assert_eq!(
        row_menu_items(&browse_row(true, false)),
        [
            RowMenuItem::ChangeCategory,
            RowMenuItem::EditNote,
            RowMenuItem::Tags,
            RowMenuItem::Unhide
        ],
        "a hidden row offers Unhide, never Hide"
    );
    assert_eq!(
        row_menu_items(&browse_row(false, true)),
        [
            RowMenuItem::ChangeCategory,
            RowMenuItem::EditNote,
            RowMenuItem::Tags,
            RowMenuItem::Hide,
            RowMenuItem::Unpair
        ],
        "a paired row also offers Unpair"
    );
    assert_eq!(
        row_menu_items(&browse_row(true, false)),
        [
            RowMenuItem::ChangeCategory,
            RowMenuItem::EditNote,
            RowMenuItem::Tags,
            RowMenuItem::Unhide
        ],
        "an unpaired row never offers Unpair"
    );
}

/// 3.76: a menu or a cell asked for a row index the table no longer has
/// — a detached write can empty `rows` between the click and the menu
/// opening — yields nothing rather than a panic.
#[gpui::test]
fn row_menu_and_cells_past_the_end_are_empty(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |_| {});
    wait_idle(cx, &shell);
    with_window(cx, handle, |window, cx| {
        let table = dash(cx, &shell).read(cx).table.clone();
        assert!(
            table.read(cx).delegate().rows.is_empty(),
            "fresh table, no rows"
        );
        // `context_menu` takes an owned menu, and only `PopupMenu::build`
        // hands one out — pass it to the delegate the way the table's own
        // right-click wiring does.
        let _menu = PopupMenu::build(window, cx, |menu, window, cx| {
            table.update(cx, |table, cx| {
                table.delegate_mut().context_menu(0, menu, window, cx)
            })
        });
        table.update(cx, |table, cx| {
            let _cell = table.delegate_mut().render_td(0, 0, window, cx);
        });
    });
}

/// 3.29: the *Show rule* item finds the rule that decided the row, or says
/// why it cannot: a hand-set (locked) row, the built-in card payment, or no
/// rule matching the description. The reason rides in the item's label.
#[test]
fn show_rule_finds_the_deciding_rule_or_gives_the_disabled_reason() {
    let coffee = Rule {
        id: 7,
        pattern: "COFFEE".into(),
        is_regex: false,
        category_id: 3,
    };
    let rules = CompiledRules::new(&[coffee]);
    // An unlocked row that a rule matches: the item works, plain label.
    let row = browse_row(false, false);
    assert_eq!(row_show_rule(&row, &rules, None), RowShowRule::Found(7));
    assert_eq!(row_show_rule(&row, &rules, None).menu_label(), "Show rule");
    // A locked row was set by hand, whatever the rules would say.
    let mut locked = browse_row(false, false);
    locked.category_locked = true;
    locked.category_id = Some(9);
    assert_eq!(row_show_rule(&locked, &rules, None), RowShowRule::SetByHand);
    assert_eq!(
        row_show_rule(&locked, &rules, Some(4)),
        RowShowRule::SetByHand
    );
    // Locked to the built-in card-payment category: its own reason, even
    // though a rule would have matched (card payments beat the rules).
    assert_eq!(
        row_show_rule(&locked, &rules, Some(9)),
        RowShowRule::CardPayment
    );
    // A locked row with no category at all still reads as hand-set.
    let mut locked_none = browse_row(false, false);
    locked_none.category_locked = true;
    assert_eq!(
        row_show_rule(&locked_none, &rules, Some(9)),
        RowShowRule::SetByHand
    );
    // Nothing matches: there is no rule to show.
    let mut unmatched = browse_row(false, false);
    unmatched.description = "PARKING FEE METRO".into();
    assert_eq!(row_show_rule(&unmatched, &rules, None), RowShowRule::NoRule);
    // The disabled labels say why, in the menu.
    assert_eq!(
        RowShowRule::SetByHand.menu_label(),
        "Show rule — Set by hand"
    );
    assert_eq!(
        RowShowRule::CardPayment.menu_label(),
        "Show rule — Card payment (built in)"
    );
    assert_eq!(
        RowShowRule::NoRule.menu_label(),
        "Show rule — No rule matches"
    );
}

#[gpui::test]
fn changing_a_rows_category_locks_it_and_offers_the_rule(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (m, target, group) = import_and_top_merchant(cx, handle, &shell);
    assert!(group.len() >= 2, "the merchant has several rows");
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    add_parent(cx, handle, &shell, "Home");
    add_child(cx, handle, &shell, "Groceries");
    let online = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    let groceries = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.change_row_category(target, online, window, cx)
        });
    });
    wait_until(cx, "target categorized and offer up", |cx| {
        dash(cx, &shell).read(cx).rule_offer == Some((target, online))
            && table_rows(&shell, cx)
                .iter()
                .any(|r| r.id == target && r.category.as_deref() == Some("Online"))
    });

    // A later rule for the same merchant moves the siblings but never the
    // manually-set (locked) row.
    //
    // 3.54: `rule_target` is the Rules page's picker and is fed on the
    // page's next draw, so show it and settle before picking.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_idle(cx, &shell);
    draw_frame(cx, handle);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.rules_page.update(cx, |p, cx| {
                p.rule_pattern.update(cx, |i, cx| {
                    i.set_value(m.clone(), window, cx);
                })
            });
            // 3.59: the grouped picker items carry the sub-category id
            // as their value, so the pick resolves by value (a sectioned
            // menu's `IndexPath` is not a flat row number).
            s.rules_page.update(cx, |p, cx| {
                p.rule_target
                    .update(cx, |sel, cx| sel.set_selected_value(&groceries, window, cx));
            });
            s.rules_page.update(cx, |p, cx| p.add_rule(window, cx));
        });
    });
    // 3.54: back to the Dashboard, where the hidden table reloads and the
    // assertions below read it.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    wait_until(cx, "siblings moved, locked target held", |cx| {
        let rows = table_rows(&shell, cx);
        let cat = |id: i64| {
            rows.iter()
                .find(|r| r.id == id)
                .and_then(|r| r.category.clone())
        };
        cat(target).as_deref() == Some("Online")
            && group
                .iter()
                .filter(|id| **id != target)
                .any(|id| cat(*id).as_deref() == Some("Groceries"))
    });
}

#[gpui::test]
fn applying_the_row_offer_categorizes_the_whole_merchant(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (m, target, group) = import_and_top_merchant(cx, handle, &shell);
    assert!(group.len() >= 2, "the merchant has several rows");
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let online = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    let all_uncategorized = cx.update(|cx| {
        table_rows(&shell, cx)
            .iter()
            .all(|r| !group.contains(&r.id) || r.category.is_none())
    });
    assert!(all_uncategorized, "the group starts uncategorized");

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.change_row_category(target, online, window, cx)
        });
    });
    wait_until(cx, "offer up", |cx| {
        dash(cx, &shell).read(cx).rule_offer == Some((target, online))
    });

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.apply_row_rule(target, window, cx));
    });
    wait_until(cx, "rule created and offer cleared", |cx| {
        dash(cx, &shell).read(cx).rule_offer.is_none()
            && shell.read(cx).rules.iter().any(|r| r.pattern == m)
    });
    // 3.56: the rules list lands with the rule write, the table rows with
    // the dashboard job it triggers, so wait for the rows themselves.
    wait_until(cx, "every row of the merchant is Online", |cx| {
        let rows = table_rows(&shell, cx);
        group.iter().all(|id| {
            rows.iter()
                .find(|r| r.id == *id)
                .and_then(|r| r.category.as_deref())
                == Some("Online")
        })
    });
}

/// 022 T3: the whole-merchant categorize's toast carries an Undo button
/// for the write's journal action; clicking it reverts the rows to
/// uncategorized, drops the rule the offer created (the locked row keeps
/// its manual category — it was never journaled), and toasts
/// "Undid <label>".
#[gpui::test]
fn toast_undo_restores_categorized_group(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (m, target, group) = import_and_top_merchant(cx, handle, &shell);
    assert!(group.len() >= 2, "the merchant has several rows");
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let online = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.change_row_category(target, online, window, cx)
        });
    });
    wait_until(cx, "offer up", |cx| {
        dash(cx, &shell).read(cx).rule_offer == Some((target, online))
    });
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.apply_row_rule(target, window, cx));
    });
    wait_until(
        cx,
        "the whole merchant is Online and the toast is up",
        |cx| {
            last_toast(&shell, cx)
                .as_ref()
                .is_some_and(|(t, _)| t == "Applied the category to all matching rows")
                && {
                    let rows = table_rows(&shell, cx);
                    group.iter().all(|id| {
                        rows.iter()
                            .find(|r| r.id == *id)
                            .and_then(|r| r.category.as_deref())
                            == Some("Online")
                    })
                }
        },
    );
    // The toast carries the journal id, and its button paints.
    let action = cx.update(|cx| {
        shell
            .read(cx)
            .toasts
            .read(cx)
            .iter()
            .last()
            .and_then(|(_, t, _)| t.undo)
    });
    let action = action.expect("the categorize toast offers Undo");

    // Drive the toast ticker through the entrance: the manager runs on a
    // virtual clock (3.85), and a click on the still-entering card hits
    // nothing — the settled click tests here all tick first.
    tick_toasts(cx, 10);
    click(cx, handle, format!("toast:undo:{action}"));
    wait_until(cx, "the undo reverted rows and rule", |cx| {
        let rows = table_rows(&shell, cx);
        last_toast(&shell, cx)
            .as_ref()
            .is_some_and(|(t, _)| t == "Undid categorize matching rows")
            // The journaled rows fell back to Uncategorized…
            && group.iter().filter(|id| **id != target).all(|id| {
                rows.iter()
                    .find(|r| r.id == *id)
                    .is_none_or(|r| r.category.is_none())
            })
            // …the rule the offer created is gone, and the locked row —
            // untouched by the write — kept its category.
            && !shell.read(cx).rules.iter().any(|r| r.pattern == m)
            && rows.iter().any(|r| r.id == target && r.category.as_deref() == Some("Online"))
    });
}

#[gpui::test]
fn hiding_and_unhiding_a_row_updates_the_table_and_sidebar_counts(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_merchant, target, _group) = import_and_top_merchant(cx, handle, &shell);
    let (before_total, before_uncategorized) = cx.update(|cx| {
        (
            shell.read(cx).total_visible,
            shell.read(cx).uncategorized_visible,
        )
    });
    let target_visible = cx.update(|cx| table_rows(&shell, cx).iter().any(|r| r.id == target));
    assert!(target_visible, "the target row is visible before hiding it");

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_row_hidden(target, true, window, cx));
    });
    wait_until(cx, "hidden row leaves table and counts", |cx| {
        !table_rows(&shell, cx).iter().any(|r| r.id == target)
            && shell.read(cx).total_visible == before_total - 1
            && shell.read(cx).uncategorized_visible == before_uncategorized - 1
    });

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_row_hidden(target, false, window, cx));
    });
    wait_until(cx, "unhidden row returns to table and counts", |cx| {
        table_rows(&shell, cx).iter().any(|r| r.id == target)
            && shell.read(cx).total_visible == before_total
            && shell.read(cx).uncategorized_visible == before_uncategorized
    });
}

/// 3.84: the row category change answers in the click's frame. With the
/// worker held on the write the click starts, the table row already shows
/// the new category (locked, with the child's own label from the page's
/// category mirror) while the DB still holds the old one. The write is
/// then made to fail — the category is deleted behind the page's back,
/// so the DB refuses it as unknown — and the rollback puts the saved row
/// back exactly. The page is hidden before the failure lands so the
/// write's reload can't overwrite the rollback before it is observed: a
/// hidden page defers its apply until it shows.
#[gpui::test]
fn row_category_change_paints_in_the_click_frame_and_rolls_back(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_m, target, _group) = import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let online = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    let before = cx.update(|cx| {
        table_rows(&shell, cx)
            .into_iter()
            .find(|r| r.id == target)
            .expect("target row is in the table")
    });
    assert_eq!(before.category, None, "the target starts uncategorized");

    // Make the write fail: delete the category behind the page's back.
    // Its mirror still lists "Online", so the click paints optimistically
    // and `set_category` then refuses the unknown id.
    let db = cx.update(|cx| shell.read(cx).db.clone());
    block_on(db.call(move |c| {
        c.execute("DELETE FROM categories WHERE id = ?1", [online])
            .map(|_| ())
    }))
    .expect("the delete job ran")
    .expect("the category delete succeeds");

    let done = block_worker(cx, &shell);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.change_row_category(target, online, window, cx)
        });
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let row = table_rows(&shell, cx)
            .into_iter()
            .find(|r| r.id == target)
            .expect("the row stays in the table");
        assert_eq!(
            row.category.as_deref(),
            Some("Online"),
            "the row paints the new category before the write has run"
        );
        assert_eq!(row.category_id, Some(online));
        assert!(row.category_locked, "the painted row reads as hand-set");
    });

    // Hide the page, then let the write fail.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    drop(done);
    wait_until(cx, "the failed write reports an error", |cx| {
        last_toast(&shell, cx).is_some_and(|(_, is_err)| is_err)
    });
    cx.update(|cx| {
        let rows = table_rows(&shell, cx);
        let row = rows
            .iter()
            .find(|r| r.id == target)
            .expect("the rolled-back row is still in the table");
        assert_eq!(row.category, before.category, "the label is back");
        assert_eq!(row.category_id, before.category_id, "and the id");
        assert_eq!(row.category_locked, before.category_locked, "and the lock");
    });
}

/// 3.84: hiding a row with *Show hidden* off takes it out of the table in
/// the click's frame; a failed write (the transaction is deleted behind
/// the page's back first) puts it back at its exact index.
#[gpui::test]
fn row_hide_leaves_in_the_click_frame_and_rolls_back_to_its_slot(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_m, target, _group) = import_and_top_merchant(cx, handle, &shell);
    let index = cx.update(|cx| {
        table_rows(&shell, cx)
            .iter()
            .position(|r| r.id == target)
            .expect("target row is in the table")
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
    draw_frame(cx, handle);
    cx.update(|cx| {
        assert!(
            !table_rows(&shell, cx).iter().any(|r| r.id == target),
            "the row leaves the table before the write has run"
        );
    });

    // Hide the page, then let the write fail.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    drop(done);
    wait_until(cx, "the failed write reports an error", |cx| {
        last_toast(&shell, cx).is_some_and(|(_, is_err)| is_err)
    });
    cx.update(|cx| {
        let rows = table_rows(&shell, cx);
        assert_eq!(
            rows.iter().position(|r| r.id == target),
            Some(index),
            "the rolled-back row returns to its exact slot"
        );
        assert!(!rows[index].hidden, "with the hidden flag back off");
    });
}

/// 3.84: with *Show hidden* on the row stays visible, so the hide is an
/// in-place flip of its `hidden` flag — painted in the click's frame,
/// before the write's answer.
#[gpui::test]
fn hiding_a_row_under_show_hidden_flips_its_flag_in_the_click_frame(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_m, target, _group) = import_and_top_merchant(cx, handle, &shell);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_show_hidden(true, window, cx));
    });
    wait_idle(cx, &shell);

    let done = block_worker(cx, &shell);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.set_row_hidden(target, true, window, cx));
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let row = table_rows(&shell, cx)
            .into_iter()
            .find(|r| r.id == target)
            .expect("the row stays in the table with Show hidden on");
        assert!(row.hidden, "the hidden flag flips before the write has run");
    });
    drop(done);
    wait_until(cx, "the write lands and the reload keeps it hidden", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.hidden)
    });
}

/// 025 AC2: *Edit note…* opens the row's note editor; the popover's input
/// holds the row's note, Enter saves — the row keeps it (the DB write
/// lands and the reloaded row carries the note, so the note icon and its
/// tooltip paint). An empty note clears it again.
#[gpui::test]
fn edit_note_from_row_menu(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_m, target, _group) = import_and_top_merchant(cx, handle, &shell);

    // *Edit note…* opens the editor popover on the row.
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.open_row_editor(target, RowEditorKind::Note, window, cx)
        });
    });
    draw_frame(cx, handle);
    let input = cx
        .update(|cx| dash(cx, &shell).read(cx).row_editor.clone())
        .expect("the editor is open")
        .2;
    with_window(cx, handle, |window, cx| {
        input.update(cx, |i, cx| i.set_value("Birthday gift", window, cx));
    });
    with_window(cx, handle, |window, cx| {
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    cx.simulate_keystrokes(handle, "enter");
    wait_until(cx, "the note lands on the row", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.note.as_deref() == Some("Birthday gift"))
    });
    // The note icon paints on the row, its selector following the flag
    // idiom (the `.svg` name as a second literal at the call site).
    assert!(
        VisualTestContext::from_window(handle, cx)
            .debug_bounds(leaked(format!(
                "dashboard:row-note:{target}:{}",
                "icons/sticky-note.svg"
            )))
            .is_some(),
        "the row with a note paints the note icon"
    );
    // The editor closed with the save.
    assert!(
        cx.update(|cx| dash(cx, &shell).read(cx).row_editor.is_none()),
        "Enter saves and closes the note editor"
    );

    // Clearing it (empty text) takes the note off the row again.
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.open_row_editor(target, RowEditorKind::Note, window, cx)
        });
    });
    draw_frame(cx, handle);
    let input = cx
        .update(|cx| dash(cx, &shell).read(cx).row_editor.clone())
        .expect("the editor is open")
        .2;
    // The editor opens with the row's saved note in the box.
    assert_eq!(
        cx.update(|cx| input.read(cx).value().to_string()),
        "Birthday gift",
        "the editor prefills the row's note"
    );
    with_window(cx, handle, |window, cx| {
        input.update(cx, |i, cx| i.set_value("", window, cx));
    });
    with_window(cx, handle, |window, cx| {
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    cx.simulate_keystrokes(handle, "enter");
    wait_until(cx, "the note is cleared", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.note.is_none())
    });
}

/// 025 AC2: *Tags…* opens the row's tag editor; Enter adds the typed tag
/// (the row carries a chip after the merchant), and × on the chip removes
/// it again.
#[gpui::test]
fn add_and_remove_tag_chip(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    let (_m, target, _group) = import_and_top_merchant(cx, handle, &shell);

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.open_row_editor(target, RowEditorKind::Tags, window, cx)
        });
    });
    draw_frame(cx, handle);
    let input = cx
        .update(|cx| dash(cx, &shell).read(cx).row_editor.clone())
        .expect("the editor is open")
        .2;
    with_window(cx, handle, |window, cx| {
        input.update(cx, |i, cx| i.set_value("Gift", window, cx));
    });
    with_window(cx, handle, |window, cx| {
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    cx.simulate_keystrokes(handle, "enter");
    wait_until(cx, "the tag lands on the row", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.tags.iter().any(|t| t == "Gift"))
    });
    // The chip paints after the merchant, and the editor's own chip with
    // its × paints while the editor stays open.
    bounds(cx, handle, format!("dashboard:row-tag:{target}:Gift"));
    let remove = format!("dashboard:tag-remove:{target}:Gift");
    settle(cx, handle);
    assert!(
        VisualTestContext::from_window(handle, cx)
            .debug_bounds(leaked(remove.clone()))
            .is_some(),
        "the open editor lists the row's tag with a ×"
    );
    click(cx, handle, remove);
    wait_until(cx, "the chip is gone", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.tags.is_empty())
    });
    settle(cx, handle);
    assert!(
        VisualTestContext::from_window(handle, cx)
            .debug_bounds(leaked(format!("dashboard:row-tag:{target}:Gift")))
            .is_none(),
        "the removed tag's chip stops painting"
    );
}

/// 025 T4: tag autocomplete in the Tags editor. With "Gift" and
/// "Groceries" in the DB (on other rows), typing "gi" paints the
/// `dashboard:tag-suggest:Gift` suggestion — and not the non-matching
/// `Groceries`; clicking the suggestion lands the tag on the row.
#[gpui::test]
fn tag_editor_autocompletes_existing_tags(cx: &mut TestAppContext) {
    let mut target = None;
    let (handle, shell) = open_shell(cx, |c| {
        seed_all_time(c);
        let acct = create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        c.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
            [acct],
        )
        .unwrap();
        let import = c.last_insert_rowid();
        let mut line = 0i64;
        let mut txn = |description: &str| -> i64 {
            c.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents,
                                           description_raw, merchant, category_id)
                 VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-05', -500, ?5, NULL, NULL)",
                (acct, import, line, format!("hash-{line}"), description),
            )
            .unwrap();
            line += 1;
            c.last_insert_rowid()
        };
        let gifted = txn("CARD CHARGE");
        financi_db::add_tag(c, gifted, "Gift").unwrap();
        let grocer = txn("CORNER STORE");
        financi_db::add_tag(c, grocer, "Groceries").unwrap();
        target = Some(txn("CAFE COUNTER")); // the row under edit: untagged
    });
    wait_idle(cx, &shell);
    let target = target.expect("the seed made a target row");

    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.open_row_editor(target, RowEditorKind::Tags, window, cx)
        });
    });
    draw_frame(cx, handle);
    let input = cx
        .update(|cx| dash(cx, &shell).read(cx).row_editor.clone())
        .expect("the editor is open")
        .2;
    with_window(cx, handle, |window, cx| {
        input.update(cx, |i, cx| i.set_value("gi", window, cx));
    });
    settle(cx, handle);
    assert!(
        VisualTestContext::from_window(handle, cx)
            .debug_bounds(leaked("dashboard:tag-suggest:Gift".into()))
            .is_some(),
        "typing \"gi\" paints the matching tag's suggestion"
    );
    assert!(
        VisualTestContext::from_window(handle, cx)
            .debug_bounds(leaked("dashboard:tag-suggest:Groceries".into()))
            .is_none(),
        "a tag the typed text does not match is not suggested"
    );
    click(cx, handle, "dashboard:tag-suggest:Gift");
    wait_until(cx, "the clicked suggestion lands on the row", |cx| {
        table_rows(&shell, cx)
            .iter()
            .any(|r| r.id == target && r.tags.iter().any(|t| t == "Gift"))
    });
}

// ---------------------------------------------------------------------------
// Date range control (task 3.2)
