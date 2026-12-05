//! Tests for `ui/queue.rs` (3.62 split from `ui_tests.rs`). 3.83: the page
//! is a `QueuePage` entity on `Shell::queue_view`; waits that may run while
//! the page is hidden read the `Catalog` snapshot instead.

use super::dashboard::{click_chart_legend, dash, seed_chart_rows, top_category_id};
use super::*;

/// Pick `child` in the merchant row's picker (the same get-or-create the
/// row's render makes) and notify the page, as the `Confirm` event would.
pub(super) fn queue_pick(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    shell: &Entity<Shell>,
    merchant: &str,
    child: i64,
) {
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            let picker = s
                .queue_view
                .update(cx, |p, cx| p.queue_picker(merchant, window, cx));
            // 3.59: the grouped picker items carry the category id as
            // their value, so the pick resolves by value (a sectioned
            // menu's `IndexPath` is not a flat row number).
            picker.update(cx, |sel, cx| {
                sel.set_selected_value(&child, window, cx);
            });
            // The popup's pick emits `Confirm`, which re-renders the rows;
            // `set_selected_index` drives the state directly, so the test
            // notifies on the subscription's behalf.
            s.queue_view.update(cx, |_, cx| cx.notify());
        });
    });
}

/// Drive the same `categorize_merchant` call the row's button makes.
pub(super) fn queue_categorize(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    shell: &Entity<Shell>,
    merchant: String,
) {
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.queue_view.update(cx, |p, cx| {
                p.categorize_merchant(merchant.clone(), window, cx)
            })
        });
    });
}

#[gpui::test]
fn categorizing_a_queue_group_locks_in_a_rule(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(c);
    });
    wait_until(cx, "accounts", |cx| shell.read(cx).accounts.len() == 1);
    open_and_choose(
        cx,
        handle,
        &shell,
        "amex-sep-oct.csv",
        "American Express · Cobalt",
    );
    wait_until(cx, "plan", |cx| plan_ready(&shell, cx));
    click_import(cx, handle, &shell);
    // 3.82: the import switched to the Imports page; go back, where the
    // hidden dashboard reloads.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    wait_until(cx, "import", |cx| dash(cx, &shell).read(cx).row_count == 67);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let child = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());

    // 3.83: the page applies the queue when shown, so visit it first.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue populated", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    let (merchant, before) = cx.update(|cx| top_group(&shell, cx));

    queue_pick(cx, handle, &shell, &merchant, child);
    queue_categorize(cx, handle, &shell, merchant.clone());
    // 3.84: the group leaves the list in the click's frame, so "gone" no
    // longer means "written" — wait for the write's report: the carried
    // counts land in the snapshot in the same step that defers the other
    // sections (017 AC4), so the Rules visit below catches up for real.
    let shell_written = shell.clone();
    let gone = merchant.clone();
    wait_until(cx, "queue write landed", move |cx| {
        let s = shell_written.read(cx);
        !s.catalog.read(cx).snap.uses.is_empty()
            && s.queue_view
                .read(cx)
                .groups
                .iter()
                .all(|g| g.merchant != gone)
    });
    // 017 AC4: the category counts and the rule wait for a page to be
    // shown — visiting the Rules page runs the categorize's catch-up.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let pattern = merchant.clone();
    let shell_caught = shell.clone();
    wait_until(cx, "counts and rule caught up", move |cx| {
        let s = shell_caught.read(cx);
        s.cat_counts.contains_key(&child) && s.rules.iter().any(|r| r.pattern == pattern)
    });
    let online = cx.update(|cx| *shell.read(cx).cat_counts.get(&child).unwrap());
    assert!(online >= before, "{online} >= {before} categorized");
    cx.update(|cx| {
        assert!(
            shell.read(cx).rules.iter().any(|r| r.pattern == merchant),
            "a rule was created for the merchant"
        );
    });
}

/// 3.84: Categorize answers in the click's frame — the group leaves the
/// list before the write runs (the worker is held). The write is then
/// made to fail: the picked category is deleted behind the page's back,
/// so `add_rule` refuses the unknown id while the row's picker still
/// holds its (mirrored) pick. The rollback puts the group back at its
/// exact index; the page is hidden before the failure lands so the
/// write's reload can't overwrite the rollback before it is observed.
#[gpui::test]
fn categorize_removes_the_group_in_the_click_frame_and_rolls_back(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    // The middle group, so the rollback's index is not the boundary.
    let merchant = cx.update(|cx| {
        shell.read(cx).queue_view.read(cx).groups[1]
            .merchant
            .clone()
    });

    // Make the write fail, after the pick resolves against the mirror.
    queue_pick(cx, handle, &shell, &merchant, child);
    let db = cx.update(|cx| shell.read(cx).db.clone());
    block_on(db.call(move |c| {
        c.execute("DELETE FROM categories WHERE id = ?1", [child])
            .map(|_| ())
    }))
    .expect("the delete job ran")
    .expect("the category delete succeeds");

    let done = block_worker(cx, &shell);
    queue_categorize(cx, handle, &shell, merchant.clone());
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(
            !p.groups.iter().any(|g| g.merchant == merchant),
            "the group leaves the queue before the write has run"
        );
    });

    // Hide the page, then let the write fail.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    drop(done);
    // 3.95: a failed write reports through the error toast, not the page.
    wait_until(cx, "the failed write reports", |cx| {
        last_toast(&shell, cx).is_some_and(|(_, error)| error)
    });
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert_eq!(p.groups.len(), 3, "the rolled-back group is back");
        assert_eq!(
            p.groups[1].merchant, merchant,
            "at its exact index, picker and all"
        );
        assert!(
            p.has_picker(&merchant),
            "the row's picker survived the round trip"
        );
    });
}

// -- 3.95: editing the rule while categorizing.

/// Type into the merchant row's rule-pattern input (the same `set_value`
/// a user's keystrokes end up as). Builds the row's input if the paint
/// has not yet, exactly as the row's render does.
fn queue_set_pattern(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    shell: &Entity<Shell>,
    merchant: &str,
    value: &str,
) {
    let value = value.to_string();
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.queue_view.update(cx, |p, cx| {
                let input = p.queue_input(merchant, window, cx);
                input.update(cx, |i, cx| i.set_value(value, window, cx));
            });
        });
    });
}

/// The pattern text the merchant row's input holds.
fn queue_pattern(cx: &mut TestAppContext, shell: &Entity<Shell>, merchant: &str) -> String {
    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .row_input(merchant)
            .map(|i| i.read(cx).value().to_string())
            .unwrap_or_default()
    })
}

/// 006 T2: open the merchant row's Edit rule popover — hover the row to
/// reveal its actions, then click the pencil (the Rules page row-action
/// pattern: hover-revealed actions need the pointer over the line).
fn queue_open_rule_popover(cx: &mut TestAppContext, handle: AnyWindowHandle, merchant: &str) {
    let mut window = VisualTestContext::from_window(handle, cx);
    let row = bounds(cx, handle, format!("queue:row:{merchant}"));
    window.simulate_mouse_move(row.center(), None, Modifiers::default());
    cx.run_until_parked();
    draw_frame(cx, handle);
    click(cx, handle, format!("queue:rule-btn:{merchant}"));
}

/// Click the merchant row's regex switch — 006 T2: it lives in the Edit
/// rule popover, so that opens first.
fn queue_toggle_regex(cx: &mut TestAppContext, handle: AnyWindowHandle, merchant: &str) {
    queue_open_rule_popover(cx, handle, merchant);
    click(cx, handle, format!("queue:regex-switch:{merchant}"));
}

/// 3.95: the row's pattern input is blank and its placeholder is the
/// merchant — blank visibly means "use the merchant".
#[gpui::test]
fn the_row_rule_input_carries_the_merchant_as_placeholder(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    cx.run_until_parked();
    draw_frame(cx, handle);
    let merchant = cx.update(|cx| {
        shell.read(cx).queue_view.read(cx).groups[0]
            .merchant
            .clone()
    });
    cx.update(|cx| {
        let input = shell
            .read(cx)
            .queue_view
            .read(cx)
            .row_input(&merchant)
            .expect("the visible row built its pattern input");
        let state = input.read(cx);
        assert_eq!(
            state.presentation().placeholder().to_string(),
            merchant,
            "the placeholder is the merchant name"
        );
        assert!(state.value().is_empty(), "the input starts blank");
    });
}

/// 3.95: type a pattern, pick a category, click Categorize — the rule is
/// the typed pattern, not the merchant, and it is there on the Rules
/// page.
#[gpui::test]
fn a_written_pattern_categorizes_the_group_through_a_rule(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let child = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    let (merchant, before) = cx.update(|cx| top_group(&shell, cx));

    queue_set_pattern(cx, handle, &shell, &merchant, "BEAN");
    queue_pick(cx, handle, &shell, &merchant, child);
    queue_categorize(cx, handle, &shell, merchant.clone());
    let gone = merchant.clone();
    let shell_for_gone = shell.clone();
    // The write's report: the carried counts land in the snapshot in the
    // same step that defers the other sections (017 AC4), so the Rules
    // visit below catches up for real.
    wait_until(cx, "queue group gone", move |cx| {
        let s = shell_for_gone.read(cx);
        !s.catalog.read(cx).snap.uses.is_empty()
            && s.queue_view
                .read(cx)
                .groups
                .iter()
                .all(|g| g.merchant != gone)
    });
    // 017 AC4: the rule and the category counts wait for a page to be
    // shown — visiting the Rules page runs the categorize's catch-up.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_until(cx, "the BEAN rule exists", |cx| {
        shell.read(cx).rules.iter().any(|r| r.pattern == "BEAN")
    });
    cx.update(|cx| {
        let rule = shell
            .read(cx)
            .rules
            .iter()
            .find(|r| r.pattern == "BEAN")
            .expect("the rule holds the typed pattern, not the merchant");
        assert!(!rule.is_regex, "a substring rule while the switch is off");
        let online = *shell.read(cx).cat_counts.get(&child).unwrap();
        assert!(online >= before, "{online} >= {before} categorized");
    });
    // The success toast names the rule it added.
    assert_eq!(
        cx.update(|cx| last_toast(&shell, cx)),
        Some((format!("Categorized {merchant} · rule: BEAN"), false)),
        "the toast names the pattern the user wrote"
    );
    // And it is on the Rules page, listed under its pattern.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    cx.run_until_parked();
    draw_frame(cx, handle);
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .rules
                .iter()
                .any(|r| r.pattern == "BEAN" && !r.is_regex),
            "the Rules page lists the BEAN rule"
        );
    });
}

