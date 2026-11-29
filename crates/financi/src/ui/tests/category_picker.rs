//! 3.59: the shared searchable category pickers, driven through the
//! To-categorize row picker (the same `SubChoices` delegate every
//! converted picker uses) over a deliberately large tree: 200 categories
//! with 10 sub-categories each, plus two same-named sub-categories.

use std::rc::Rc;

use gpui_kit::component::searchable_list::SearchableListDelegate as _;

use super::*;
use crate::ui::SubChoices;

const PICKER_MERCHANT: &str = "PICKER MERCHANT";

/// 3.59: synthetic world for the picker tests — 2,000 sub-categories
/// across 200 categories ("Cat 000"…"Cat 199", "Sub 000-00"…), a
/// "Duplicate" under Cat 000 and Cat 001, and one merchant group of two
/// uncategorized rows to pick a category for.
fn seed_picker_world(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    for c in 0..200 {
        let parent = financi_db::categories::create_parent(
            conn,
            &format!("Cat {c:03}"),
            CategoryKind::Expense,
        )
        .unwrap();
        for n in 0..10 {
            financi_db::categories::create_child(conn, parent, &format!("Sub {c:03}-{n:02}"))
                .unwrap();
        }
        if c < 2 {
            financi_db::categories::create_child(conn, parent, "Duplicate").unwrap();
        }
    }
    for n in 0..2 {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents, description_raw)
             VALUES (?1, ?2, ?3, X'00', ?4, '2026-11-01', -1000, ?5)",
            (acct, import, n, format!("picker-hash-{n}"), PICKER_MERCHANT),
        )
        .unwrap();
    }
}

/// 014 T1: the 600-item scale fixture — 60 parents × 10 children (602
/// rows counting the two "Duplicate" sub-categories under Cat 000 and
/// Cat 001) and one merchant group of a single uncategorized row.
pub(super) fn seed_600_picker_world(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    for c in 0..60 {
        let parent = financi_db::categories::create_parent(
            conn,
            &format!("Cat {c:03}"),
            CategoryKind::Expense,
        )
        .unwrap();
        for n in 0..10 {
            financi_db::categories::create_child(conn, parent, &format!("Sub {c:03}-{n:02}"))
                .unwrap();
        }
        if c < 2 {
            financi_db::categories::create_child(conn, parent, "Duplicate").unwrap();
        }
    }
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                   row_hash, posted_date, amount_cents, description_raw)
         VALUES (?1, ?2, 0, X'00', 'picker600-hash', '2026-11-01', -1000, ?3)",
        (acct, import, PICKER_MERCHANT),
    )
    .unwrap();
}

/// Open the shell over `seed_picker_world` and show the queue, rows built.
fn open_picker_queue(cx: &mut TestAppContext) -> (gpui::AnyWindowHandle, Entity<Shell>) {
    open_picker_queue_on(cx, seed_picker_world)
}

/// 014 T1: [`open_picker_queue`] over an arbitrary fixture.
pub(super) fn open_picker_queue_on(
    cx: &mut TestAppContext,
    seed: fn(&financi_db::rusqlite::Connection),
) -> (gpui::AnyWindowHandle, Entity<Shell>) {
    let (handle, shell) = open_shell(cx, seed);
    wait_until(cx, "the queue loads", |cx| {
        shell.read(cx).catalog.read(cx).snap.queue.len() == 1
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "the queue page applies", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    draw_frame(cx, handle);
    (handle, shell)
}

/// Open the row's picker menu with a real click (the 3.53 pattern: two
/// frames so the deferred popover lays out and paints its rows).
pub(super) fn open_picker_menu(cx: &mut TestAppContext, handle: gpui::AnyWindowHandle) {
    click(cx, handle, format!("queue:picker-col:{PICKER_MERCHANT}"));
    draw_frame(cx, handle);
    draw_frame(cx, handle);
}

/// 014 T2: close the row's picker menu if it is open — a trigger click
/// while the menu is open only closes the popup (gpui-component's
/// `Select` binds no trigger handler while open), so this leaves the
/// closed state `perf_category_picker_600` re-opens from.
pub(super) fn close_picker_menu(cx: &mut TestAppContext, handle: gpui::AnyWindowHandle) {
    if paints(cx, handle, "cat:sub-choice:Cat 000 › Sub 000-00") {
        click(cx, handle, format!("queue:picker-col:{PICKER_MERCHANT}"));
        draw_frame(cx, handle);
    }
}

/// Type `text` into whatever holds focus — the menu's search box once the
/// picker is open — and paint.
pub(super) fn type_into_menu(cx: &mut TestAppContext, handle: gpui::AnyWindowHandle, text: &str) {
    {
        let mut window = VisualTestContext::from_window(handle, cx);
        window.simulate_input(text);
    }
    draw_frame(cx, handle);
}

/// 3.59: with 2,002 sub-categories the open menu must build only the
/// rows that paint — the virtualized list (the task's gate) keeps the
/// first rows up and the tail unbuilt.
#[gpui::test]
fn the_grouped_menu_builds_only_its_visible_rows(cx: &mut TestAppContext) {
    let (handle, _shell) = open_picker_queue(cx);
    open_picker_menu(cx, handle);
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 000 › Sub 000-00"),
        "the first sub-category paints, under its category"
    );
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 000 › Sub 000-01"),
        "the visible rows below it paint too"
    );
    assert!(
        !paints(cx, handle, "cat:sub-choice:Cat 199 › Sub 199-09"),
        "the menu built every one of the 2,002 rows — only the visible \
         window may be built"
    );
}

