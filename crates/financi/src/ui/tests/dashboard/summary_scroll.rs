//! Summary grid scrolling: pinned columns, swipe and range changes.

use super::summary::set_all_time;
use super::*;
use crate::ui::dashboard::panels::summary::summary_cells_built;

/// 3.30: one spend per month for `months` consecutive months ending
/// March 2026, plus eight spend parents (so the rows overflow the panel
/// and vertical scrolling has somewhere to go). The grid gets exactly
/// `months` columns.
fn seed_summary_months(conn: &financi_db::rusqlite::Connection, months: usize) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-01-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let mut parents = Vec::new();
    for ix in 0..8 {
        parents.push(
            financi_db::categories::create_parent(
                conn,
                &format!("Cat {ix}"),
                CategoryKind::Expense,
            )
            .unwrap(),
        );
    }
    // The last `months` months, oldest first, ending 2026-03.
    let mut dates: Vec<String> = Vec::with_capacity(months);
    let (mut year, mut month) = (2026usize, 3usize);
    for _ in 0..months {
        dates.push(format!("{year:04}-{month:02}-10"));
        if month == 1 {
            year -= 1;
            month = 12;
        } else {
            month -= 1;
        }
    }
    dates.reverse();
    let mut line = 0i64;
    for (ix, date) in dates.iter().enumerate() {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents,
                                       description_raw, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?8)",
            (
                acct,
                import,
                line,
                format!("hscroll-hash-{line}"),
                date,
                -1000 - ix as i64,
                "MONTHLY SPEND",
                parents[0],
            ),
        )
        .unwrap();
        line += 1;
    }
    // One transaction per parent so every row appears in the grid.
    let last = dates.last().unwrap();
    for parent in &parents[1..] {
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents,
                                       description_raw, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?8)",
            (
                acct,
                import,
                line,
                format!("hscroll-hash-{line}"),
                last,
                -500 - line,
                "ONE-OFF SPEND",
                *parent,
            ),
        )
        .unwrap();
        line += 1;
    }
}

/// 3.30: like [`set_all_time`], but waits for the grid to cover exactly
/// `months` months (the seeds of these tests span more than two).
fn set_all_time_covering(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    shell: &Entity<Shell>,
    months: usize,
) {
    with_window(cx, handle, |window, cx| {
        dash(cx, shell).update(cx, |d, cx| {
            d.change_date_preset(DatePreset::AllTime, window, cx)
        });
    });
    wait_until(cx, "summary covers all the seeded months", |cx| {
        dash(cx, shell).read(cx).summary.months.len() == months
    });
}