/// 3.95: with the regex switch on the written pattern becomes a regex
/// rule, and the Rules page shows it as regex.
#[gpui::test]
fn the_regex_switch_makes_the_written_pattern_a_regex_rule(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let child = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    let (merchant, _) = cx.update(|cx| top_group(&shell, cx));

    queue_set_pattern(cx, handle, &shell, &merchant, r"^BEANERY");
    queue_toggle_regex(cx, handle, &merchant);
    queue_pick(cx, handle, &shell, &merchant, child);
    queue_categorize(cx, handle, &shell, merchant.clone());
    // The write's report (the carried counts landed) before the catch-up.
    let shell_written = shell.clone();
    wait_until(cx, "queue write landed", move |cx| {
        !shell_written.read(cx).catalog.read(cx).snap.uses.is_empty()
    });
    // 017 AC4: the rules section waits for a page to be shown — visiting
    // the Rules page runs the categorize's catch-up.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_until(cx, "the regex rule exists", |cx| {
        shell
            .read(cx)
            .rules
            .iter()
            .any(|r| r.pattern == "^BEANERY" && r.is_regex)
    });
    cx.update(|cx| {
        let rule = shell
            .read(cx)
            .rules
            .iter()
            .find(|r| r.pattern == "^BEANERY")
            .expect("the regex pattern was added as written");
        assert!(rule.is_regex, "the switch on means a regex rule");
    });
}

/// 3.95: Enter in the pattern input is the row's Categorize button.
#[gpui::test]
fn enter_in_the_rule_input_categorizes_the_group(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let child = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    let (merchant, _) = cx.update(|cx| top_group(&shell, cx));

    queue_set_pattern(cx, handle, &shell, &merchant, "BEAN");
    queue_pick(cx, handle, &shell, &merchant, child);
    // 006 T2: the pattern input lives in the Edit rule popover — open it,
    // or the focus lands on an entity with no painted element.
    queue_open_rule_popover(cx, handle, &merchant);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.queue_view.update(cx, |p, cx| {
                let input = p.row_input(&merchant).expect("the row built its input");
                window.focus(&input.read(cx).focus_handle(cx), cx);
            });
        });
    });
    cx.simulate_keystrokes(handle, "enter");
    // The write's report (the carried counts landed) before the catch-up.
    let shell_written = shell.clone();
    wait_until(cx, "queue write landed", move |cx| {
        !shell_written.read(cx).catalog.read(cx).snap.uses.is_empty()
    });
    // 017 AC4: the rules section waits for a page to be shown — visiting
    // the Rules page runs the categorize's catch-up.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_until(cx, "the BEAN rule exists", |cx| {
        shell.read(cx).rules.iter().any(|r| r.pattern == "BEAN")
    });
    assert!(
        cx.update(|cx| shell
            .read(cx)
            .rules
            .iter()
            .any(|r| r.pattern == "BEAN" && !r.is_regex)),
        "Enter added the typed pattern's rule"
    );
}

/// 3.95: a pattern that matches none of the group's rows is refused with
/// the error toast, adds no rule, and leaves the row — and its typed
/// text — for another try.
#[gpui::test]
fn a_pattern_matching_nothing_is_refused_and_keeps_the_row(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let child = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    let (merchant, _) = cx.update(|cx| top_group(&shell, cx));

    queue_set_pattern(cx, handle, &shell, &merchant, "NOTTHISTORE");
    queue_pick(cx, handle, &shell, &merchant, child);
    queue_categorize(cx, handle, &shell, merchant.clone());
    wait_until(cx, "the refusal toast", |cx| {
        last_toast(&shell, cx) == Some((format!("That rule doesn't match {merchant}"), true))
    });
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .queue_view
                .read(cx)
                .groups
                .iter()
                .any(|g| g.merchant == merchant),
            "the row stays in the queue"
        );
        assert!(
            !shell
                .read(cx)
                .rules
                .iter()
                .any(|r| r.pattern == "NOTTHISTORE"),
            "the refused write adds no rule"
        );
    });
    assert_eq!(
        queue_pattern(cx, &shell, &merchant),
        "NOTTHISTORE",
        "the input keeps its text"
    );
}

/// 006 T2: the row's pattern input and regex switch live in an Edit rule
/// popover — the pencil opens it, the pattern typed there is what
/// Categorize writes, and the toast names the rule.
#[gpui::test]
fn the_queue_rule_popover_sets_the_pattern(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    import_and_top_merchant(cx, handle, &shell);
    add_parent(cx, handle, &shell, "Shopping");
    add_child(cx, handle, &shell, "Online");
    let child = cx.update(|cx| find_child(&shell, cx, "Online").unwrap());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    let (merchant, _) = cx.update(|cx| top_group(&shell, cx));

    // The pencil opens the row's popover, and its content holds the
    // row's pattern input and the regex switch.
    queue_open_rule_popover(cx, handle, &merchant);
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:rule-input:{merchant}")),
        "the open popover paints the row's pattern input"
    );
    assert!(
        paints(cx, handle, format!("queue:regex-switch:{merchant}")),
        "the open popover paints the regex switch"
    );
    queue_set_pattern(cx, handle, &shell, &merchant, "BEAN");
    queue_pick(cx, handle, &shell, &merchant, child);
    queue_categorize(cx, handle, &shell, merchant.clone());
    wait_until(cx, "the toast names the popover's rule", |cx| {
        last_toast(&shell, cx) == Some((format!("Categorized {merchant} · rule: BEAN"), false))
    });
}

/// 3.19: synthetic queue data — `groups` merchant groups of two uncategorized
/// transactions each, plus one parent/child pair to categorize onto.
/// 011 T2: `pub(super)` so the queue perf test seeds the same world.
pub(super) fn seed_queue_thousands(conn: &financi_db::rusqlite::Connection, groups: usize) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let food = financi_db::categories::create_parent(conn, "Food", CategoryKind::Expense).unwrap();
    financi_db::categories::create_child(conn, food, "Groceries").unwrap();
    for i in 0..groups {
        for n in 0..2 {
            conn.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents, description_raw)
                 VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-01', -1000, ?5)",
                (
                    acct,
                    import,
                    (i * 2 + n) as i64,
                    format!("queue-hash-{i}-{n}"),
                    format!("QUEUE MERCHANT {i:04}"),
                ),
            )
            .unwrap();
        }
    }
}

/// The queue snapshot length — current on any page, since a hidden page
/// defers applying (3.83).
pub(super) fn queue_len(shell: &Entity<Shell>, cx: &App) -> usize {
    shell.read(cx).catalog.read(cx).snap.queue.len()
}

/// 3.19: with thousands of merchant groups the To-categorize page must still
/// render, building only the visible rows — and only pickers for those.
#[gpui::test]
fn the_queue_page_builds_only_the_visible_rows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(
            p.rows_built.get() > 0 && p.rows_built.get() < 100,
            "the queue built {} rows of 2000 — it must render a window",
            p.rows_built.get()
        );
        // 3.19: pickers come with the rows that rendered, not one per group.
        assert!(
            p.picker_count() < 100,
            "{} pickers for a {}-row window — pickers must be built per visible row",
            p.picker_count(),
            p.rows_built.get()
        );
        assert!(
            p.has_picker("QUEUE MERCHANT 0000"),
            "the first visible row has a picker"
        );
        assert!(
            !p.has_picker("QUEUE MERCHANT 1999"),
            "the last group is off-screen, so it must not have a picker"
        );
    });
}

/// 3.26: the queue list shows an always-visible scrollbar inside its right
/// edge while the groups overflow, and the rows keep clear of the gutter.
#[gpui::test]
fn the_queue_list_shows_a_scrollbar_while_it_overflows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 60));
    wait_until(cx, "60 queue groups", |cx| queue_len(&shell, cx) == 60);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 60
    });
    resize_and_draw(cx, handle, 900., 560.);

    let list = bounds(cx, handle, "queue:list");
    let bar = bounds(cx, handle, "queue:list-vscrollbar");
    assert_eq!(f32::from(bar.size.width), 16.0, "the gutter's width");
    assert!(
        f32::from(bar.left()) >= f32::from(list.left())
            && f32::from(bar.right()) <= f32::from(list.right()) + 1.0
            && f32::from(bar.top()) >= f32::from(list.top()) - 1.0
            && f32::from(bar.bottom()) <= f32::from(list.bottom()) + 1.0,
        "the bar sits inside the list's bounds: {bar:?} in {list:?}"
    );
    let max = cx.update(|cx| shell.read(cx).queue_view.read(cx).scroll.max_offset().y);
    assert!(f32::from(max) > 0., "60 groups overflow a 560-high window");
    // The content reserves the gutter: the first row's right edge stops at
    // the bar, so the rule hint and the button never sit under it.
    let row = bounds(cx, handle, "queue:row:QUEUE MERCHANT 0000");
    assert!(
        f32::from(row.right()) <= f32::from(bar.left()) + 1.0,
        "row right {} vs bar left {}",
        f32::from(row.right()),
        f32::from(bar.left())
    );
}

