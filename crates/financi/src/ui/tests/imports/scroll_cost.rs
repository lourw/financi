//! Scroll cost of the Imports page (015 T2): the history table's cells
//! are formatted once when the history loads (AC2), and a near-match
//! review longer than `NEAR_MATCHES_VIRTUAL` renders through the shared
//! virtualized list (AC3).

use super::*;
use crate::flow::PlanSummary;
use crate::ui::page::PageEntity;
use financi_db::import::NearMatch;

/// 015 T2 AC2 (the dashboard table's 3.85 pattern): loading the history
/// formats every row's cells exactly once; a repaint clones them and
/// formats nothing.
#[gpui::test]
fn history_cells_are_built_once_per_load_and_never_per_repaint(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_three_imports);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Imports, cx)));
    wait_until(cx, "import history", |cx| {
        shell.read(cx).imports.read(cx).import_history.len() == 3
    });
    let built = |cx: &mut App| {
        shell
            .read(cx)
            .imports
            .read(cx)
            .history_table
            .read(cx)
            .delegate()
            .cells_built
            .get()
    };
    let before = cx.update(built);
    assert!(before > 0, "the first history load built the cells");
    // A paint is not a load: `render_td` clones the cached cells.
    draw_frame(cx, handle);
    let after = cx.update(built);
    assert_eq!(after, before, "a repaint must not rebuild cells");
    // A history load rebuilds, exactly once.
    cx.update(|cx| {
        let page = shell.read(cx).imports.clone();
        page.update(cx, PageEntity::apply);
    });
    assert_eq!(
        cx.update(built),
        before + 1,
        "a history load formats the cells once"
    );
}

/// A 40-pair review stays the plain inline list (4.3); over 50 pairs the
/// review renders through the virtualized [`DataList`](015 T2 AC3): the
/// list is drawn, the first row is built, and a row far below the
/// viewport is not built at all.
#[gpui::test]
fn a_long_near_match_list_renders_through_the_virtual_list(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("financi-ui-near-virt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("one.csv");
    std::fs::write(
        &path,
        "Date,Date Processed,Description,Amount\n\
         05 Nov 2026,08 Nov 2026,COFFEE SHOP    VANCOUVER,15.74\n",
    )
    .unwrap();

    let (handle, shell) = open_shell(cx, |c| {
        create_account(c, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    });
    wait_until(cx, "accounts loaded", |cx| {
        shell.read(cx).accounts.len() == 1
    });
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| s.open_file(path.clone(), window, cx));
    });
    wait_until(cx, "account offered", |cx| {
        panel(&shell, cx)
            .read(cx)
            .names
            .iter()
            .any(|n| n == "American Express · Cobalt")
    });
    with_window(cx, handle, |_, cx| {
        panel(&shell, cx).update(cx, |p, cx| p.choose("American Express · Cobalt".into(), cx));
    });
    wait_until(cx, "plan ready", |cx| plan_ready(&shell, cx));

    // The plan is replaced with `n` synthetic suspected pairs — the same
    // shape a re-exported statement produces, without 80 fixture rows.
    let set_plan = |n: usize, cx: &mut TestAppContext| {
        cx.update(|cx| {
            panel(&shell, cx).update(cx, |p, _| {
                p.plan = PlanState::Ready(PlanSummary {
                    total: n,
                    new_rows: n,
                    already_present: 0,
                    first_date: "2026-11-01".into(),
                    last_date: "2026-11-30".into(),
                    overlap: None,
                    near_matches: (0..n)
                        .map(|i| NearMatch {
                            new_row: i,
                            source_line: i,
                            new_date: "2026-11-02".into(),
                            new_amount_cents: -1874,
                            new_description_raw: "COFFEE SHOP VANCOUVER".into(),
                            existing_id: 1000 + i as i64,
                            existing_date: "2026-11-01".into(),
                            existing_amount_cents: -1574,
                            existing_description_raw: "COFFEE SHOP VANCOUVER".into(),
                        })
                        .collect(),
                });
            });
        });
    };
    let drawn = |cx: &mut TestAppContext, sel: &'static str| {
        VisualTestContext::from_window(handle, cx)
            .debug_bounds(sel)
            .is_some()
    };

    // 50 or fewer: the inline list (4.3) stays as it is.
    set_plan(40, cx);
    draw_frame(cx, handle);
    assert!(
        !drawn(cx, "imports:near-list"),
        "a short review is not virtualized"
    );

    // Over 50: the shared virtualized list, capped so the page fits —
    // the first row is on screen and built, the last is off screen and
    // never built.
    set_plan(80, cx);
    draw_frame(cx, handle);
    assert!(
        drawn(cx, "imports:near-list"),
        "a review over 50 renders through the virtualized list"
    );
    assert!(
        drawn(cx, "imports:near-match:0-1000"),
        "the first row is built"
    );
    assert!(
        !drawn(cx, "imports:near-match:79-1079"),
        "the far-off-screen last row must not be built"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