/// 3.30, measured at 1200 × 1080 (720 before 3.93's stacked panel, which
/// is content the summary tests need above the fold): the pinned name
/// column and `Total` paint inside the panel, every visible month cell
/// lies between them, and the header and body months scroll by the same
/// amount while the pinned columns stay put.
#[gpui::test]
fn summary_months_scroll_under_pinned_name_and_total(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_summary_months(conn, 24));
    resize_and_draw(cx, handle, 1200., 1080.);
    set_all_time_covering(cx, handle, &shell, 24);
    wait_until(cx, "24 months in the grid", |cx| {
        dash(cx, &shell).read(cx).summary.months.len() == 24
    });
    draw_frame(cx, handle);

    let panel = bounds(cx, handle, "panel:summary");
    let name = bounds(cx, handle, "summary:name-0");
    let total = bounds(cx, handle, "summary:cell:0:24");
    let zone = bounds(cx, handle, "summary:months-0");
    // Both pinned columns paint inside the panel…
    assert!(
        panel.origin.x <= name.origin.x && name.right() <= panel.right(),
        "the name column paints inside the panel"
    );
    assert!(
        panel.origin.x <= total.origin.x && total.right() <= panel.right(),
        "the Total column paints inside the panel"
    );
    // …and the scrolling month zone sits between them.
    assert!(
        zone.origin.x >= name.right() - px(1.) && zone.right() <= total.origin.x + px(1.),
        "the month zone lies between the pinned columns"
    );
    // The month cells paint between the two pinned columns: the zone shows
    // whole columns, and a column scrolled past an edge is clipped there
    // (the viewport hides the overflow rather than painting over the names
    // or the Total), so no cell's visible part can leave the zone.
    // 3.102: with horizontal windowing only the built columns paint at
    // all — walk the ones that do and keep the invariant for each.
    let mut whole = 0;
    let mut built = 0;
    for col in 0..24 {
        let Some(cell) = painted(cx, handle, format!("summary:cell:0:{col}")) else {
            continue;
        };
        built += 1;
        if cell.origin.x >= zone.origin.x - px(1.) && cell.right() <= zone.right() + px(1.) {
            whole += 1;
        } else {
            // A partially visible column hangs over exactly one edge only.
            let hangs_left = cell.origin.x < zone.origin.x - px(1.);
            let hangs_right = cell.right() > zone.right() + px(1.);
            assert!(
                !(hangs_left && hangs_right),
                "month column {col} is wider than the month zone"
            );
        }
    }
    assert!(whole >= 1, "at least one whole month cell is visible");
    assert!(
        built < 24,
        "3.102: the 24-month strip paints a window, not the grid: {built} columns"
    );
    // A range change (the All-time switch above) lands on the most recent
    // month: the newest column is on screen beside `Total`, the oldest is
    // windowed and scrolled away to the left.
    let off0 = cx.update(|cx| dash(cx, &shell).read(cx).summary_scroll.offset().x);
    assert!(off0 < px(0.), "the 24-month strip is scrolled sideways");
    let newest = bounds(cx, handle, "summary:cell:0:23");
    assert!(
        newest.right() > zone.origin.x && newest.origin.x < zone.right(),
        "the latest month is on screen"
    );
    assert!(
        painted(cx, handle, "summary:cell:0:0").is_none(),
        "the oldest month is windowed out at the left end"
    );

    // Shift+wheel over the month zone scrolls it, and the header moves by
    // exactly the same amount as the body cells. Probe the *last* painted
    // month column: at the parked right end it sits beside `Total`, and
    // wheeling back towards the left only ever widens the window
    // rightwards, so it paints in both frames below.
    let probe_col = (0..24)
        .rfind(|col| {
            painted(cx, handle, format!("summary:month-label-{col}")).is_some()
                && painted(cx, handle, format!("summary:cell:0:{col}")).is_some()
        })
        .expect("the parked window paints at least one month column");
    let probe_label = format!("summary:month-label-{probe_col}");
    let probe_cell = format!("summary:cell:0:{probe_col}");
    let before_label = bounds(cx, handle, probe_label.clone()).origin.x;
    let before_cell = bounds(cx, handle, probe_cell.clone()).origin.x;
    let before_name = bounds(cx, handle, "summary:name-0").origin.x;
    let before_total = bounds(cx, handle, "summary:cell:0:24").origin.x;
    wheel(cx, handle, viewport_centre(zone), 240., 0.);
    draw_frame(cx, handle);
    let off1 = cx.update(|cx| dash(cx, &shell).read(cx).summary_scroll.offset().x);
    assert!(off1 > off0, "the strip scrolled back towards its left end");
    let moved = f32::from(off1 - off0);
    assert!(moved > 0.);
    let after_label = f32::from(bounds(cx, handle, probe_label).origin.x);
    let after_cell = f32::from(bounds(cx, handle, probe_cell).origin.x);
    assert!(
        (after_label - f32::from(before_label) - moved).abs() < 1.,
        "the header months moved with the handle"
    );
    assert!(
        (after_cell - f32::from(before_cell) - moved).abs() < 1.,
        "the body months moved by the same amount as the header"
    );
    // The pinned columns did not move.
    assert_eq!(
        bounds(cx, handle, "summary:name-0").origin.x,
        before_name,
        "the name column stays pinned"
    );
    assert_eq!(
        bounds(cx, handle, "summary:cell:0:24").origin.x,
        before_total,
        "the Total column stays pinned"
    );

    // Vertical scrolling still works over the month zone — 3.100: the
    // summary panel has its own scroller now (there is no page scroll),
    // and the wheel over the month zone rides it. Shorten the window so
    // the eight seeded rows overflow the panel.
    resize_and_draw(cx, handle, 1200., 560.);
    let zone = bounds(cx, handle, "summary:months-0");
    let y_before = bounds(cx, handle, "summary:name-1").origin.y;
    wheel(cx, handle, viewport_centre(zone), 0., -40.);
    draw_frame(cx, handle);
    let y_after = bounds(cx, handle, "summary:name-1").origin.y;
    assert!(
        y_after < y_before,
        "the rows scroll vertically under the month zone, names included"
    );
}