/// 3.26: a queue that fits needs no scrollbar (the base paints nothing when
/// there is nothing to scroll), and scrolling the list moves the rows and
/// survives an unrelated redraw.
#[gpui::test]
fn the_queue_scrollbar_tracks_the_list_and_holds_its_offset(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 60));
    wait_until(cx, "60 queue groups", |cx| queue_len(&shell, cx) == 60);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 60
    });
    resize_and_draw(cx, handle, 900., 560.);
    // Row 7 stays on both sides of the scroll (row 0 leaves the window).
    let row = bounds(cx, handle, "queue:row:QUEUE MERCHANT 0007");

    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .scroll
            .set_offset(point(px(0.), px(-120.)));
    });
    draw_frame(cx, handle);
    let moved = bounds(cx, handle, "queue:row:QUEUE MERCHANT 0007");
    assert!(
        (f32::from(moved.origin.y) - (f32::from(row.origin.y) - 120.0)).abs() < 1.0,
        "the rows scrolled up with the bar"
    );
    // An unrelated redraw must not reset the offset.
    cx.update(|cx| shell.update(cx, |_, cx| cx.notify()));
    draw_frame(cx, handle);
    let held = bounds(cx, handle, "queue:row:QUEUE MERCHANT 0007");
    assert_eq!(f32::from(held.origin.y), f32::from(moved.origin.y));
    let off = cx.update(|cx| shell.read(cx).queue_view.read(cx).scroll.offset().y);
    assert_eq!(f32::from(off), -120.0);
}

/// 3.26: with everything visible there is nothing to scroll, so the list
/// shows no thumb.
#[gpui::test]
fn the_queue_list_shows_no_scrollbar_when_it_fits(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    resize_and_draw(cx, handle, 900., 560.);
    let max = cx.update(|cx| shell.read(cx).queue_view.read(cx).scroll.max_offset().y);
    assert_eq!(f32::from(max), 0.0, "3 groups fit, so nothing scrolls");
}

/// 3.19: categorizing still works with a long queue — drive the same
/// `categorize_merchant` call the row's button makes for the group at the
/// very bottom, and its rows leave the queue behind a rule.
#[gpui::test]
fn a_queue_group_at_the_very_bottom_can_still_be_categorized(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    let last = cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        p.groups
            .last()
            .expect("queue has a bottom")
            .merchant
            .clone()
    });
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    queue_pick(cx, handle, &shell, &last, child);
    queue_categorize(cx, handle, &shell, last.clone());
    let gone = last.clone();
    let shell_for_gone = shell.clone();
    // 3.84: the group leaves the list in the click's frame, so "gone" no
    // longer means "written" — wait for the write's report: the carried
    // counts land in the snapshot in the same step that defers the other
    // sections (017 AC4), so the Rules visit below catches up for real.
    wait_until(cx, "bottom queue group gone", move |cx| {
        let s = shell_for_gone.read(cx);
        !s.catalog.read(cx).snap.uses.is_empty()
            && s.queue_view
                .read(cx)
                .groups
                .iter()
                .all(|g| g.merchant != gone)
    });
    // 017 AC4: the counts and the rule wait for a page to be shown —
    // visiting the Rules page runs the categorize's catch-up.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let pattern = last.clone();
    let shell_caught = shell.clone();
    wait_until(cx, "bottom queue group categorized", move |cx| {
        let s = shell_caught.read(cx);
        s.cat_counts.get(&child).copied().unwrap_or(0) == 2
            && s.rules.iter().any(|r| r.pattern == pattern)
    });
    cx.update(|cx| {
        let s = shell.read(cx);
        assert_eq!(
            s.cat_counts.get(&child).copied().unwrap_or(0),
            2,
            "both rows of the bottom group are categorized"
        );
        assert!(
            s.rules.iter().any(|r| r.pattern == last),
            "a rule was created for the bottom merchant"
        );
        assert!(
            s.queue_view.read(cx).rows_built.get() < 100,
            "still windowed after categorizing"
        );
    });
}

/// 3.21: the To-categorize queue keeps its scroll offset across frames and
/// across a plain refresh, so the bottom of a thousands-group queue stays
/// reachable once scrolled to (the same bug as the tree: a per-render
/// scroll handle reset the offset to 0 every frame).
#[gpui::test]
fn the_queue_keeps_its_scroll_offset(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert_eq!(p.scroll.offset(), Point::default(), "starts unscrolled");
        assert_eq!(p.range.get().0, 0, "the first frame shows the top");
        // Jump straight to the bottom; layout clamps to the scroll max.
        p.scroll.set_offset(point(px(0.), px(-1_000_000.)));
    });
    draw_frame(cx, handle);
    let scrolled = cx.update(|cx| shell.read(cx).queue_view.read(cx).scroll.offset().y);
    cx.update(|cx| {
        let s = shell.read(cx);
        let p = s.queue_view.read(cx);
        assert!(scrolled < px(0.), "the queue is scrolled down");
        let (start, end) = p.range.get();
        assert!(
            start > 0,
            "the built window moved off the top (start {start})"
        );
        assert_eq!(
            end,
            p.groups.len(),
            "the built window reached the last group"
        );
        // Pickers come with the rows that rendered: the bottom group's
        // picker is there, a middle group that was never on screen isn't.
        assert!(
            p.has_picker("QUEUE MERCHANT 1999"),
            "the bottom group is on screen, so it has a picker"
        );
        assert!(
            !p.has_picker("QUEUE MERCHANT 1000"),
            "a middle group never scrolled into view, so it must not have a picker"
        );
        // 3.83: and pruning keeps the map the size of the window — the
        // picker the top row left behind is gone.
        assert!(
            !p.has_picker("QUEUE MERCHANT 0000"),
            "a picker scrolled a screenful past is pruned"
        );
        assert!(
            p.picker_count() < 100,
            "{} pickers after scrolling — pruning must bound the map",
            p.picker_count()
        );
    });
    // A refresh that doesn't replace the queue must not move the offset.
    cx.update(|cx| shell.update(cx, |_, cx| cx.notify()));
    draw_frame(cx, handle);
    cx.update(|cx| {
        let s = shell.read(cx);
        let p = s.queue_view.read(cx);
        assert_eq!(
            p.scroll.offset().y,
            scrolled,
            "the offset survived an unrelated notify"
        );
        assert_eq!(p.range.get().1, p.groups.len());
    });
}

/// 3.83: pickers track the rendered range. Scrolling a screenful past a row
/// retires its picker (and its subscription); scrolling back rebuilds one,
/// with the current category choices in it; and a picker holding a pick is
/// never dropped, however far its row scrolls.
#[gpui::test]
fn the_queue_prunes_pickers_as_its_window_moves(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    // Top of the list: the first row's picker exists and the map is small.
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(p.has_picker("QUEUE MERCHANT 0000"));
        assert!(p.picker_count() < 100);
    });
    // Scroll to the bottom and back to the top.
    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .scroll
            .set_offset(point(px(0.), px(-1_000_000.)));
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(
            !p.has_picker("QUEUE MERCHANT 0000"),
            "the top row's picker is pruned once its row stops being built"
        );
        assert!(
            p.has_picker("QUEUE MERCHANT 1999"),
            "the bottom row is on screen, so it has a picker"
        );
        assert!(
            p.picker_count() < 100,
            "{} pickers at the bottom — retention must stay bounded",
            p.picker_count()
        );
        // 3.34: subscriptions retire with their pickers, one per survivor.
        assert_eq!(p.picker_sub_count(), p.picker_count());
    });
    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .scroll
            .set_offset(Point::default());
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(
            p.has_picker("QUEUE MERCHANT 0000"),
            "scrolling back rebuilds the row's picker lazily"
        );
    });
    // The rebuilt picker offers the current categories: picking the queue's
    // only child category lands on its id value (3.59: the grouped items
    // carry the id, the label is the menu row).
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    queue_pick(cx, handle, &shell, "QUEUE MERCHANT 0000", child);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        let picker = p.picker("QUEUE MERCHANT 0000").expect("picker exists");
        assert_eq!(
            picker.read(cx).selected_value().copied(),
            Some(child),
            "the rebuilt picker holds the current category choices"
        );
    });
    // A pick is a pending action: far away as the row is, the picker with
    // an active selection survives the prune.
    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .scroll
            .set_offset(point(px(0.), px(-1_000_000.)));
    });
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(
            p.has_picker("QUEUE MERCHANT 0000"),
            "a picker with an active selection is never pruned mid-interaction"
        );
        assert_eq!(
            p.picker("QUEUE MERCHANT 0000")
                .unwrap()
                .read(cx)
                .selected_value()
                .copied(),
            Some(child),
            "the pick itself survives the scroll"
        );
    });
}