/// 3.59: typing a sub-category name (any case) leaves its row in the
/// menu — labelled with its category — and Enter picks it: the picker's
/// value is the sub-category id and the row's Categorize button enables.
#[gpui::test]
fn typing_a_subcategory_name_finds_it_and_enter_picks_it(cx: &mut TestAppContext) {
    let (handle, shell) = open_picker_queue(cx);
    let id = cx.update(|cx| find_child(&shell, cx, "Sub 195-07").unwrap());
    open_picker_menu(cx, handle);
    type_into_menu(cx, handle, "sub 195-07");
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 195 › Sub 195-07"),
        "the typed sub-category shows, with its category in front"
    );
    assert!(
        !paints(cx, handle, "cat:sub-choice:Cat 000 › Sub 000-00"),
        "rows that do not match the query are gone from the menu"
    );
    {
        let mut window = VisualTestContext::from_window(handle, cx);
        window.simulate_keystrokes("enter");
    }
    cx.run_until_parked();
    draw_frame(cx, handle);
    assert!(
        !paints(cx, handle, "cat:sub-choice:Cat 195 › Sub 195-07"),
        "Enter closes the menu"
    );
    cx.update(|cx| {
        let p = shell.read(cx).queue_view.read(cx);
        let picker = p.picker(PICKER_MERCHANT).expect("the row's picker");
        assert_eq!(
            picker.read(cx).selected_value().copied(),
            Some(id),
            "Enter picked exactly the searched sub-category, by id"
        );
    });
    assert!(
        paints(
            cx,
            handle,
            format!("queue:categorize-state:{PICKER_MERCHANT}:enabled")
        ),
        "the row's Categorize button mirrors the pick"
    );
}

/// 3.59: typing a *category* name lists its sub-categories — every child
/// of "Cat 007" matches, another category's children do not.
#[gpui::test]
fn typing_a_category_name_lists_its_subcategories(cx: &mut TestAppContext) {
    let (handle, _shell) = open_picker_queue(cx);
    open_picker_menu(cx, handle);
    type_into_menu(cx, handle, "cat 007");
    for n in 0..3 {
        assert!(
            paints(
                cx,
                handle,
                format!("cat:sub-choice:Cat 007 › Sub 007-{n:02}")
            ),
            "the parent's own sub-category {n:02} stays listed"
        );
    }
    assert!(
        !paints(cx, handle, "cat:sub-choice:Cat 006 › Sub 006-00"),
        "the neighbouring category's children are filtered out"
    );
    assert!(
        !paints(cx, handle, "cat:sub-choice:Cat 008 › Sub 008-00"),
        "and so are the other side's"
    );
}

/// 3.59: two same-named sub-categories under different parents are both
/// listed while searching, each row carrying its category, so they can
/// be told apart and each picked.
#[gpui::test]
fn two_same_named_subcategories_both_appear_with_their_categories(cx: &mut TestAppContext) {
    let (handle, _shell) = open_picker_queue(cx);
    open_picker_menu(cx, handle);
    type_into_menu(cx, handle, "duplicate");
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 000 › Duplicate"),
        "the first same-named sub-category shows under its category"
    );
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 001 › Duplicate"),
        "the second one shows too — same name, different parent"
    );
}

/// 014 T1: the rows a filtered delegate shows, as `(parent, name)` pairs —
/// the filter result set AC2 asks the tests to assert.
fn filtered_rows(d: &SubChoices, cx: &App) -> Vec<(String, String)> {
    (0..d.sections_count(cx))
        .flat_map(|section| {
            (0..d.items_count(section)).map(move |row| {
                let item = d
                    .item(gpui_kit::component::IndexPath::new(row).section(section))
                    .expect("a matched row");
                (item.category.to_string(), item.name.to_string())
            })
        })
        .collect()
}