/// 3.45, 3.100: the summary sits in a half-width dock cell, so a
/// 12-month range needs a wide window to show most of itself: at
/// 2560 px the cell is wide enough for at least 8 whole month columns.
#[gpui::test]
fn a_wide_summary_shows_most_of_a_twelve_month_range(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_summary_months(conn, 12));
    resize_and_draw(cx, handle, 2560., 1440.);
    set_all_time_covering(cx, handle, &shell, 12);
    wait_until(cx, "12 months in the grid", |cx| {
        dash(cx, &shell).read(cx).summary.months.len() == 12
    });
    // 3.102: pump frames until the month zone's width probe has landed —
    // the first build plans its column window off the measurement from
    // the previous frame.
    for _ in 0..8 {
        draw_frame(cx, handle);
        cx.run_until_parked();
        if painted(cx, handle, "summary:cell:0:0").is_some() {
            break;
        }
    }
    let zone = bounds(cx, handle, "summary:months-0");
    let mut whole = 0;
    for col in 0..12 {
        // 3.102: twelve months at this width fit the window entirely,
        // but count what paints rather than assuming the slice.
        let Some(cell) = painted(cx, handle, format!("summary:cell:0:{col}")) else {
            continue;
        };
        if cell.origin.x >= zone.origin.x - px(1.) && cell.right() <= zone.right() + px(1.) {
            whole += 1;
        }
    }
    assert!(
        whole >= 8,
        "the summary cell shows only {whole} whole month columns at \
         2560 px of a 12-month range (3.100 wants at least 8)",
    );
}

/// 3.30, 3.45, 3.100: a horizontal swipe over the months scrolls the month
/// strip only. A y-only scroller remaps a horizontal wheel delta onto its
/// own axis, so the month viewports and the summary panel's own scroller
/// keep the swipe horizontal (`restrict_scroll_to_axis`) — otherwise the
/// same swipe that moves the months also jumps the panel.
#[gpui::test]
fn a_horizontal_swipe_does_not_jump_the_summary_rows_vertically(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_summary_months(conn, 24));
    // 3.100: short window, so the panel's own scroller has somewhere to
    // go (there is no page scroll any more).
    resize_and_draw(cx, handle, 1200., 560.);
    set_all_time_covering(cx, handle, &shell, 24);
    wait_idle(cx, &shell);
    draw_frame(cx, handle);
    let zone = bounds(cx, handle, "summary:months-0");

    // Wheel the panel down first, so there is somewhere to jump back to.
    // The second row is tracked, because a 40 px scroll carries the first
    // row away entirely.
    let y_top = bounds(cx, handle, "summary:name-1").origin.y;
    wheel(cx, handle, viewport_centre(zone), 0., -40.);
    draw_frame(cx, handle);
    let y_scrolled = bounds(cx, handle, "summary:name-1").origin.y;
    assert!(y_scrolled < y_top, "the panel is scrolled down");

    // A horizontal swipe over the month zone moves the months…
    let x0 = cx.update(|cx| dash(cx, &shell).read(cx).summary_scroll.offset().x);
    wheel(cx, handle, viewport_centre(zone), 200., 0.);
    draw_frame(cx, handle);
    let x1 = cx.update(|cx| dash(cx, &shell).read(cx).summary_scroll.offset().x);
    assert_ne!(x1, x0, "the month strip scrolled sideways");

    // …and leaves the body exactly where it was.
    let y_after = bounds(cx, handle, "summary:name-1").origin.y;
    assert_eq!(
        y_after, y_scrolled,
        "the horizontal swipe left the rows' vertical position alone"
    );
}