/// 011 T1: scrolling back and forth over the same rows costs nothing.
/// The rows within `QUEUE_PICKER_MARGIN` of the rendered range keep their
/// picker and pattern input, so after one warm-up cycle (which builds
/// every row either slice touches) a second down-and-back cycle creates
/// no new entities at all and hands back the very same picker handle.
#[gpui::test]
fn queue_scroll_back_and_forth_reuses_pickers(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    // Ten rows of scroll (40 px rows), well inside the one-screenful
    // keep margin, down and back — `steps` cycles of it.
    let cycle = |cx: &mut TestAppContext, steps: usize| {
        for _ in 0..steps {
            cx.update(|cx| {
                shell
                    .read(cx)
                    .queue_view
                    .read(cx)
                    .scroll
                    .set_offset(point(px(0.), px(-400.)));
            });
            draw_frame(cx, handle);
            cx.update(|cx| {
                shell
                    .read(cx)
                    .queue_view
                    .read(cx)
                    .scroll
                    .set_offset(Point::default());
            });
            draw_frame(cx, handle);
        }
    };
    // Warm-up: the first cycle builds the pickers of the rows the bottom
    // slice newly reveals; after it every row of both slices exists.
    cycle(cx, 1);
    let (created, first) = cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        (
            p.queue_entities_created.get(),
            p.picker("QUEUE MERCHANT 0000")
                .expect("the first row has a picker"),
        )
    });
    // The measured cycle: the same rows, painted again.
    cycle(cx, 2);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert_eq!(
            p.queue_entities_created.get(),
            created,
            "a scroll back and forth inside the keep margin must not \
             rebuild any picker or pattern input"
        );
        assert_eq!(
            p.picker("QUEUE MERCHANT 0000").expect("picker exists"),
            first,
            "the row's picker is the same entity as before the scroll"
        );
        assert!(
            p.picker_count() < 100,
            "{} pickers — retention must stay bounded",
            p.picker_count()
        );
    });
}

/// 011 T2: a pure scroll rebuilds neither the list's items nor its size
/// table. The page caches the pair behind the groups generation, so the
/// first queue frame builds exactly once (`DATALIST_SIZES_BUILT` is the
/// size-table build counter — items and sizes are built together inside
/// `DataListCache::get_or_build`) and wheel/repaint frames reuse it.
#[gpui::test]
fn queue_scroll_does_not_rebuild_items(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    let before = crate::ui::widgets::DATALIST_SIZES_BUILT.with(|c| c.get());
    // Showing the page renders it — one build of the items and the size
    // table for the 2 000 groups.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    assert_eq!(
        crate::ui::widgets::DATALIST_SIZES_BUILT.with(|c| c.get()) - before,
        1,
        "showing the queue builds the items and the size table exactly once"
    );
    // A real wheel over the list moves it…
    let at = viewport_centre(bounds(cx, handle, "queue:list"));
    wheel(cx, handle, at, 0., -400.);
    draw_frame(cx, handle);
    assert!(
        f32::from(cx.update(|cx| shell.read(cx).queue_view.read(cx).scroll.offset().y)) < 0.,
        "the list actually scrolled"
    );
    // …and an unrelated redraw follows: the groups did not change, so
    // neither frame rebuilt the items or the size table.
    cx.update(|cx| shell.update(cx, |_, cx| cx.notify()));
    draw_frame(cx, handle);
    assert_eq!(
        crate::ui::widgets::DATALIST_SIZES_BUILT.with(|c| c.get()),
        before + 1,
        "scroll and repaint frames must rebuild neither the items nor the sizes"
    );
}

/// 3.105: the To categorize buttons work after scrolling. The virtual
/// list calls its row closure once per frame to measure row 0, before
/// the visible pass; when the page treats that call as a paint pass,
/// its prune drops every un-picked picker below the viewport and the
/// visible rows get new picker entities every frame — the menu never
/// opens and a pick never lands. Scrolled to row 150 of a 300-merchant
/// queue, a visible row's picker must keep its entity across frames,
/// and pick + Categorize must work there and at the end of the list.
#[gpui::test]
fn a_scrolled_queue_row_keeps_its_picker_and_can_categorize(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 300));
    wait_until(cx, "300 queue groups", |cx| queue_len(&shell, cx) == 300);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    // Scroll so row 150 sits at the top of the viewport (40 px rows,
    // offset 20 px into the row so the window boundary is unambiguous).
    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .scroll
            .set_offset(point(px(0.), px(-6_020.)));
    });
    draw_frame(cx, handle);
    // A visible row's picker is the same entity across two frames.
    let merchant = "QUEUE MERCHANT 0152";
    let picker_id = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            shell
                .read(cx)
                .queue_view
                .read(cx)
                .picker(merchant)
                .expect("a visible row has a picker")
                .entity_id()
        })
    };
    let first = picker_id(cx);
    draw_frame(cx, handle);
    assert_eq!(
        first,
        picker_id(cx),
        "a visible row's picker keeps its entity across frames — a new \
         entity every frame means the menu never opens and picks die"
    );
    // A pick lands on that picker and enables the row's Categorize.
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    queue_pick(cx, handle, &shell, merchant, child);
    draw_frame(cx, handle);
    assert!(
        paints(
            cx,
            handle,
            format!("queue:categorize-state:{merchant}:enabled")
        ),
        "picking a subcategory enables the scrolled row's Categorize",
    );
    // The click adds the merchant's rule and removes the row.
    queue_categorize(cx, handle, &shell, merchant.to_string());
    let gone = merchant.to_string();
    let shell_for_gone = shell.clone();
    // The write's report: the carried counts land in the snapshot in the
    // same step that defers the other sections (017 AC4), so the Rules
    // visit below catches up for real — "gone" alone is the click's
    // optimistic frame and races the write.
    wait_until(cx, "scrolled queue group gone", move |cx| {
        let s = shell_for_gone.read(cx);
        !s.catalog.read(cx).snap.uses.is_empty()
            && s.queue_view
                .read(cx)
                .groups
                .iter()
                .all(|g| g.merchant != gone)
    });
    // 017 AC4: the rule waits for a page to be shown — a Rules visit runs
    // the catch-up, then back to the queue for the end-of-list pass.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_until(cx, "scrolled row's rule landed", |cx| {
        shell
            .read(cx)
            .rules
            .iter()
            .any(|r| r.pattern == "QUEUE MERCHANT 0152")
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    // The same at the end of the list: the last row's picker is stable
    // across frames, picks, and categorizes.
    cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .scroll
            .set_offset(point(px(0.), px(-1_000_000.)));
    });
    draw_frame(cx, handle);
    let last = "QUEUE MERCHANT 0299";
    let picker_id = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            shell
                .read(cx)
                .queue_view
                .read(cx)
                .picker(last)
                .expect("the last row is visible at the bottom")
                .entity_id()
        })
    };
    let first = picker_id(cx);
    draw_frame(cx, handle);
    assert_eq!(
        first,
        picker_id(cx),
        "the last row's picker keeps its entity across frames"
    );
    queue_pick(cx, handle, &shell, last, child);
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:categorize-state:{last}:enabled")),
        "picking a subcategory enables the last row's Categorize",
    );
    // 017 AC4: the write's report is "the carried counts landed" — this
    // categorize's new rule adds a `uses` entry on top of the first one,
    // so the Rules visit below catches up for real.
    let uses_before = cx.update(|cx| shell.read(cx).catalog.read(cx).snap.uses.len());
    queue_categorize(cx, handle, &shell, last.to_string());
    let gone = last.to_string();
    let shell_for_gone = shell.clone();
    wait_until(cx, "last queue group gone", move |cx| {
        let s = shell_for_gone.read(cx);
        s.catalog.read(cx).snap.uses.len() > uses_before
            && s.queue_view
                .read(cx)
                .groups
                .iter()
                .all(|g| g.merchant != gone)
    });
    // 017 AC4: the Rules visit runs the catch-up that lands the rule.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_until(cx, "last queue group categorized", |cx| {
        shell
            .read(cx)
            .rules
            .iter()
            .any(|r| r.pattern == "QUEUE MERCHANT 0299")
    });
}

/// H4: exact-page scrolls. Scrolling to the offset where the previous
/// pass ended makes the built ids continue with no break (PageDown at a
/// viewport height that's a multiple of the 40 px row); the old sequence
/// heuristic only reset the paint window on a break, so window and picker
/// map grew with every page. The exact pass range from
/// `DataList::on_pass` moves the window page to page instead, and the
/// map stays the size of the visible slice.
#[gpui::test]
fn exact_page_scrolls_move_the_window_instead_of_growing_it(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    // Walk down twenty exact pages: each offset puts the row the previous
    // pass ended on right at the viewport top, so the new pass starts
    // exactly at the old pass's end.
    for page in 0..20 {
        let end = cx.update(|cx| {
            let p = shell.read(cx).queue_view.read(cx);
            let end = p.range.get().1;
            p.scroll.set_offset(point(px(0.), px(-(end as f32 * 40.))));
            end
        });
        draw_frame(cx, handle);
        cx.update(|cx| {
            let p = shell.read(cx).queue_view.read(cx);
            let (start, next_end) = p.range.get();
            assert_eq!(
                start, end,
                "page {page}: the ids continued at {end}, no break"
            );
            assert!(
                next_end > start && p.rows_built.get() < 100,
                "page {page}: the window is one screenful, not the walk ({start}..{next_end})",
            );
            assert!(
                p.picker_count() < 100,
                "page {page}: {} pickers after exact-page scrolls — the map must stay \
                 the size of the window",
                p.picker_count()
            );
        });
    }
    // Nothing walked past survives: the first page left the window
    // twenty screens ago.
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        assert!(
            !p.has_picker("QUEUE MERCHANT 0000"),
            "a picker an exact-page walk left behind is pruned"
        );
    });
}

/// H4 (direct): passes whose ids continue exactly at the previous
/// pass's end — the case the 3.91 review flagged, where nothing breaks
/// the sequence for the old heuristic to see. The harness lays out
/// before it paints, and measuring re-builds row 0, so even an exact
/// scrolled frame breaks the sequence in a test; the no-break walk can
/// only be driven through the pass hook itself. `note_paint_pass` takes
/// the exact range `DataList::on_pass` reports, so every pass moves the
/// prune window and the map stops growing with the walk.
#[gpui::test]
fn a_pass_that_continues_the_ids_still_moves_the_window(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 2_000));
    wait_until(cx, "2000 queue groups", |cx| queue_len(&shell, cx) == 2_000);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    draw_frame(cx, handle);
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        let window = p.range.get().1;
        assert!(
            p.has_picker("QUEUE MERCHANT 0000"),
            "the top page has pickers"
        );
        // Walk down the queue one exact page at a time: every pass
        // starts where the last ended, the ids continuing with no break.
        for page in 1.. {
            let lo = page * window;
            if lo + window > p.groups.len() {
                break;
            }
            p.note_paint_pass(lo..lo + window);
            p.prune_visible(cx);
            assert_eq!(
                p.rows_built.get(),
                window,
                "page {page}: a pass is one window"
            );
            assert!(
                p.picker_count() < 100,
                "page {page}: {} pickers — the map must stop growing with the walk",
                p.picker_count()
            );
        }
        assert!(
            !p.has_picker("QUEUE MERCHANT 0000"),
            "the top page's pickers are pruned even though the ids never broke"
        );
    });
}