/// 014 T1 (AC2): over the 600-item fixture the open menu's result set is
/// exact — both same-named "Duplicate" rows, each labelled with its
/// parent, and nothing else.
#[gpui::test]
fn picker_filters_600_subcategories(cx: &mut TestAppContext) {
    let (handle, _shell) = open_picker_queue_on(cx, seed_600_picker_world);
    open_picker_menu(cx, handle);
    type_into_menu(cx, handle, "duplicate");
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 000 › Duplicate"),
        "the first Duplicate paints, under its parent"
    );
    assert!(
        paints(cx, handle, "cat:sub-choice:Cat 001 › Duplicate"),
        "the second Duplicate paints too — same name, different parent"
    );
    assert!(
        !paints(cx, handle, "cat:sub-choice:Cat 000 › Sub 000-00"),
        "rows that do not match are gone from the menu"
    );
}

/// 014 T1 (AC2): filtering the shared 600-sub-category list takes well
/// under one frame, and its result set is exact: both same-named
/// Duplicates with their parents, a case-insensitive match on either
/// name half, and a parent's name listing all of its children.
#[gpui::test]
fn filtering_600_subcategories_takes_under_one_frame(cx: &mut TestAppContext) {
    let (handle, shell) = open_picker_queue_on(cx, seed_600_picker_world);
    with_window(cx, handle, |window, cx| {
        let groups = shell.read(cx).catalog.read(cx).cat_choices();
        let total: usize = groups.iter().map(|g| g.items.len()).sum();
        assert!(total >= 600, "the fixture must reach AC2's scale: {total}");
        // 014 T1 (AC3): the delegate wraps the catalog's `Rc` — no copy.
        let mut d = SubChoices::new(Rc::clone(&groups));
        let t0 = Instant::now();
        _ = d.perform_search("duplicate", window, cx);
        let filter = t0.elapsed();
        assert_eq!(
            filtered_rows(&d, cx),
            vec![
                ("Cat 000".to_string(), "Duplicate".to_string()),
                ("Cat 001".to_string(), "Duplicate".to_string()),
            ],
            "case-insensitive match on the sub-category name, both \
             same-named rows kept and shown with their parent"
        );
        _ = d.perform_search("SUB 042-07", window, cx);
        assert_eq!(
            filtered_rows(&d, cx),
            vec![("Cat 042".to_string(), "Sub 042-07".to_string())],
            "an upper-case query finds the lower-case sub-category"
        );
        _ = d.perform_search("cat 007", window, cx);
        let kids = filtered_rows(&d, cx);
        assert_eq!(kids.len(), 10, "a parent's name lists its children");
        assert!(
            kids.iter().all(|(parent, _)| parent == "Cat 007"),
            "and only its children"
        );
        assert!(
            filter < Duration::from_millis(16),
            "filtering {total} sub-categories took {filter:?} — over one frame"
        );
    });
}

/// 014 T1 (AC3): a category change refreshes the one shared list and the
/// cached menu width, and the open page's pickers pick it up — a child
/// added while the To-categorize page is open lists in the row's picker
/// menu, under its parent.
#[gpui::test]
fn changing_categories_updates_the_open_pages_pickers(cx: &mut TestAppContext) {
    let (handle, shell) = open_picker_queue(cx);
    let (list_before, width_before) = cx.update(|cx| {
        let cat = shell.read(cx).catalog.read(cx);
        (cat.cat_choices(), cat.cat_menu_width())
    });
    // A category write while the queue page is shown: a new parent and
    // a child long enough to widen the cached menu — the fixture's
    // longest label is 28 chars ("Transfers › Between Accounts",
    // 294.8 px), so a 29-char one moves it (303.9 px, under the cap).
    add_parent(cx, handle, &shell, "Home");
    select_parent(cx, handle, &shell, "Home");
    add_child(cx, handle, &shell, "Cleaning & Landscaping");
    wait_idle(cx, &shell);
    draw_frame(cx, handle);
    // The shared list is a fresh `Rc` and the cached width refreshed
    // with it — both read off the catalog, no per-frame tree scan.
    let (list_after, width_after) = cx.update(|cx| {
        let cat = shell.read(cx).catalog.read(cx);
        (cat.cat_choices(), cat.cat_menu_width())
    });
    assert!(
        !Rc::ptr_eq(&list_before, &list_after),
        "a category change rebuilds the one shared list"
    );
    assert!(
        f32::from(width_after) > f32::from(width_before),
        "the cached menu width refreshed with the list: \
         {width_before:?} -> {width_after:?}"
    );
    // And the open page's pickers hold the new list: the new child
    // searches up in the row's menu, labelled with its parent.
    open_picker_menu(cx, handle);
    type_into_menu(cx, handle, "landscaping");
    assert!(
        paints(cx, handle, "cat:sub-choice:Home › Cleaning & Landscaping"),
        "the open page's picker lists the new child under its parent"
    );
}