/// 3.30: changing the range re-lands the month strip on its most recent
/// month — even after the user had scrolled away.
#[gpui::test]
fn changing_the_summary_range_lands_on_the_latest_month(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_summary_months(conn, 24));
    resize_and_draw(cx, handle, 1200., 1080.);
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.change_date_preset(DatePreset::Last12Months, window, cx)
        });
    });
    wait_until(cx, "12 months in the grid", |cx| {
        dash(cx, &shell).read(cx).summary.months.len() == 12
    });
    draw_frame(cx, handle);
    let (offset, max) = cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        (d.summary_scroll.offset().x, d.summary_scroll.max_offset().x)
    });
    assert!(max > px(0.), "twelve months overflow the month zone");
    assert!(
        (offset + max).abs() < px(1.),
        "the strip starts at its right end (offset {offset}, max {max})"
    );

    // Scroll away from the right end…
    let zone = bounds(cx, handle, "summary:months-0");
    wheel(cx, handle, viewport_centre(zone), 200., 0.);
    draw_frame(cx, handle);
    let scrolled = cx.update(|cx| dash(cx, &shell).read(cx).summary_scroll.offset().x);
    assert!(scrolled < max, "the strip is no longer at its right end");

    // …and change the range again: the latest month is beside `Total`.
    set_all_time_covering(cx, handle, &shell, 24);
    wait_until(cx, "24 months in the grid", |cx| {
        dash(cx, &shell).read(cx).summary.months.len() == 24
    });
    wait_idle(cx, &shell);
    draw_frame(cx, handle);
    let (offset, max) = cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        (d.summary_scroll.offset().x, d.summary_scroll.max_offset().x)
    });
    assert!(
        (offset + max).abs() < px(1.),
        "the new range lands scrolled to the last month"
    );
    let zone = bounds(cx, handle, "summary:months-0");
    let newest = bounds(cx, handle, "summary:cell:0:23");
    assert!(
        newest.right() > zone.origin.x && newest.origin.x < zone.right(),
        "the latest month is on screen"
    );
}

/// 3.100: forty spend parents, one transaction each in March or April
/// 2026, so the grid has far more rows than any panel height fits.
fn seed_forty_rows(conn: &financi_db::rusqlite::Connection) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-01-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    for line in 0..40i64 {
        let parent = financi_db::categories::create_parent(
            conn,
            &format!("Cat {line}"),
            CategoryKind::Expense,
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                       row_hash, posted_date, amount_cents,
                                       description_raw, category_id)
             VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?8)",
            (
                acct,
                import,
                line,
                format!("forty-hash-{line}"),
                if line % 2 == 0 {
                    "2026-03-10"
                } else {
                    "2026-04-10"
                },
                -1000 - line,
                "ONE-OFF SPEND",
                parent,
            ),
        )
        .unwrap();
    }
}

/// 3.100: a forty-row summary scrolls inside its panel — the rows
/// overflow, the always-visible vertical scrollbar paints inside the
/// frame, and the `Total` amounts stop short of it.
#[gpui::test]
fn a_forty_row_summary_scrolls_inside_its_panel(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_forty_rows);
    // Short enough that forty rows cannot fit the Summary frame.
    resize_and_draw(cx, handle, 1200., 560.);
    set_all_time(cx, handle, &shell);
    wait_idle(cx, &shell);
    settle(cx, handle);

    let (offset, max) = cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        (
            d.summary_rows_scroll.offset().y,
            d.summary_rows_scroll.max_offset().y,
        )
    });
    assert!(
        max > px(0.),
        "forty rows overflow the Summary panel: max offset {max:?}"
    );
    assert_eq!(offset, px(0.), "the rows start at the top");

    let panel = bounds(cx, handle, "panel:summary");
    let bar = bounds(cx, handle, "dashboard:summary-vscrollbar");
    assert!(
        f64::from(bar.origin.x) >= f64::from(panel.origin.x)
            && f64::from(bar.right()) <= f64::from(panel.right())
            && f64::from(bar.origin.y) >= f64::from(panel.origin.y)
            && f64::from(bar.bottom()) <= f64::from(panel.bottom()),
        "the scrollbar paints inside panel:summary\npanel: {panel:?}\nbar:   {bar:?}"
    );
    // The `Total` column (two months, so Total is column 2) must not sit
    // under the scrollbar overlay.
    let total = bounds(cx, handle, "summary:cell:0:2");
    assert!(
        f64::from(total.right()) <= f64::from(bar.origin.x) + 1.,
        "the Total amount must not sit under the scrollbar\namount: {total:?}\nbar: {bar:?}"
    );
}