/// 3.27: categorizing a queue group answers with a toast, and the toast is an
/// overlay — the top of the page paints in exactly the same place with a card
/// showing, where the old inline status line used to shift everything down.
#[gpui::test]
fn categorizing_a_queue_group_toasts_without_moving_the_page(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 4));
    wait_until(cx, "4 queue groups", |cx| queue_len(&shell, cx) == 4);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    // The toast-corner assertion below is in 1200 × 720 coordinates; pin
    // the window so the taller default can't make it pass vacuously.
    with_window(cx, handle, |window, cx| {
        window.resize(size(px(1200.), px(720.)));
        window.bounds_changed(cx);
    });
    draw_frame(cx, handle);
    let top = bounds(cx, handle, "queue:merchant-col:QUEUE MERCHANT 0000");
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());

    let merchant = "QUEUE MERCHANT 0001".to_string();
    queue_pick(cx, handle, &shell, &merchant, child);
    queue_categorize(cx, handle, &shell, merchant.clone());
    wait_until(cx, "toast up and queue shrinks", |cx| {
        !shell.read(cx).toasts.read(cx).is_empty()
            && shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    cx.update(|cx| {
        assert_eq!(
            last_toast(&shell, cx),
            Some((format!("Categorized {merchant}"), false))
        );
    });
    draw_frame(cx, handle);
    let after = bounds(cx, handle, "queue:merchant-col:QUEUE MERCHANT 0000");
    assert_eq!(
        after.origin, top.origin,
        "the page did not move while the toast shows"
    );
    let card = bounds(cx, handle, format!("toast:Categorized {merchant}"));
    assert!(
        card.center().x > px(550.) && card.center().y > px(360.),
        "the toast sits in the bottom-right of the 1200 × 720 window, at {card:?}"
    );
}

/// 3.16: every queue column, the category picker included, has a visible
/// heading above the rows — the picker's placeholder alone is not a label.
#[gpui::test]
fn the_queue_page_labels_its_columns(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    import_and_top_merchant(cx, handle, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    let mut window = VisualTestContext::from_window(handle, cx);
    cx.run_until_parked();
    draw_frame(cx, handle);
    // 3.91: the heading row belongs to the shared `DataList`, whose
    // heading selectors are `queue:heading:<column>`.
    for sel in [
        "queue:heading:Merchant",
        "queue:heading:Total",
        "queue:heading:Category",
    ] {
        assert!(
            window.debug_bounds(sel).is_some(),
            "the queue paints the column heading {sel:?}"
        );
    }
    // 006 T1: Transactions and Dates are gone — the count rides in the
    // Merchant cell and the dates live in its tooltip — and the 32 px
    // Categorize column is an untitled icon column. 006 T2: the Rule
    // column is gone too — the row's rule now opens from its Edit rule
    // row action.
    for sel in [
        "queue:heading:Transactions",
        "queue:heading:Dates",
        "queue:heading:Categorize",
        "queue:heading:Rule",
    ] {
        assert!(
            window.debug_bounds(sel).is_none(),
            "the queue no longer paints the column heading {sel:?}"
        );
    }
}

/// The heading row reserves the same tail as the rows (picker + Categorize
/// button) and shares the QUEUE_*_W column widths, so every heading sits
/// over its own column — measured at the 1200 × 720 minimum window, where
/// a row just fits (3.16, extended for 3.22).
#[gpui::test]
fn the_queue_category_heading_sits_over_the_picker_column(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        seed_all_time(conn);
    });
    let (merchant, _, _) = import_and_top_merchant(cx, handle, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    cx.run_until_parked();
    with_window(cx, handle, |window, cx| {
        window.resize(size(px(1200.), px(720.)));
        window.bounds_changed(cx);
    });
    let mut window = VisualTestContext::from_window(handle, cx);
    cx.run_until_parked();
    draw_frame(cx, handle);
    for (label, sel) in [
        ("Merchant", format!("queue:merchant-col:{merchant}")),
        ("Total", format!("queue:total-col:{merchant}")),
        ("Category", format!("queue:picker-col:{merchant}")),
    ] {
        let heading = bounds(cx, handle, format!("queue:heading:{label}"));
        let column = bounds(cx, handle, sel);
        assert!(
            (heading.origin.x - column.origin.x).abs() < px(1.),
            "the {label:?} heading starts where its column starts: \
             heading x {}, column x {}",
            heading.origin.x,
            column.origin.x
        );
    }
    let heading = window
        .debug_bounds("queue:heading:Category")
        .expect("the queue paints a Category heading");
    let picker = bounds(cx, handle, format!("queue:picker-col:{merchant}"));
    assert!(
        (heading.size.width - picker.size.width).abs() < px(1.),
        "the Category heading is as wide as the picker column: \
         heading w {}, picker w {}",
        heading.size.width,
        picker.size.width
    );
    // 006 T2: the Rule column is gone — its pattern input and regex
    // switch live in the Edit rule popover now.
    assert!(
        !paints(cx, handle, format!("queue:rule-col:{merchant}")),
        "the row paints no Rule cell"
    );
    assert!(
        heading.origin.y < picker.origin.y,
        "the heading is above the rows: heading y {}, picker y {}",
        heading.origin.y,
        picker.origin.y
    );
}

/// The queue rows for the 1200 × 720 fit test: the first merchant's name is
/// exactly 120 characters, the others are ordinary ones.
const QUEUE_FIT_MERCHANTS: [&str; 3] = [
    "LONG MERCHANT NAME THAT WILL NOT FIT THE QUEUE COLUMN AT MINIMUM WINDOW SIZE SO IT MUST TRUNCATE AND SHOW FULL TEXT IN A",
    "CORNER CAFE",
    "TRANSIT FARE",
];

/// One uncategorized group per name in [`QUEUE_FIT_MERCHANTS`].
fn seed_queue_fit(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    for (i, name) in QUEUE_FIT_MERCHANTS.iter().enumerate() {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents, description_raw)
             VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-01', -123456, ?5)",
            (
                acct,
                import,
                i as i64,
                format!("fit-hash-{i}"),
                name.to_string(),
            ),
        )
        .unwrap();
    }
}

/// 3.22: at the 1200 × 720 minimum window every queue row keeps its category
/// picker and Categorize button fully inside the page; a 120-character
/// merchant name truncates with its full text in a hover tooltip, and the
/// Merchant cell's count (006 T1: the old Transactions column, folded in)
/// is still the bare number.
#[gpui::test]
fn the_queue_fits_the_minimum_window(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_queue_fit);
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    cx.run_until_parked();
    with_window(cx, handle, |window, cx| {
        window.resize(size(px(1200.), px(720.)));
        window.bounds_changed(cx);
    });
    let mut window = VisualTestContext::from_window(handle, cx);
    cx.run_until_parked();
    draw_frame(cx, handle);

    // The row's right edge — its Categorize button — ends inside the page
    // for every row, and so does the picker next to it.
    let page_right = px(1200. - PAGE_PAD);
    for m in QUEUE_FIT_MERCHANTS {
        for (what, sel) in [
            // 006 T2: the rule controls left the row for the Edit rule
            // popover, so the row's tail is the picker and the button.
            ("category picker", format!("queue:picker-col:{m}")),
            ("Categorize button", format!("queue:categorize-col:{m}")),
        ] {
            let b = bounds(cx, handle, sel);
            assert!(
                b.origin.x + b.size.width <= page_right + px(1.),
                "the {what} of {m:?} ends at x {:?}, past the page edge {page_right:?}",
                b.origin.x + b.size.width,
            );
        }
    }

    // The 120-character name truncates: the Merchant cell is far narrower
    // than the full text needs at 14 px.
    let long = QUEUE_FIT_MERCHANTS[0];
    let cell = bounds(cx, handle, format!("queue:merchant-col:{long}"));
    let full_w = TEXT_SM_CHAR_PX * long.chars().count() as f32;
    assert!(
        cell.size.width < px(full_w / 2.),
        "the merchant name truncates: the cell is {:?} wide, the full text \
         needs about {full_w:?}",
        cell.size.width,
    );

    // The Merchant cell's count is the bare number, not "N transactions"
    // (006 T1: the selector rides on the count behind the name).
    assert!(
        paints(cx, handle, format!("queue:txns-text:{long}:1")),
        "the Merchant cell shows the bare count"
    );
    assert!(
        !paints(cx, handle, format!("queue:txns-text:{long}:1 transactions")),
        "the old \"N transactions\" text is gone"
    );

    // Hovering the truncated name shows the tooltip with the full text.
    assert!(
        !paints(cx, handle, format!("queue:merchant-tooltip:{long}")),
        "nothing hovers the row, so no tooltip is drawn yet"
    );
    let centre = point(
        cell.origin.x + cell.size.width / 2.,
        cell.origin.y + cell.size.height / 2.,
    );
    window.simulate_mouse_move(centre, None, Modifiers::default());
    // The tooltip appears after a 500 ms hover; the test clock is fake.
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:merchant-tooltip:{long}")),
        "hovering the truncated merchant name shows a tooltip with the full name",
    );
}

