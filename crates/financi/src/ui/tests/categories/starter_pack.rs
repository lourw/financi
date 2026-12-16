//! 004 T2 AC3: the starter-rules confirm form on the Categories page —
//! the header button opens the inline dialog with the plan summary, the
//! "Create missing categories" checkbox is on by default, and Load applies
//! the pack as one undoable write and toasts the plan's numbers.

use super::*;

/// An account, an import and two uncategorized rows whose descriptions
/// match starter-pack patterns (FRESHMART, BEANERY); no categories and no
/// rules exist yet, so the plan creates everything.
fn seed_starter_rows(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 2)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    for (hash, desc) in [
        ("starter-hash-1", "FRESHMART MARKET"),
        ("starter-hash-2", "BEANERY COFFEE HOUSE"),
    ] {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents, description_raw)
             VALUES (?1, ?2, 0, X'00', ?3, '2026-11-01', -1000, ?4)",
            (acct, import, hash, desc),
        )
        .unwrap();
    }
}

/// AC3: the header button opens the confirm dialog showing "N rules ·
/// M new categories · categorizes K transactions" with the checkbox on;
/// Load applies the plan, categorizes the rows and toasts
/// "Added N rules · categorized K transactions"; Cancel closes the form.
#[gpui::test]
fn load_starter_rules_confirms_and_applies(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_starter_rows);
    wait_idle(cx, &shell);
    cx.update(|cx| {
        assert_eq!(
            shell.read(cx).uncategorized_visible,
            2,
            "the seeded rows start uncategorized"
        );
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    let mut window = VisualTestContext::from_window(handle, cx);
    draw_frame(cx, handle);
    assert!(
        window.debug_bounds("cat:starter-form").is_none(),
        "the form starts hidden"
    );

    // The header button opens the dialog once the plan arrives.
    click(cx, handle, format!("label:{LOAD_STARTER_RULES}"));
    wait_until(cx, "the starter plan arrives", |cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .starter_preview
            .is_some()
    });
    draw_frame(cx, handle);
    assert!(
        window.debug_bounds("cat:starter-form").is_some(),
        "the button opens the confirm form"
    );
    assert!(
        paints(cx, handle, "cat:starter-summary"),
        "the form paints its summary line"
    );
    assert!(
        paints(cx, handle, "checkbox:starter-create-missing"),
        "the form paints the Create-missing-categories checkbox"
    );
    let (n, k) = cx.update(|cx| {
        let p = shell
            .read(cx)
            .categories_view
            .read(cx)
            .starter_preview
            .clone();
        let p = p.expect("the plan is held while the form is open");
        assert!(
            shell
                .read(cx)
                .categories_view
                .read(cx)
                .starter_create_missing,
            "the checkbox is on by default"
        );
        assert!(
            !p.rules.is_empty(),
            "the pack plans rules against an empty DB"
        );
        assert_eq!(p.would_categorize, 2, "both seeded rows win a pack rule");
        (p.rules.len(), p.would_categorize)
    });

    // Load: one undoable write, the sidebar empties, the toast names the
    // plan numbers the dialog showed.
    click(cx, handle, "cat:starter-load");
    wait_until(cx, "the starter pack lands", |cx| {
        let s = shell.read(cx);
        s.rules.len() == n && s.uncategorized_visible == (2 - k) as i64
    });
    let toast = cx.update(|cx| last_toast(&shell, cx));
    assert_eq!(
        toast,
        Some((
            format!("Added {n} rules · categorized {k} transactions"),
            false
        )),
        "the toast reports the plan it showed"
    );
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .categories_view
                .read(cx)
                .starter_preview
                .is_none(),
            "applying closes the form"
        );
    });
    draw_frame(cx, handle);
    assert!(
        window.debug_bounds("cat:starter-form").is_none(),
        "the closed form paints nothing after the apply"
    );

    // Reopen (every pattern exists now) and Cancel closes it again.
    click(cx, handle, format!("label:{LOAD_STARTER_RULES}"));
    wait_until(cx, "the second plan arrives", |cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .starter_preview
            .is_some()
    });
    click(cx, handle, "cat:starter-form-cancel");
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .categories_view
                .read(cx)
                .starter_preview
                .is_none(),
            "Cancel closes the form"
        );
    });
    // And it never survives a page switch.
    cx.update(|cx| {
        shell.update(cx, |s, cx| {
            s.categories_view
                .update(cx, |p, _| p.starter_preview = Some(Default::default()))
        })
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .categories_view
                .read(cx)
                .starter_preview
                .is_none(),
            "leaving the page closes the form"
        );
    });
}

/// 031 AC1+AC2: the form explains itself — a help line, and a muted list
/// of the categories it would create that follows the checkbox — and its
/// controls row places the checkbox, Cancel and Load on one vertical
/// centre (within 1 px).
#[gpui::test]
fn the_starter_form_explains_and_aligns(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_starter_rows);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    let mut window = VisualTestContext::from_window(handle, cx);
    click(cx, handle, format!("label:{LOAD_STARTER_RULES}"));
    wait_until(cx, "the starter plan arrives", |cx| {
        shell
            .read(cx)
            .categories_view
            .read(cx)
            .starter_preview
            .is_some()
    });
    draw_frame(cx, handle);

    // AC2: with the checkbox on (default) and a plan that creates
    // categories (the seeded DB has none), both explanation lines paint.
    assert!(
        paints(cx, handle, "cat:starter-help"),
        "the form paints its help line"
    );
    assert!(
        paints(cx, handle, "cat:starter-new-categories"),
        "the plan's new categories are listed while the checkbox is on"
    );

    // AC1: the checkbox and both buttons share one vertical centre.
    let check = f32::from(
        window
            .debug_bounds("cat:starter-create-missing")
            .expect("checkbox")
            .center()
            .y,
    );
    let cancel = f32::from(
        window
            .debug_bounds("cat:starter-form-cancel")
            .expect("cancel")
            .center()
            .y,
    );
    let load = f32::from(
        window
            .debug_bounds("cat:starter-load")
            .expect("load")
            .center()
            .y,
    );
    let spread = check.max(cancel).max(load) - check.min(cancel).min(load);
    assert!(
        spread <= 1.0,
        "checkbox, Cancel and Load share one vertical centre (within 1 px): \
         checkbox {check}, cancel {cancel}, load {load}"
    );

    // AC2: ticking the checkbox off hides the new-categories line; the
    // help line stays either way.
    click(cx, handle, "checkbox:starter-create-missing");
    draw_frame(cx, handle);
    assert!(
        !paints(cx, handle, "cat:starter-new-categories"),
        "the new-categories line is gone once the checkbox is off"
    );
    assert!(
        paints(cx, handle, "cat:starter-help"),
        "the help line paints whatever the checkbox says"
    );
}