/// 3.100: the Summary panel's own scroller keeps its position across a
/// filter change (the state.rs claim: the handle is page-owned, so only
/// re-entering the page sends it back to the top). Wheel the grid down,
/// apply a search that keeps every row, and the offset is unmoved.
#[gpui::test]
fn the_summary_scroller_survives_a_filter_change(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_forty_rows);
    resize_and_draw(cx, handle, 1200., 560.);
    set_all_time(cx, handle, &shell);
    wait_idle(cx, &shell);
    settle(cx, handle);

    // Wheel the panel down so there is a position to keep.
    let panel = bounds(cx, handle, "panel:summary");
    wheel(cx, handle, viewport_centre(panel), 0., -120.);
    draw_frame(cx, handle);
    let scrolled = cx.update(|cx| dash(cx, &shell).read(cx).summary_rows_scroll.offset().y);
    assert!(
        scrolled < px(0.),
        "the wheel scrolled the Summary panel down: {scrolled:?}"
    );

    // A filter change whose answer keeps all forty rows (every seeded
    // description matches): the grid reloads, the scroller stays put.
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.search_input
                .update(cx, |i, cx| i.set_value("ONE-OFF", window, cx));
            d.apply_search("ONE-OFF", window, cx);
        });
    });
    wait_until(cx, "the search keeps all forty rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 40
    });
    wait_idle(cx, &shell);
    draw_frame(cx, handle);

    let after = cx.update(|cx| dash(cx, &shell).read(cx).summary_rows_scroll.offset().y);
    assert_eq!(
        after, scrolled,
        "the filter change left the Summary scroller where it was"
    );
}

/// 3.30: when every month fits there is nothing to scroll and the
/// horizontal scrollbar does not show.
///
/// This runs at 1600 × 1260 rather than 1200 × 720 so the month zone is
/// comfortably wider than three 88 px columns even before 3.45 widened
/// the summary to the full page, and tall enough that 3.93's stacked
/// panel leaves the grid above the fold; the point stays that a range
/// that fits has nothing to scroll.
/// "Everything fits" needs a window wide enough for three months plus the
/// two pinned columns.
#[gpui::test]
fn a_short_summary_range_shows_no_horizontal_scrollbar(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_summary_months(conn, 3));
    resize_and_draw(cx, handle, 1600., 1260.);
    set_all_time_covering(cx, handle, &shell, 3);
    // 3.75: let every in-flight refresh land before the clamp frames — a
    // late summary result would re-stamp the stick-to-end sentinel and the
    // frames below would read it half-clamped.
    wait_idle(cx, &shell);
    // Two frames: the scroll handle clamps the app's stick-to-end sentinel
    // only on the pass after the new months first paint.
    draw_frame(cx, handle);
    draw_frame(cx, handle);
    let (offset, max) = cx.update(|cx| {
        let d = dash(cx, &shell).read(cx);
        (d.summary_scroll.offset().x, d.summary_scroll.max_offset().x)
    });
    assert_eq!(
        max,
        px(0.),
        "three months must fit the month zone without scrolling"
    );
    assert_eq!(offset, px(0.), "and nothing is scrolled");
    // The strip still reads as today: the newest month sits flush against
    // `Total`.
    let total = bounds(cx, handle, "summary:cell:0:3");
    let newest = bounds(cx, handle, "summary:cell:0:2");
    assert!(
        (total.origin.x - newest.right()).abs() < px(9.),
        "the months sit right-aligned beside the Total column"
    );
}

/// 3.102: the painted bounds of a selector, or `None` when the element
/// did not paint at all — the windowed-away cells have no node, and a
/// node collapsed to zero width paints nothing. `bounds` panics on those;
/// this reports both.
fn painted(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    sel: impl Into<String>,
) -> Option<Bounds<Pixels>> {
    let sel = sel.into();
    let mut window = VisualTestContext::from_window(handle, cx);
    window
        .debug_bounds(leaked(sel))
        .filter(|b| b.size.width > px(0.))
}