/// 006 T1: the Merchant tooltip carries the full merchant name (line 1)
/// and, muted on line 2, the transaction count and the date range through
/// `flow::date_range` — what the removed Transactions and Dates columns
/// showed. The detail line's debug selector records its text (the sidebar
/// path-tooltip pattern), so the test pins the exact line.
#[gpui::test]
fn the_queue_merchant_tooltip_shows_count_and_dates(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    cx.run_until_parked();
    draw_frame(cx, handle);
    let merchant = "QUEUE MERCHANT 0000".to_string();
    // The seeded group is two transactions both dated 2026-11-01; the
    // expected line is read from the page's own group, not hard-coded.
    let detail = cx.update(|cx| {
        let g = shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .find(|g| g.merchant == merchant)
            .expect("the seeded group");
        format!(
            "{} transactions · {}",
            crate::flow::count(g.count),
            crate::flow::date_range(&g.first_date, &g.last_date)
        )
    });
    assert_eq!(
        detail, "2 transactions · Nov 1, 2026",
        "the expected tooltip detail line"
    );
    // Hover the merchant cell; the tooltip appears after a 500 ms hover.
    let mut window = VisualTestContext::from_window(handle, cx);
    let cell = bounds(cx, handle, format!("queue:merchant-col:{merchant}"));
    window.simulate_mouse_move(
        point(
            cell.origin.x + cell.size.width / 2.,
            cell.origin.y + cell.size.height / 2.,
        ),
        None,
        Modifiers::default(),
    );
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:merchant-tooltip:{merchant}")),
        "hovering the merchant shows its tooltip",
    );
    assert!(
        paints(
            cx,
            handle,
            format!("queue:merchant-tooltip-detail:{merchant}:{detail}")
        ),
        "the tooltip carries the count and date range line {detail:?}",
    );
}

/// 3.34: the queue list lives in one bordered panel that fills the rest of
/// the page — the heading row and the rows both paint inside it, below the
/// header summary, and nothing sits loose on the page background.
#[gpui::test]
fn the_queue_list_paints_inside_one_panel(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    with_window(cx, handle, |window, cx| {
        window.resize(size(px(1200.), px(720.)));
        window.bounds_changed(cx);
    });
    let mut window = VisualTestContext::from_window(handle, cx);
    cx.run_until_parked();
    draw_frame(cx, handle);
    let panel = window
        .debug_bounds("queue:panel")
        .expect("the queue page paints one bordered panel");
    // The panel fits a 1200 × 720 window (the size just set above).
    assert!(
        panel.origin.x >= px(0.)
            && panel.origin.y >= px(0.)
            && panel.origin.x + panel.size.width <= px(1200.) + px(1.)
            && panel.origin.y + panel.size.height <= px(720.) + px(1.),
        "the panel fits the window: {panel:?}",
    );
    // The heading row and the first queue row paint inside the panel, with
    // the heading above the rows.
    let heading = window
        .debug_bounds("queue:heading:Merchant")
        .expect("the panel's heading row paints");
    let row = bounds(cx, handle, "queue:row:QUEUE MERCHANT 0000");
    assert!(
        heading.origin.x >= panel.origin.x
            && heading.origin.y >= panel.origin.y
            && row.origin.x >= panel.origin.x
            && row.origin.y + row.size.height <= panel.origin.y + panel.size.height + px(1.),
        "the heading {heading:?} and the row {row:?} sit inside the panel {panel:?}",
    );
    assert!(
        heading.origin.y < row.origin.y,
        "the heading is above the rows: heading y {}, row y {}",
        heading.origin.y,
        row.origin.y,
    );
}

/// 3.34: the header carries a muted summary with both counts — transactions
/// and merchants — through `flow::count`.
#[gpui::test]
fn the_queue_header_summarizes_transactions_and_merchants(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    let txns = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .map(|g| g.count)
            .sum::<i64>()
    });
    assert_eq!(txns, 6, "3 groups of 2 transactions each");
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "queue:summary:6 transactions · 3 merchants"),
        "the header shows the muted \"6 transactions · 3 merchants\" summary",
    );
}

/// 3.34: a row's Categorize button mirrors its picker — disabled with no
/// pick, enabled once the row's picker holds a category — while rows without
/// a pick stay disabled.
#[gpui::test]
fn the_queue_categorize_button_waits_for_its_picker(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    cx.run_until_parked();
    draw_frame(cx, handle);
    let merchant = "QUEUE MERCHANT 0000".to_string();
    assert!(
        paints(
            cx,
            handle,
            format!("queue:categorize-state:{merchant}:disabled")
        ),
        "with no pick the row's Categorize is disabled",
    );
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    queue_pick(cx, handle, &shell, &merchant, child);
    draw_frame(cx, handle);
    assert!(
        paints(
            cx,
            handle,
            format!("queue:categorize-state:{merchant}:enabled")
        ),
        "after picking a category the row's Categorize is enabled",
    );
    assert!(
        !paints(
            cx,
            handle,
            format!("queue:categorize-state:{merchant}:disabled")
        ),
        "the disabled variant is gone",
    );
    assert!(
        paints(
            cx,
            handle,
            "queue:categorize-state:QUEUE MERCHANT 0001:disabled"
        ),
        "a row whose picker has no pick stays disabled",
    );
}

/// 3.83: Escape on the To-categorize page is the page's own `Cancel`, and
/// the queue's one transient is its error banner: the first press clears
/// it, and the consumed keystroke must not reach the dashboard drill.
/// With nothing left the keystroke no longer means anything here — 3.82
/// moved the drill-clearing Escape onto the Dashboard page itself, so the
/// drill waits for an Escape *there*.
#[gpui::test]
fn escape_on_the_queue_page_clears_the_error_then_propagates(cx: &mut TestAppContext) {
    // `seed_chart_rows` leaves one uncategorized row ("Mystery Vendor"),
    // so the queue has a group to fail on, and the chart has rows to drill.
    let (handle, shell) = open_shell(cx, seed_chart_rows);
    wait_until(cx, "chart rows load", |cx| {
        dash(cx, &shell).read(cx).chart_rows.len() == 3
    });
    // Drill the dashboard chart first: the drill lives on the dashboard
    // page entity and survives the page switch, so it waits here for the
    // last Escape.
    let food = cx.update(|cx| top_category_id(&shell, cx, "Food"));
    click_chart_legend(cx, handle, &shell, Some(food));
    wait_until(cx, "drilled into Food", |cx| {
        dash(cx, &shell).read(cx).filter.chart_parent == Some(food)
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue populated", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    draw_frame(cx, handle);
    // The banner's real trigger: Categorize with no pick in the row.
    queue_categorize(cx, handle, &shell, "Mystery Vendor".to_string());
    draw_frame(cx, handle);
    assert!(
        paints(
            cx,
            handle,
            "queue:error:Choose a category for this merchant first."
        ),
        "the refused categorize raises the error banner"
    );

    // Actions dispatch along the focus path, so focus the page root —
    // what showing the page does for a user (see the 3.80 Imports test).
    let root = cx.update(|cx| shell.read(cx).queue_view.read(cx).focus.clone());
    with_window(cx, handle, |window, cx| window.focus(&root, cx));

    // 1. The first Escape closes the banner; the drill keeps its drill.
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(
            shell.read(cx).queue_view.read(cx).error.is_none(),
            "Escape cleared the error banner"
        );
        assert_eq!(
            dash(cx, &shell).read_with(cx, |d, _| d.filter.chart_parent),
            Some(food),
            "the consumed Escape did not clear the drill"
        );
    });
    draw_frame(cx, handle);
    assert!(
        !paints(
            cx,
            handle,
            "queue:error:Choose a category for this merchant first."
        ),
        "the banner is gone from the page"
    );

    // 2. With nothing open the keystroke means nothing here: the pages
    // keep their own Escapes now (3.82), so the drill survives one
    // pressed on the queue. Visit the dashboard and press it once —
    // Escape still means *clear* on the page that owns the drill.
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            dash(cx, &shell).read_with(cx, |d, _| d.filter.chart_parent),
            Some(food),
            "Escape on the queue page leaves the drill alone"
        );
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    let dash_root = cx.update(|cx| dash(cx, &shell).read(cx).focus.clone());
    with_window(cx, handle, |window, cx| window.focus(&dash_root, cx));
    cx.simulate_keystrokes(handle, "escape");
    wait_until(cx, "drill and legend selection cleared", |cx| {
        dash(cx, &shell).read(cx).filter.chart_parent.is_none()
            && dash(cx, &shell).read(cx).filter.legend_selection.is_none()
    });
}