/// 3.102 T1: the Summary grid windows its months horizontally. Over a
/// 20-year range every summary frame builds only the visible columns
/// plus a small overscan — the cell counter stays far below
/// rows × months — and scrolling to either end still paints that end's
/// months while the far end is windowed out.
#[gpui::test]
fn summary_builds_only_visible_columns(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_on_file(cx, |conn| seed_summary_months(conn, 240));
    set_all_time_covering(cx, handle, &shell, 240);
    wait_until(cx, "summary rows", |cx| {
        !dash(cx, &shell).read(cx).summary.rows.is_empty()
    });
    let rows = cx.update(|cx| dash(cx, &shell).read(cx).summary.rows.len());
    // The window plan, mirrored from the panel: the built column span.
    let window = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let d = dash(cx, &shell).read(cx);
            (
                d.summary_scroll.offset().x,
                d.summary_viewport_w,
                d.summary_scroll.max_offset().x,
            )
        })
    };

    // The range change parked the strip at its right end (3.30); the
    // newest month paints, the oldest — 240 columns away — does not.
    // Frames have to be pumped: the width probe reports once a layout
    // has completed, and the windowed build follows that measurement.
    let (mut off, mut vp_w, mut max) = (px(1.), 0., px(0.));
    for _ in 0..8 {
        draw_frame(cx, handle);
        cx.run_until_parked();
        (off, vp_w, max) = window(cx);
        if vp_w > 0. && off == -max && painted(cx, handle, "summary:cell:0:239").is_some() {
            break;
        }
    }
    assert!(vp_w > 0., "the month zone's width probe has landed");
    assert!(
        max > px(0.) && off == -max,
        "the strip is parked at its right end: offset {off:?}, max {max:?}"
    );
    assert!(
        painted(cx, handle, "summary:cell:0:239").is_some(),
        "the newest month paints parked at the right end"
    );
    assert!(
        painted(cx, handle, "summary:cell:0:0").is_none(),
        "the oldest month is windowed out at the right end"
    );

    // Every settled frame builds a window, not the grid: well under
    // rows × 30 cells (240 months would be rows × 240 unwindowed).
    let built = summary_cells_built();
    assert!(
        built < rows * 30,
        "240 months × {rows} rows must build a window, not the grid: {built} cells"
    );

    // Wheel towards the left end (a positive delta walks that way,
    // 3.30) until the strip parks there: the oldest month paints, the
    // newest does not, and every frame on the way stays a window.
    let zone = bounds(cx, handle, "summary:months-0");
    for _ in 0..300 {
        wheel(cx, handle, viewport_centre(zone), 5_000., 0.);
        draw_frame(cx, handle);
        cx.run_until_parked();
        let built = summary_cells_built();
        assert!(
            built < rows * 30,
            "every windowed frame stays cheap while scrolling: {built} cells"
        );
        let (off, _, _) = window(cx);
        if off >= px(0.) {
            break;
        }
    }
    let (off, _, _) = window(cx);
    assert!(
        off >= px(0.),
        "the strip wheeled all the way to the left end: {off:?}"
    );
    assert!(
        painted(cx, handle, "summary:cell:0:0").is_some(),
        "the oldest month paints at the left end"
    );
    assert!(
        painted(cx, handle, "summary:cell:0:239").is_none(),
        "the newest month is windowed out at the left end"
    );
    let built = summary_cells_built();
    assert!(
        built < rows * 30,
        "the left end stays windowed: {built} cells"
    );

    // Wheel a step back rightwards: the window follows the handle (3.30's
    // shared-handle path still works windowed) and stays cheap.
    wheel(cx, handle, viewport_centre(zone), -500., 0.);
    draw_frame(cx, handle);
    cx.run_until_parked();
    let (off, _, _) = window(cx);
    assert!(
        off < px(0.),
        "wheeling back left scrolls the windowed strip: {off:?}"
    );
    let built = summary_cells_built();
    assert!(
        built < rows * 30,
        "a windowed strip still scrolls cheaply: {built} cells"
    );
}

/// 009 T4: `n_parents` spend parents over the last `months` months, one
/// spend per parent per month — the grid gets `n_parents` category rows
/// plus the three fixed totals rows, each across all `months` columns.
fn seed_summary_rows(conn: &financi_db::rusqlite::Connection, n_parents: usize, months: usize) {
    let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-01-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    let import = conn.last_insert_rowid();
    let mut parents = Vec::new();
    for ix in 0..n_parents {
        parents.push(
            financi_db::categories::create_parent(
                conn,
                &format!("Cat {ix}"),
                CategoryKind::Expense,
            )
            .unwrap(),
        );
    }
    // The last `months` months, oldest first, ending 2026-03.
    let mut dates: Vec<String> = Vec::with_capacity(months);
    let (mut year, mut month) = (2026usize, 3usize);
    for _ in 0..months {
        dates.push(format!("{year:04}-{month:02}-10"));
        if month == 1 {
            year -= 1;
            month = 12;
        } else {
            month -= 1;
        }
    }
    dates.reverse();
    let mut line = 0i64;
    for date in &dates {
        for parent in &parents {
            conn.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents,
                                           description_raw, category_id)
                 VALUES (?1, ?2, ?3, X'00', ?4, ?5, ?6, ?7, ?8)",
                (
                    acct,
                    import,
                    line,
                    format!("rowwin-hash-{line}"),
                    date,
                    -1000 - line,
                    "ROW WINDOW SPEND",
                    *parent,
                ),
            )
            .unwrap();
            line += 1;
        }
    }
}