/// 017 AC2/AC4: the Categorize takes the fresh rule-use counts off its
/// own write — they land in the snapshot with no query of their own, and
/// the rules section is not reloaded at all until a page is shown. The
/// catch-up visit then mirrors the new rule with the same count. The same
/// pin for the Rules page's add path is
/// `rules::the_added_rule_carries_its_uses_count_from_the_write`.
// Reads the debug-only query log (3.77), so debug-only.
#[cfg(debug_assertions)]
#[gpui::test]
fn the_queue_categorize_reload_takes_the_counts_from_the_write(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    let merchant = cx.update(|cx| {
        shell.read(cx).queue_view.read(cx).groups[0]
            .merchant
            .clone()
    });
    queue_pick(cx, handle, &shell, &merchant, child);

    // Count only the categorize's own write and reload.
    shell.update(cx, |s, _| s.db.query_log().clear());
    queue_categorize(cx, handle, &shell, merchant.clone());
    let gone = merchant.clone();
    let shell_counts = shell.clone();
    wait_until(cx, "the write's counts landed in the snapshot", move |cx| {
        shell_counts
            .read(cx)
            .catalog
            .read(cx)
            .snap
            .uses
            .values()
            .sum::<usize>()
            == 2
            && shell_counts
                .read(cx)
                .queue_view
                .read(cx)
                .groups
                .iter()
                .all(|g| g.merchant != gone)
    });

    let names = cx.update(|cx| shell.read(cx).db.query_log().names());
    assert!(
        !names.contains(&"rule_use_stats".to_string()),
        "the categorize carried its counts, so nothing scanned: {names:?}"
    );
    assert!(
        !names.contains(&"list_rules".to_string()),
        "017 AC4: the rules section waits for a page to be shown: {names:?}"
    );

    // The catch-up: showing the Rules page reloads the rules section,
    // and the new rule shows with the count the write carried.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let pattern = merchant.clone();
    let shell_rules = shell.clone();
    wait_until(cx, "the catch-up mirrored the new rule", move |cx| {
        shell_rules
            .read(cx)
            .rules
            .iter()
            .any(|r| r.pattern == pattern)
    });
    cx.update(|cx| {
        let id = shell
            .read(cx)
            .rules
            .iter()
            .find(|r| r.pattern == merchant)
            .map(|r| r.id)
            .unwrap();
        assert_eq!(
            shell.read(cx).catalog.read(cx).snap.uses.get(&id).copied(),
            Some(2),
            "the group's two rows still count for the new rule after the catch-up"
        );
    });
}

// -------------------------------------- 018: keyboard focus and type-to-pick

/// 018 AC1: the queue opens with the first row focused (the focused row
/// paints `queue:row-focus:<merchant>`), and ↑/↓ — and j/k — move the
/// focus, clamped at both ends.
#[gpui::test]
fn queue_arrow_keys_move_focus(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 5));
    wait_until(cx, "5 queue groups", |cx| queue_len(&shell, cx) == 5);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 5
    });
    draw_frame(cx, handle);
    let m = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .map(|g| g.merchant.clone())
            .collect::<Vec<_>>()
    });
    // Focus the page root — what showing the page does for a user.
    let root = cx.update(|cx| shell.read(cx).queue_view.read(cx).focus.clone());
    with_window(cx, handle, |window, cx| window.focus(&root, cx));
    let focused = |cx: &mut TestAppContext, ix: usize| {
        draw_frame(cx, handle);
        assert!(
            paints(cx, handle, format!("queue:row-focus:{}", m[ix])),
            "row {ix} paints focused"
        );
    };
    focused(cx, 0); // the page opened on the first row
    cx.simulate_keystrokes(handle, "down");
    focused(cx, 1);
    cx.simulate_keystrokes(handle, "j");
    focused(cx, 2);
    cx.simulate_keystrokes(handle, "up");
    focused(cx, 1);
    cx.simulate_keystrokes(handle, "k");
    focused(cx, 0);
    // Clamped at the ends: one more up stays on the first row.
    cx.simulate_keystrokes(handle, "up");
    focused(cx, 0);
}

/// 018 AC1: the focus stays scrolled into view — 50 rows down a 200-row
/// queue, the focused row paints its selector. Rows outside the viewport
/// are virtualized away and paint nothing, so this only passes because
/// `move_focus` scrolls the row in.
#[gpui::test]
fn queue_arrow_keys_move_focus_scrolls_into_view(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 200));
    wait_until(cx, "200 queue groups", |cx| queue_len(&shell, cx) == 200);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 200
    });
    draw_frame(cx, handle);
    let m = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .map(|g| g.merchant.clone())
            .collect::<Vec<_>>()
    });
    // Focus the page root — what showing the page does for a user.
    let root = cx.update(|cx| shell.read(cx).queue_view.read(cx).focus.clone());
    with_window(cx, handle, |window, cx| window.focus(&root, cx));
    for _ in 0..50 {
        cx.simulate_keystrokes(handle, "down");
    }
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:row-focus:{}", m[50])),
        "row 50 paints focused — scrolled into the viewport"
    );
}

/// 018 AC2: typing letters on the focused row sets the first matching
/// category on that row's picker; Enter categorizes the row at once and
/// the focus moves on to the next row.
#[gpui::test]
fn queue_typing_picks_and_enter_categorizes_then_moves_on(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    draw_frame(cx, handle);
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    let m = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .map(|g| g.merchant.clone())
            .collect::<Vec<_>>()
    });
    let root = cx.update(|cx| shell.read(cx).queue_view.read(cx).focus.clone());
    with_window(cx, handle, |window, cx| window.focus(&root, cx));
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:row-focus:{}", m[0])),
        "the first row opens focused"
    );

    // Typing the category name sets the focused row's pick.
    {
        let mut window = VisualTestContext::from_window(handle, cx);
        window.simulate_input("gro");
    }
    draw_frame(cx, handle);
    let picked = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .picker(&m[0])
            .expect("the row has a picker")
            .read(cx)
            .selected_value()
            .copied()
    });
    assert_eq!(
        picked,
        Some(child),
        "typing \"gro\" picked Food › Groceries"
    );

    // Enter categorizes the row and the focus moves on.
    cx.simulate_keystrokes(handle, "enter");
    let still = shell.clone();
    let gone = m[0].clone();
    wait_until(cx, "the categorized merchant left the queue", move |cx| {
        still
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .all(|g| g.merchant != gone)
    });
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:row-focus:{}", m[1])),
        "the focus moved to the next row"
    );
}

/// 018 AC3: ticking three rows' checkboxes replaces the heading with the
/// bulk bar ("N selected"); picking a category and clicking Categorize
/// writes one merchant-name rule per merchant in one call, empties the
/// queue and answers with one toast.
#[gpui::test]
fn queue_bulk_categorize_three_merchants(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());

    // Tick all three rows' checkboxes.
    for i in 0..3 {
        click(
            cx,
            handle,
            format!("checkbox:queue-sel-QUEUE MERCHANT {i:04}"),
        );
    }
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "queue:bulk-bar"),
        "the bulk bar replaces the heading"
    );
    assert!(
        paints(cx, handle, "queue:bulk-count:3"),
        "the bar counts the selection: 3 selected"
    );

    // Pick the category in the bar's picker, as the popup's Confirm would.
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.queue_view.update(cx, |p, cx| {
                let target = p.bulk_target.clone().expect("the bar builds its picker");
                target.update(cx, |sel, cx| sel.set_selected_value(&child, window, cx));
                cx.notify();
            });
        });
    });
    click(cx, handle, "queue:bulk-categorize");

    // The one write empties the queue, and one toast reports it.
    wait_until(cx, "the queue is empty", |cx| queue_len(&shell, cx) == 0);
    assert_eq!(
        cx.update(|cx| last_toast(&shell, cx)),
        Some(("Categorized 3 merchants".to_string(), false)),
        "one toast for the whole bulk write"
    );

    // One rule per merchant, pattern = the merchant's own name, read
    // straight off the seeded connection through the worker.
    let db = cx.update(|cx| shell.read(cx).db.clone());
    let patterns = block_on(db.call(move |c| {
        let mut stmt = c.prepare("SELECT pattern FROM category_rules ORDER BY pattern")?;
        stmt.query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, financi_db::rusqlite::Error>>()
    }))
    .expect("the query job ran")
    .expect("the rules query");
    let want: Vec<String> = (0..3).map(|i| format!("QUEUE MERCHANT {i:04}")).collect();
    assert_eq!(patterns, want, "one merchant-name rule per merchant");
}

/// 018 AC4: Shift+↑/↓ moves the focus like ↑/↓ and extends the checked
/// range from the old focused row to the new one — extend, never uncheck.
/// Escape clears the selection (and with it the bulk bar).
#[gpui::test]
fn queue_shift_arrows_extend_selection(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 5));
    wait_until(cx, "5 queue groups", |cx| queue_len(&shell, cx) == 5);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 5
    });
    draw_frame(cx, handle);
    let m = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .map(|g| g.merchant.clone())
            .collect::<Vec<_>>()
    });
    // Focus the page root — what showing the page does for a user.
    let root = cx.update(|cx| shell.read(cx).queue_view.read(cx).focus.clone());
    with_window(cx, handle, |window, cx| window.focus(&root, cx));
    draw_frame(cx, handle);
    // The page's checked selection, sorted (the set is keyed by merchant).
    let checked = |cx: &mut TestAppContext| {
        let mut v = cx.update(|cx| {
            shell
                .read(cx)
                .queue_view
                .read(cx)
                .checked
                .iter()
                .cloned()
                .collect::<Vec<_>>()
        });
        v.sort();
        v
    };

    // Two Shift+↓ from the first row: the focus lands on row 2 and the
    // checked range covers rows 0..=2.
    cx.simulate_keystrokes(handle, "shift-down");
    cx.simulate_keystrokes(handle, "shift-down");
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:row-focus:{}", m[2])),
        "Shift+↓ moves the focus like ↓"
    );
    let mut want: Vec<String> = m[0..=2].to_vec();
    want.sort();
    assert_eq!(checked(cx), want, "the checked range is rows 0..=2");

    // Shift+↑ moves the focus back; extending never unticks — the
    // 1..=2 range is already inside what is checked.
    cx.simulate_keystrokes(handle, "shift-up");
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, format!("queue:row-focus:{}", m[1])),
        "Shift+↑ moves the focus like ↑"
    );
    assert_eq!(
        checked(cx),
        want,
        "going back over already-checked rows unticks nothing"
    );

    // Escape clears the selection, and the bulk bar goes with it.
    cx.simulate_keystrokes(handle, "escape");
    draw_frame(cx, handle);
    assert!(
        checked(cx).is_empty(),
        "Escape clears the checked selection"
    );
    assert!(
        !paints(cx, handle, "queue:bulk-bar"),
        "the bulk bar is gone once nothing is checked"
    );
}