/// 009 T2: the Summary grid windows its rows vertically. With 80 spend
/// parents over 24 months every settled frame builds only the visible
/// rows plus a small overscan — far below the full 83 × 24 grid — and
/// parked at the bottom the last row paints while the top rows are
/// windowed out.
#[gpui::test]
fn summary_builds_only_visible_rows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_on_file(cx, |conn| seed_summary_rows(conn, 80, 24));
    set_all_time_covering(cx, handle, &shell, 24);
    wait_until(cx, "summary rows", |cx| {
        !dash(cx, &shell).read(cx).summary.rows.is_empty()
    });
    let rows = cx.update(|cx| dash(cx, &shell).read(cx).summary.rows.len());
    assert_eq!(rows, 83, "80 parents plus the Income, Spend and Net rows");

    // The row window's plan, mirrored from the panel.
    let window = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let d = dash(cx, &shell).read(cx);
            (
                d.summary_rows_scroll.offset().y,
                d.summary_rows_scroll.max_offset().y,
                d.summary_viewport_h,
            )
        })
    };
    // The month strip parks at its right end after the range change
    // (3.30), so the row probes ride the newest month: the oldest
    // column is windowed out horizontally for every row and could
    // prove nothing about rows. Pump frames until the height probe has
    // landed — the first build plans its row window off the previous
    // frame's measurement.
    let (mut off, mut max, mut vp_h) = (px(0.), px(0.), 0.);
    for _ in 0..8 {
        draw_frame(cx, handle);
        cx.run_until_parked();
        (off, max, vp_h) = window(cx);
        if vp_h > 0. && painted(cx, handle, "summary:cell:0:23").is_some() {
            break;
        }
    }
    assert!(vp_h > 0., "the rows scroller's height probe has landed");
    assert!(
        max > px(0.),
        "83 rows overflow the Summary panel: max offset {max:?}"
    );
    assert_eq!(off, px(0.), "the rows start at the top");
    assert!(
        painted(cx, handle, "summary:cell:0:23").is_some(),
        "the top row paints at the top"
    );
    assert!(
        painted(cx, handle, "summary:cell:79:23").is_none(),
        "a bottom row is windowed out at the top"
    );
    let built = summary_cells_built();
    assert!(
        built < 40 * 30,
        "83 rows × 24 months must build a window, not the grid: {built} cells"
    );

    // Wheel down inside the panel's own scroller until it parks: every
    // settled frame on the way stays a window, then the bottom row
    // paints and the top row is windowed out.
    let scroller = bounds(cx, handle, "dashboard:summary-scroll");
    for _ in 0..300 {
        wheel(cx, handle, viewport_centre(scroller), 0., -5_000.);
        draw_frame(cx, handle);
        cx.run_until_parked();
        let built = summary_cells_built();
        assert!(
            built < 40 * 30,
            "every windowed frame stays cheap while scrolling: {built} cells"
        );
        let (off, max, _) = window(cx);
        if off == -max {
            break;
        }
    }
    let (off, max, _) = window(cx);
    assert!(
        off == -max && max > px(0.),
        "the rows wheeled all the way to the bottom: offset {off:?}, max {max:?}"
    );
    assert!(
        painted(cx, handle, "summary:cell:79:23").is_some(),
        "row 79 paints at the bottom"
    );
    assert!(
        painted(cx, handle, "summary:cell:0:23").is_none(),
        "the top row is windowed out at the bottom"
    );
    let built = summary_cells_built();
    assert!(built < 40 * 30, "the bottom stays windowed: {built} cells");
}