// -- 019 T2: merchant suggestions ------------------------------------------

/// The chart rows (Groceries/Restaurants/Bus categories, one uncategorized
/// "Mystery Vendor" with no look-alike) plus the 019 fixture: one
/// categorized `COFFEE SHOP A #3` in Groceries and a two-row uncategorized
/// `COFFEE SHOP A #12` group — the same tokens, so the queue suggests
/// Groceries for it (`#3`/`#12` are store numbers, dropped by similarity
/// tokenizing).
fn seed_coffee_rows(conn: &financi_db::rusqlite::Connection) {
    seed_chart_rows(conn);
    let (acct, import) = conn
        .query_row(
            "SELECT a.id, (SELECT id FROM imports WHERE account_id = a.id LIMIT 1) \
             FROM accounts a LIMIT 1",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        )
        .unwrap();
    let groceries: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE name = 'Groceries'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut line = 10i64;
    let mut txn = |description: &str, cents: i64, category: Option<i64>| {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents,
                                       description_raw, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-05', ?5, ?6, ?7)",
            (
                acct,
                import,
                line,
                format!("suggest-hash-{line}"),
                cents,
                description,
                category,
            ),
        )
        .unwrap();
        line += 1;
    };
    txn("COFFEE SHOP A #3", -400, Some(groceries));
    txn("COFFEE SHOP A #12", -300, None);
    txn("COFFEE SHOP A #12", -350, None);
}

/// Open the shell on the coffee fixture and show the queue page.
fn open_coffee_queue(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let (handle, shell) = open_shell(cx, seed_coffee_rows);
    wait_until(cx, "2 queue groups", |cx| queue_len(&shell, cx) == 2);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 2
    });
    draw_frame(cx, handle);
    (handle, shell)
}

/// 019 AC3: the row's empty picker shows the suggestion (the sparkle
/// overlay paints) and the row's Categorize is enabled without any pick;
/// Categorize (the button path) accepts it and both rows land in the
/// suggested category. AC5: the write's reload takes the group — and with
/// it the suggestion — out of the snapshot.
#[gpui::test]
fn queue_suggestion_prefills_and_categorize_accepts(cx: &mut TestAppContext) {
    let (handle, shell) = open_coffee_queue(cx);
    assert!(
        paints(cx, handle, "queue:suggestion:COFFEE SHOP A #12"),
        "the row's empty picker shows the Groceries suggestion"
    );
    assert!(
        paints(
            cx,
            handle,
            "queue:categorize-state:COFFEE SHOP A #12:enabled"
        ),
        "the suggestion enables the row's Categorize"
    );
    assert!(
        !paints(cx, handle, "queue:suggestion:Mystery Vendor"),
        "a merchant with no categorized look-alike gets no suggestion"
    );
    assert!(
        paints(cx, handle, "queue:categorize-state:Mystery Vendor:disabled"),
        "and its row keeps the disabled button and the error-banner path"
    );
    // Categorize with no pick in the row: the suggestion is accepted.
    queue_categorize(cx, handle, &shell, "COFFEE SHOP A #12".to_string());
    let shell_gone = shell.clone();
    wait_until(cx, "coffee group left the queue", move |cx| {
        !shell_gone
            .read(cx)
            .catalog
            .read(cx)
            .snap
            .queue
            .iter()
            .any(|g| g.merchant == "COFFEE SHOP A #12")
    });
    // 017 AC4: the counts wait for a page to be shown — the Rules visit
    // runs the categorize's catch-up.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let groceries = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    let shell_cat = shell.clone();
    // Groceries already held GROCER STORE and COFFEE SHOP A #3.
    wait_until(cx, "both rows in Groceries", move |cx| {
        shell_cat
            .read(cx)
            .cat_counts
            .get(&groceries)
            .copied()
            .unwrap_or(0)
            == 4
    });
}

/// 019 AC3: picking another category overrides the suggestion — the
/// overlay goes away the frame a pick lands, and Categorize writes the
/// picked category, not the suggested one.
#[gpui::test]
fn queue_picking_overrides_suggestion(cx: &mut TestAppContext) {
    let (handle, shell) = open_coffee_queue(cx);
    assert!(
        paints(cx, handle, "queue:suggestion:COFFEE SHOP A #12"),
        "the suggestion shows before any pick"
    );
    let bus = cx.update(|cx| find_child(&shell, cx, "Bus").unwrap());
    queue_pick(cx, handle, &shell, "COFFEE SHOP A #12", bus);
    draw_frame(cx, handle);
    assert!(
        !paints(cx, handle, "queue:suggestion:COFFEE SHOP A #12"),
        "the pick replaces the suggestion overlay"
    );
    assert!(
        paints(
            cx,
            handle,
            "queue:categorize-state:COFFEE SHOP A #12:enabled"
        ),
        "the pick alone keeps the row Categorize-enabled"
    );
    queue_categorize(cx, handle, &shell, "COFFEE SHOP A #12".to_string());
    let shell_gone = shell.clone();
    wait_until(cx, "coffee group left the queue", move |cx| {
        !shell_gone
            .read(cx)
            .catalog
            .read(cx)
            .snap
            .queue
            .iter()
            .any(|g| g.merchant == "COFFEE SHOP A #12")
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let shell_cat = shell.clone();
    // Bus held CITY BUS; the two rows landed here, not in Groceries —
    // Groceries stays at its seeded two.
    let groceries = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    wait_until(cx, "both rows in Bus", move |cx| {
        shell_cat
            .read(cx)
            .cat_counts
            .get(&bus)
            .copied()
            .unwrap_or(0)
            == 3
    });
    cx.update(|cx| {
        let s = shell.read(cx);
        assert_eq!(
            s.cat_counts.get(&groceries).copied().unwrap_or(0),
            2,
            "the suggested category got nothing"
        );
    });
}

// -- 019 T3: accept all suggestions ------------------------------------------

/// 019 AC4: the header's "Accept N suggestions" categorizes every
/// suggested row in one call, each into its own suggested category
/// (Groceries for the coffee, Restaurants for the cafe) — after the
/// two-click confirm (no modal), with one toast — and the button hides
/// itself once N drops to 0.
#[gpui::test]
fn accept_all_suggestions_categorizes_each_row(cx: &mut TestAppContext) {
    // The coffee fixture plus an uncategorized `CORNER CAFE #7` — the
    // second suggestion (Restaurants, from CORNER CAFE), so the two
    // accepted rows land in two *different* categories.
    fn seed(conn: &financi_db::rusqlite::Connection) {
        seed_chart_rows(conn);
        let (acct, import) = conn
            .query_row(
                "SELECT a.id, (SELECT id FROM imports WHERE account_id = a.id LIMIT 1) \
                 FROM accounts a LIMIT 1",
                [],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .unwrap();
        let groceries: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Groceries'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let mut line = 10i64;
        let mut txn = |description: &str, cents: i64, category: Option<i64>| {
            conn.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents,
                                           description_raw, category_id)
                 VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-05', ?5, ?6, ?7)",
                (
                    acct,
                    import,
                    line,
                    format!("accept-hash-{line}"),
                    cents,
                    description,
                    category,
                ),
            )
            .unwrap();
            line += 1;
        };
        txn("COFFEE SHOP A #3", -400, Some(groceries));
        txn("COFFEE SHOP A #12", -300, None);
        txn("COFFEE SHOP A #12", -350, None);
        txn("CORNER CAFE #7", -900, None);
    }

    let (handle, shell) = open_shell(cx, seed);
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "queue:accept-suggestions:2"),
        "the header offers to accept the two suggestions"
    );

    // First click: arms the confirm, writes nothing (AC4's confirm,
    // two-click per *Destructive actions* — no modal).
    click(cx, handle, "queue:accept-suggestions:2");
    assert!(
        cx.update(|cx| shell.read(cx).queue_view.read(cx).accept_armed),
        "the first click arms the button"
    );
    assert_eq!(
        cx.update(|cx| shell.read(cx).queue_view.read(cx).groups.len()),
        3,
        "arming categorizes nothing"
    );
    assert_eq!(
        cx.update(|cx| last_toast(&shell, cx)),
        None,
        "arming says nothing"
    );

    // Second click: one bulk write, one toast, the suggested rows gone.
    click(cx, handle, "queue:accept-suggestions:2");
    wait_until(cx, "one toast", |cx| {
        last_toast(&shell, cx) == Some(("Categorized 2 merchants".to_string(), false))
    });
    wait_until(cx, "one group left", |cx| queue_len(&shell, cx) == 1);

    // Each row landed in its own suggested category: Groceries held
    // GROCER STORE and COFFEE SHOP A #3, Restaurants held CORNER CAFE.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let groceries = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    let restaurants = cx.update(|cx| find_child(&shell, cx, "Restaurants").unwrap());
    let shell_cat = shell.clone();
    wait_until(cx, "the coffee rows in Groceries", move |cx| {
        shell_cat
            .read(cx)
            .cat_counts
            .get(&groceries)
            .copied()
            .unwrap_or(0)
            == 4
    });
    let shell_cat = shell.clone();
    wait_until(cx, "the cafe row in Restaurants", move |cx| {
        shell_cat
            .read(cx)
            .cat_counts
            .get(&restaurants)
            .copied()
            .unwrap_or(0)
            == 2
    });

    // Back on the queue nothing is suggested anymore — the button is
    // hidden, and no stale count paints.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 1
    });
    draw_frame(cx, handle);
    assert!(
        !paints(cx, handle, "queue:accept-suggestions:2"),
        "the old button is gone"
    );
    assert!(
        !paints(cx, handle, "queue:accept-suggestions:1"),
        "N = 0 hides the action"
    );
}
