//! The dock itself (3.100): four frames by default, dragging a title on
//! to another panel's title tabs them, tabs switch the shown panel, and
//! divider drags resize the panels either side — clamping at the minimum
//! sizes.
//!
//! Drags follow base's own test pattern: press, a few moves with the
//! button held, release. The title row is the drag handle, so a panel
//! moves by its title; a drop on another group's *title* joins it as a
//! tab (a drop on a content body splits that group instead).

use gpui_kit::MouseButton;

use super::layout::open_dashboard_for_geometry;
use super::summary::click_summary_cell;
use super::*;
use crate::ui::dashboard::dock::{DOCK_GUTTER, panel_min};

/// The dashboard at `w` × `h` with the demo data, probes settled.
fn open(cx: &mut TestAppContext, w: f32, h: f32) -> AnyWindowHandle {
    let (handle, _shell) = open_dashboard_for_geometry(cx, w, h);
    settle(cx, handle);
    handle
}

/// Press at `from`, move in `steps` increments to `to`, release.
pub(super) fn drag(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    from: Point<Pixels>,
    to: Point<Pixels>,
    steps: i32,
) {
    let mut window = VisualTestContext::from_window(handle, cx);
    window.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    for i in 1..=steps {
        let f = i as f32 / steps as f32;
        let x = f32::from(from.x) + (f32::from(to.x) - f32::from(from.x)) * f;
        let y = f32::from(from.y) + (f32::from(to.y) - f32::from(from.y)) * f;
        window.simulate_mouse_move(
            point(px(x), px(y)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
    }
    window.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
}

/// Press at `from` and move to `to` in `steps` increments, but hold the
/// button: the drag stays live so the test can paint a frame and probe
/// what the running drag shows (020 T2).
fn drag_hold(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    from: Point<Pixels>,
    to: Point<Pixels>,
    steps: i32,
) {
    let mut window = VisualTestContext::from_window(handle, cx);
    window.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    for i in 1..=steps {
        let f = i as f32 / steps as f32;
        let x = f32::from(from.x) + (f32::from(to.x) - f32::from(from.x)) * f;
        let y = f32::from(from.y) + (f32::from(to.y) - f32::from(from.y)) * f;
        window.simulate_mouse_move(
            point(px(x), px(y)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
    }
}

/// Release a held drag at `at`.
fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Point<Pixels>) {
    let mut window = VisualTestContext::from_window(handle, cx);
    window.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
}

/// The default layout: five frames, each titled, and no tab strip —
/// tabs appear only once two panels share a group.
#[gpui::test]
fn the_default_dock_shows_five_panels_without_tabs(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    for name in ["chart", "forecast", "stacked", "summary", "table"] {
        assert!(
            paints(cx, handle, format!("panel:{name}")),
            "the default dock shows the {name} panel"
        );
        assert!(
            paints(cx, handle, format!("dashboard:title:{name}")),
            "the {name} panel's frame carries its title"
        );
    }
    assert!(
        !paints(cx, handle, "dashboard:tab:chart"),
        "a dock of single-panel groups shows no tab strip"
    );
}

/// Dragging the Summary title on to the Chart frame's title tabs them:
/// both become tabs of one group, the Summary frame leaves its old spot,
/// and the other two panels keep their places.
#[gpui::test]
fn dragging_a_title_on_to_another_panel_tabs_them(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart_title = bounds(cx, handle, "dashboard:title:chart");
    let stacked_before = bounds(cx, handle, "panel:stacked");

    drag(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(chart_title.origin.x) + 60.),
            px(f32::from(chart_title.origin.y) + 8.),
        ),
        12,
    );
    settle(cx, handle);

    assert!(
        paints(cx, handle, "dashboard:tab:summary"),
        "the moved panel appears as a tab of the Chart group"
    );
    assert!(
        paints(cx, handle, "dashboard:tab:chart"),
        "the panel it joined appears as a tab too"
    );
    assert!(
        !paints(cx, handle, "panel:summary"),
        "the Summary panel no longer has a frame of its own"
    );
    let stacked_after = bounds(cx, handle, "panel:stacked");
    assert!(
        (f32::from(stacked_after.origin.y) - f32::from(stacked_before.origin.y)).abs() < 2.0
            && (f32::from(stacked_after.origin.x) - f32::from(stacked_before.origin.x)).abs() < 2.0,
        "the panels the drag did not touch keep their places\nbefore: {stacked_before:?}\nafter:  {stacked_after:?}"
    );
}

/// With two panels in one group, clicking a tab switches which panel's
/// content the frame shows.
#[gpui::test]
fn clicking_a_tab_switches_the_shown_panel(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    // Tab Summary on to Chart first.
    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart_title = bounds(cx, handle, "dashboard:title:chart");
    drag(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(chart_title.origin.x) + 60.),
            px(f32::from(chart_title.origin.y) + 8.),
        ),
        12,
    );
    settle(cx, handle);

    click(cx, handle, "dashboard:tab:summary");
    settle(cx, handle);
    assert!(
        paints(cx, handle, "summary:name-0"),
        "clicking the Summary tab shows the Summary panel"
    );
    assert!(
        !paints(cx, handle, "chart:plot"),
        "the hidden Chart panel draws nothing"
    );

    click(cx, handle, "dashboard:tab:chart");
    settle(cx, handle);
    assert!(
        paints(cx, handle, "chart:plot"),
        "clicking the Chart tab shows the Chart panel again"
    );
    assert!(
        !paints(cx, handle, "summary:name-0"),
        "the Summary panel is hidden once Chart is shown"
    );
}

/// 3.100: a move does not cut a panel off its data. Tab Summary into
/// the Chart group, then reach every panel from the new arrangement:
/// a selection made *inside the moved panel* (its summary cell), a
/// search filter, and a drill-down from the legend chip each update
/// the state, the table and the bar panels react, and the tabbed-away
/// panel shows the same result when its tab is clicked.
#[gpui::test]
fn after_a_move_filters_drill_down_and_selection_reach_every_panel(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_chart_rows);
    wait_until(cx, "table loaded", |cx| {
        dash(cx, &shell).read(cx).row_count == 4
    });
    settle(cx, handle);
    let food = cx.update(|cx| top_category_id(&shell, cx, "Food"));

    // Move: Summary tabs on to Chart, and the group opens on Chart.
    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart_title = bounds(cx, handle, "dashboard:title:chart");
    drag(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(chart_title.origin.x) + 60.),
            px(f32::from(chart_title.origin.y) + 8.),
        ),
        12,
    );
    settle(cx, handle);
    click(cx, handle, "dashboard:tab:chart");
    settle(cx, handle);

    // Selection: a summary cell click inside the *moved* panel, driven
    // from its tab, filters the table and records both filter halves.
    click(cx, handle, "dashboard:tab:summary");
    settle(cx, handle);
    click_summary_cell(cx, handle, &shell, Some(food), Some("2026-11"));
    wait_until(cx, "the moved panel's cell filters the table", |cx| {
        let d = dash(cx, &shell).read(cx);
        d.filter.summary_month.as_deref() == Some("2026-11")
            && d.filter.legend_selection == Some(LegendSelection::Category(food))
            && d.row_count == 2
    });
    // The panels that did not move react too.
    assert!(
        paints(cx, handle, "stacked:plot"),
        "the Monthly bars still paint under the new filter"
    );
    assert!(
        paints(cx, handle, "panel:table"),
        "the table frame keeps its place in the dock"
    );
    click(cx, handle, "dashboard:tab:chart");
    settle(cx, handle);
    assert!(
        paints(cx, handle, "chart:plot"),
        "the tabbed Chart panel paints under the summary-cell filter"
    );

    // Clear the selection (the same cell again) and check the restore
    // reaches the moved panel as well.
    click(cx, handle, "dashboard:tab:summary");
    settle(cx, handle);
    click_summary_cell(cx, handle, &shell, Some(food), Some("2026-11"));
    wait_until(cx, "all rows back", |cx| {
        dash(cx, &shell).read(cx).row_count == 4
    });

    // Filter: a search term narrows the table *and* the summary grid
    // (3.46 view-wide narrowing), reaching the moved panel behind its
    // tab: only Transport keeps a row.
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.search_input
                .update(cx, |i, cx| i.set_value("CITY BUS", window, cx));
            d.apply_search("CITY BUS", window, cx);
        });
    });
    wait_until(cx, "the search narrows the table", |cx| {
        dash(cx, &shell).read(cx).row_count == 1
    });
    let rows: Vec<String> = cx.update(|cx| {
        dash(cx, &shell)
            .read(cx)
            .summary_rows()
            .iter()
            .map(|r| r.name.to_string())
            .collect()
    });
    assert!(
        rows.iter().any(|n| n == "Transport") && !rows.iter().any(|n| n == "Food"),
        "the search narrowing reaches the moved Summary panel: {rows:?}"
    );
    assert!(
        paints(cx, handle, "summary:name-0"),
        "the tabbed Summary panel paints under the search filter"
    );
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| {
            d.search_input
                .update(cx, |i, cx| i.set_value("", window, cx));
            d.apply_search("", window, cx);
        });
    });
    wait_until(cx, "clearing the search restores the rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 4
    });

    // Drill-down: a legend chip on the tabbed Chart panel drills the
    // chart to Food's children and filters the table…
    click(cx, handle, "dashboard:tab:chart");
    settle(cx, handle);
    click_chart_legend(cx, handle, &shell, Some(food));
    wait_until(cx, "chart drilled to Food's children", |cx| {
        let d = dash(cx, &shell).read(cx);
        d.filter.chart_parent == Some(food)
            && d.row_count == 2
            && d.chart_rows
                .iter()
                .map(|r| r.name.as_str())
                .eq(["Groceries", "Restaurants"])
    });
    // …and the moved Summary panel still paints behind its tab — the
    // dock keeps every panel live after a move (the grid itself is not
    // narrowed by the drill, 3.46).
    click(cx, handle, "dashboard:tab:summary");
    settle(cx, handle);
    assert!(
        paints(cx, handle, "summary:name-0"),
        "the moved panel paints under the drilled-down state"
    );
}

/// 010: each panel subscribes only to the change bits it paints from.
/// A summary-only change (the `SELECTION` bit the summary cell, month
/// and drill-down write) repaints the panels that paint from it and
/// leaves the table panel alone; the table repaints for the bits it
/// *does* read (proven with a `DATA` event through the same door).
#[gpui::test]
fn table_panel_ignores_summary_only_changes(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, seed_chart_rows);
    wait_until(cx, "table loaded", |cx| {
        dash(cx, &shell).read(cx).row_count == 4
    });
    resize_and_draw(cx, handle, 1200., 720.);
    settle(cx, handle);
    let (table, chart) = cx.update(|cx| dash(cx, &shell).read(cx).panel_renders(cx));
    assert!(
        table > 0 && chart > 0,
        "the dock has painted the table and chart panels: table {table}, chart {chart}"
    );

    // A summary-only change: exactly the bit a summary-cell click emits.
    cx.update(|cx| {
        dash(cx, &shell).update(cx, |d, cx| d.changed(DashboardChanges::SELECTION, cx));
    });
    settle(cx, handle);
    let (table2, chart2) = cx.update(|cx| dash(cx, &shell).read(cx).panel_renders(cx));
    assert_eq!(
        table2, table,
        "a SELECTION-only change never repaints the table panel"
    );
    assert!(
        chart2 > chart,
        "the chart panel, which does paint from SELECTION, repaints: {chart} -> {chart2}"
    );

    // Control through the same door: the bit the table paints from.
    cx.update(|cx| {
        dash(cx, &shell).update(cx, |d, cx| d.changed(DashboardChanges::DATA, cx));
    });
    settle(cx, handle);
    let (table3, _) = cx.update(|cx| dash(cx, &shell).read(cx).panel_renders(cx));
    assert!(
        table3 > table2,
        "a DATA change does repaint the table panel: {table2} -> {table3}"
    );
}

/// Dropping the Summary title on the Chart panel's right half splits
/// that frame: Summary lands to Chart's right, side by side, and the
/// two stay separate frames (no tab group).
#[gpui::test]
fn dropping_a_title_on_a_panels_right_half_moves_it_there(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart = bounds(cx, handle, "panel:chart");

    drag(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(chart.origin.x) + f32::from(chart.size.width) * 0.8),
            px(f32::from(chart.origin.y) + f32::from(chart.size.height) * 0.6),
        ),
        12,
    );
    settle(cx, handle);

    // Both panels are visible as their own frames, Summary to Chart's
    // right, and no tab strip appeared.
    let chart_after = bounds(cx, handle, "panel:chart");
    let summary_after = bounds(cx, handle, "panel:summary");
    assert!(
        f32::from(summary_after.origin.x)
            >= f32::from(chart_after.origin.x) + f32::from(chart_after.size.width) - 2.,
        "the Summary panel sits to the right of the Chart panel\nchart:   {chart_after:?}\nsummary: {summary_after:?}"
    );
    assert!(
        (f32::from(summary_after.origin.y) - f32::from(chart_after.origin.y)).abs() < 2.,
        "the two frames share a row\nchart:   {chart_after:?}\nsummary: {summary_after:?}"
    );
    assert!(
        !paints(cx, handle, "dashboard:tab:summary"),
        "a drop on the content body splits, it does not tab"
    );
}

/// 032 AC1 + AC2: dropping the Summary title on the Chart panel's
/// bottom half stacks the two in the top row — the row grows to at
/// least their summed minimum frame heights (the scroll content grows
/// with it, the row below keeps its height) and no two panel frames
/// overlap.
#[gpui::test]
fn stacking_a_panel_in_a_row_grows_the_row(cx: &mut TestAppContext) {
    let (handle, shell) = open_dashboard_for_geometry(cx, 1200., 720.);
    settle(cx, handle);
    let table_before = bounds(cx, handle, "panel:table");

    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart = bounds(cx, handle, "panel:chart");
    drag(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(chart.origin.x) + f32::from(chart.size.width) * 0.5),
            px(f32::from(chart.origin.y) + f32::from(chart.size.height) * 0.8),
        ),
        12,
    );
    settle(cx, handle);

    // AC1: every panel is a frame clearing its minimum height, and no
    // two frames intersect (shared edges may touch within a pixel).
    let names = ["chart", "stacked", "summary", "table", "forecast"];
    let mut frames = Vec::new();
    for name in names {
        let b = bounds(cx, handle, format!("panel:{name}"));
        let floor = f32::from(panel_min(name).1) + 2. * f32::from(DOCK_GUTTER) - 1.;
        assert!(
            f32::from(b.size.height) >= floor,
            "the {name} panel clears its minimum height\n{b:?}"
        );
        frames.push((name, b));
    }
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            let (na, a) = &frames[i];
            let (nb, b) = &frames[j];
            let x = (f32::from(a.origin.x + a.size.width)
                .min(f32::from(b.origin.x + b.size.width))
                - f32::from(a.origin.x).max(f32::from(b.origin.x)))
            .max(0.);
            let y = (f32::from(a.origin.y + a.size.height)
                .min(f32::from(b.origin.y + b.size.height))
                - f32::from(a.origin.y).max(f32::from(b.origin.y)))
            .max(0.);
            assert!(
                x <= 1. || y <= 1.,
                "the {na} and {nb} frames overlap\n{na}: {a:?}\n{nb}: {b:?}"
            );
        }
    }

    // AC2: the stacked row is at least the sum of the two panels'
    // minimum frame heights, the scroll content grew by the
    // difference, and the rows below kept their heights.
    let heights = cx.update(|cx| dash(cx, &shell).read(cx).dock_row_heights.clone());
    assert_eq!(heights.len(), 3, "the row stack kept its rows");
    let min_stack = 2. * (f32::from(panel_min("chart").1) + 2. * f32::from(DOCK_GUTTER));
    assert!(
        f32::from(heights[0]) >= min_stack - 1.,
        "the row holding Chart and Summary fits both minimums\nheights: {heights:?}"
    );
    let viewport =
        f32::from(cx.update(|cx| dash(cx, &shell).read(cx).dock_scroll.bounds().size.height));
    let share = viewport / 3.;
    for h in heights.iter().skip(1) {
        assert!(
            f32::from(*h) >= share - 1.,
            "the row below the stacked one kept its height\nheights: {heights:?}"
        );
    }
    let total: f32 = heights.iter().map(|h| f32::from(*h)).sum();
    assert!(
        total >= viewport + min_stack - share - 4.,
        "the page grew past the viewport by the row's growth: {total} vs {viewport}"
    );
    let table_after = bounds(cx, handle, "panel:table");
    assert!(
        (f32::from(table_after.size.height) - f32::from(table_before.size.height)).abs() < 2.,
        "the row below kept its height\nbefore: {table_before:?}\nafter: {table_after:?}"
    );
}

/// 3.102 AC2: dragging a row's bottom divider changes only that row's
/// height — the row below keeps its own (pushed down by the move, so
/// the page grows), and dragging up stops at the row's tallest panel
/// minimum instead of eating the next row.
#[gpui::test]
fn resizing_a_row_changes_only_its_height(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    let chart_before = bounds(cx, handle, "panel:chart");
    let summary_before = bounds(cx, handle, "panel:summary");
    let table_before = bounds(cx, handle, "panel:table");
    // The row divider: the band straddling the two rows' shared edge.
    let grab = point(
        px(f32::from(chart_before.origin.x) + 40.),
        px(f32::from(chart_before.origin.y) + f32::from(chart_before.size.height) - 2.),
    );

    drag(
        cx,
        handle,
        grab,
        point(grab.x, px(f32::from(grab.y) + 100.)),
        8,
    );
    settle(cx, handle);

    let chart_after = bounds(cx, handle, "panel:chart");
    let stacked_after = bounds(cx, handle, "panel:stacked");
    let summary_after = bounds(cx, handle, "panel:summary");
    let table_after = bounds(cx, handle, "panel:table");
    assert!(
        (f32::from(chart_after.size.height) - (f32::from(chart_before.size.height) + 100.)).abs()
            < 4.,
        "the dragged row grew by the drag\nbefore: {chart_before:?}\nafter:  {chart_after:?}"
    );
    assert!(
        (f32::from(stacked_after.size.height) - f32::from(chart_after.size.height)).abs() < 2.,
        "the whole row grew together\nstacked: {stacked_after:?}"
    );
    assert!(
        (f32::from(summary_after.size.height) - f32::from(summary_before.size.height)).abs() < 2.,
        "the row below kept its height\nbefore: {summary_before:?}\nafter:  {summary_after:?}"
    );
    assert!(
        (f32::from(table_after.size.height) - f32::from(table_before.size.height)).abs() < 2.,
        "the row below kept its height\nbefore: {table_before:?}\nafter:  {table_after:?}"
    );
    assert!(
        (f32::from(summary_after.origin.y) - (f32::from(summary_before.origin.y) + 100.)).abs()
            < 4.,
        "the row below was pushed down, not squeezed\nbefore: {summary_before:?}\nafter:  {summary_after:?}"
    );

    // And up: the row stops at its tallest panel's minimum (160 px
    // plus the 6 px ring), the page shrinking along with it.
    drag(
        cx,
        handle,
        point(
            grab.x,
            px(f32::from(chart_after.origin.y) + f32::from(chart_after.size.height) - 2.),
        ),
        point(grab.x, px(f32::from(grab.y) - 600.)),
        10,
    );
    settle(cx, handle);
    let chart_clamped = bounds(cx, handle, "panel:chart");
    let floor = f32::from(panel_min("chart").1) + 2. * f32::from(DOCK_GUTTER) - 1.;
    assert!(
        f32::from(chart_clamped.size.height) >= floor,
        "a row never goes under its tallest panel's minimum: {chart_clamped:?}"
    );
    let summary_clamped = bounds(cx, handle, "panel:summary");
    assert!(
        (f32::from(summary_clamped.size.height) - f32::from(summary_before.size.height)).abs() < 2.,
        "the row below still kept its height\nbefore: {summary_before:?}\nafter:  {summary_clamped:?}"
    );
}

/// 3.102 AC1 + AC5: the body below the pinned filter row is a scrolling
/// page of rows. Growing a row past the viewport shows the always-on
/// bar and never moves the filter row; the wheel over the transactions
/// table still scrolls the table inside its own panel, while the wheel
/// over the (unscrollable) chart scrolls the page.
#[gpui::test]
fn dashboard_rows_scroll_when_taller_than_viewport(cx: &mut TestAppContext) {
    let (handle, shell) = open_dashboard_for_geometry(cx, 1200., 720.);
    settle(cx, handle);
    // The default: three rows of equal height, tiling the viewport.
    let chart = bounds(cx, handle, "panel:chart");
    let table = bounds(cx, handle, "panel:table");
    assert!(
        (f32::from(chart.size.height) - f32::from(table.size.height)).abs() < 2.,
        "the default rows are equal height\nchart: {chart:?}\ntable: {table:?}"
    );
    assert!(
        !paints(cx, handle, "dashboard:vscrollbar"),
        "no bar while the rows fit the viewport"
    );
    let filters_top = f32::from(bounds(cx, handle, "filters:region").origin.y);

    // Grow the top row 300 px — well past the bottom of the window.
    let grab = point(
        px(f32::from(chart.origin.x) + 40.),
        px(f32::from(chart.origin.y) + f32::from(chart.size.height) - 2.),
    );
    drag(
        cx,
        handle,
        grab,
        point(grab.x, px(f32::from(grab.y) + 300.)),
        10,
    );
    settle(cx, handle);

    assert!(
        paints(cx, handle, "dashboard:vscrollbar"),
        "the bar shows while the rows overflow the viewport"
    );
    let table_after = bounds(cx, handle, "panel:table");
    assert!(
        f32::from(table_after.origin.y) + f32::from(table_after.size.height) > 721.,
        "the page grew past the window instead of squeezing the row\n{table_after:?}"
    );
    assert_eq!(
        f32::from(bounds(cx, handle, "filters:region").origin.y),
        filters_top,
        "the filter row stays pinned while the rows overflow"
    );

    // The wheel over the transactions table scrolls the table inside
    // its panel, not the page.
    let at = viewport_centre(bounds(cx, handle, "panel:table"));
    wheel(cx, handle, at, 0., -120.);
    draw_frame(cx, handle);
    assert_eq!(
        cx.update(|cx| dash(cx, &shell).read(cx).dock_scroll.offset().y),
        px(0.),
        "the wheel over the table reached the page instead of the table"
    );

    // The wheel over the chart — a panel with nothing to scroll —
    // scrolls the page, and the filter row still does not move.
    let at = viewport_centre(bounds(cx, handle, "panel:chart"));
    wheel(cx, handle, at, 0., -120.);
    draw_frame(cx, handle);
    let off = cx.update(|cx| dash(cx, &shell).read(cx).dock_scroll.offset().y);
    assert_ne!(
        off,
        px(0.),
        "the wheel over an unscrollable panel body did not scroll the page"
    );
    assert_eq!(
        f32::from(bounds(cx, handle, "filters:region").origin.y),
        filters_top,
        "scrolling the page moved the filter row"
    );
}

/// Dragging the divider between the two top panels moves it: the left
/// panel gains exactly the width the right one loses.
#[gpui::test]
fn dragging_a_divider_resizes_the_panels_either_side(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    let chart_before = bounds(cx, handle, "panel:chart");
    let stacked_before = bounds(cx, handle, "panel:stacked");
    // Frames tile flush; the handle band straddles their shared edge.
    let grab = point(
        px(f32::from(chart_before.origin.x) + f32::from(chart_before.size.width) - 2.),
        px(f32::from(chart_before.origin.y) + 40.),
    );

    drag(
        cx,
        handle,
        grab,
        point(px(f32::from(grab.x) + 120.), grab.y),
        8,
    );
    settle(cx, handle);

    let chart_after = bounds(cx, handle, "panel:chart");
    let stacked_after = bounds(cx, handle, "panel:stacked");
    let gained = f32::from(chart_after.size.width) - f32::from(chart_before.size.width);
    let lost = f32::from(stacked_before.size.width) - f32::from(stacked_after.size.width);
    assert!(
        gained > 40.,
        "the Chart panel grew when its divider was dragged right\nbefore: {chart_before:?}\nafter:  {chart_after:?}"
    );
    assert!(
        (gained - lost).abs() < 2.,
        "the Monthly panel gave up exactly what Chart gained\nchart: {chart_before:?} -> {chart_after:?}\nstacked: {stacked_before:?} -> {stacked_after:?}"
    );
}

/// A divider drag far past the minimum stops at it: neither panel goes
/// below its minimum frame size, and the row still fills the page.
#[gpui::test]
fn a_divider_drag_clamps_at_the_minimum_size(cx: &mut TestAppContext) {
    let handle = open(cx, 1200., 720.);
    let chart_before = bounds(cx, handle, "panel:chart");
    let stacked_before = bounds(cx, handle, "panel:stacked");
    let grab = point(
        px(f32::from(chart_before.origin.x) + f32::from(chart_before.size.width) - 2.),
        px(f32::from(chart_before.origin.y) + 40.),
    );

    // 600 px right: far more than the Monthly panel can give up.
    drag(
        cx,
        handle,
        grab,
        point(px(f32::from(grab.x) + 600.), grab.y),
        10,
    );
    settle(cx, handle);

    let chart_after = bounds(cx, handle, "panel:chart");
    let stacked_after = bounds(cx, handle, "panel:stacked");
    // The frame carries a min of the panel min plus its 6 px ring.
    let stacked_floor = f32::from(panel_min("stacked").0) + 2. * f32::from(DOCK_GUTTER) - 1.;
    assert!(
        f32::from(stacked_after.size.width) >= stacked_floor,
        "the Monthly panel is never narrower than its minimum: {:?}",
        stacked_after.size.width
    );
    let chart_floor = f32::from(panel_min("chart").0) + 2. * f32::from(DOCK_GUTTER) - 1.;
    assert!(
        f32::from(chart_after.size.width) >= chart_floor,
        "the Chart panel is never narrower than its minimum: {:?}",
        chart_after.size.width
    );
    // The row was re-balanced, not shrunk: it spans the same width.
    let span = |l: &Bounds<Pixels>, r: &Bounds<Pixels>| {
        f32::from(r.origin.x) + f32::from(r.size.width) - f32::from(l.origin.x)
    };
    assert!(
        (span(&chart_after, &stacked_after) - span(&chart_before, &stacked_before)).abs() < 2.,
        "the top row still fills the page after clamping"
    );
}

/// 020 AC3: while a panel is being dragged, a "Drop here for a new row"
/// zone appears at the bottom; dropping the Chart panel on it moves it
/// out of its row and into a new row of one below the last.
#[gpui::test]
fn drag_panel_to_new_row(cx: &mut TestAppContext) {
    let (handle, shell) = open_dashboard_for_geometry(cx, 1200., 720.);
    settle(cx, handle);
    assert!(
        !paints(cx, handle, "dashboard:new-row-drop"),
        "no new-row zone while nothing is being dragged"
    );

    let title = bounds(cx, handle, "dashboard:title:chart");
    let forecast = bounds(cx, handle, "panel:forecast");
    // The zone pins to the bottom of the dock; aim inside it.
    let to = point(
        px(f32::from(forecast.origin.x) + f32::from(forecast.size.width) / 2.),
        px(f32::from(forecast.origin.y) + f32::from(forecast.size.height) - 28.),
    );
    drag_hold(
        cx,
        handle,
        point(
            px(f32::from(title.origin.x) + 60.),
            px(f32::from(title.origin.y) + 8.),
        ),
        to,
        12,
    );
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "dashboard:new-row-drop"),
        "the new-row zone shows while a panel is being dragged"
    );
    release(cx, handle, to);
    settle(cx, handle);

    assert!(
        !paints(cx, handle, "dashboard:new-row-drop"),
        "the zone is gone once the drag ends"
    );
    let chart = bounds(cx, handle, "panel:chart");
    let summary = bounds(cx, handle, "panel:summary");
    assert!(
        f32::from(chart.origin.y) > f32::from(summary.origin.y),
        "the Chart panel now sits in a row below the old last one\nchart:   {chart:?}\nsummary: {summary:?}"
    );
    assert!(
        paints(cx, handle, "panel:stacked"),
        "the row Chart left keeps the panel it still had"
    );
    assert!(
        !paints(cx, handle, "dashboard:tab:chart"),
        "the new row holds the Chart panel on its own"
    );
    let heights = cx.update(|cx| dash(cx, &shell).read(cx).dock_row_heights.clone());
    assert_eq!(heights.len(), 4, "the new row joined the saved row heights");
}

/// 020 AC3: a row whose last panel leaves disappears — emptied by
/// tabbing its one panel on to another group, the row stack loses the
/// row and its `dock_row_heights` entry with it.
#[gpui::test]
fn row_disappears_when_emptied(cx: &mut TestAppContext) {
    let (handle, shell) = open_dashboard_for_geometry(cx, 1200., 720.);
    settle(cx, handle);

    // Table moves up into the top row — dropped on the Monthly panel's
    // right edge, it joins that row.
    let stacked = bounds(cx, handle, "panel:stacked");
    let table_title = bounds(cx, handle, "dashboard:title:table");
    drag(
        cx,
        handle,
        point(
            px(f32::from(table_title.origin.x) + 60.),
            px(f32::from(table_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(stacked.origin.x) + f32::from(stacked.size.width) * 0.85),
            px(f32::from(stacked.origin.y) + f32::from(stacked.size.height) * 0.5),
        ),
        12,
    );
    settle(cx, handle);
    let chart = bounds(cx, handle, "panel:chart");
    let table = bounds(cx, handle, "panel:table");
    assert!(
        (f32::from(table.origin.y) - f32::from(chart.origin.y)).abs() < 2.,
        "the Transactions panel joined the top row\nchart: {chart:?}\ntable: {table:?}"
    );

    // Now the bottom row holds Summary alone; tabbing it on to Chart
    // takes the row's last panel away.
    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart_title = bounds(cx, handle, "dashboard:title:chart");
    drag(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        point(
            px(f32::from(chart_title.origin.x) + 60.),
            px(f32::from(chart_title.origin.y) + 8.),
        ),
        12,
    );
    settle(cx, handle);

    assert!(
        paints(cx, handle, "dashboard:tab:summary"),
        "Summary tabbed into the Chart group"
    );
    assert!(
        !paints(cx, handle, "panel:summary"),
        "Summary no longer has a frame of its own"
    );
    let heights = cx.update(|cx| dash(cx, &shell).read(cx).dock_row_heights.clone());
    assert_eq!(
        heights.len(),
        2,
        "the emptied row is gone from the row stack and its saved height \
         with it (the merged row and the forecast row are left)"
    );
    let merged = bounds(cx, handle, "panel:chart+summary");
    let table = bounds(cx, handle, "panel:table");
    assert!(
        (f32::from(table.origin.y) - f32::from(merged.origin.y)).abs() < 2.,
        "one row is left and the panels share it\nmerged: {merged:?}\ntable: {table:?}"
    );
}

/// 020 AC3: a row holds at most three panels — dragging a fourth on to
/// its edge shows no drop indicator and moves nothing.
#[gpui::test]
fn fourth_panel_refused(cx: &mut TestAppContext) {
    let (handle, shell) = open_dashboard_for_geometry(cx, 1200., 720.);
    settle(cx, handle);

    // Fill the top row to three: Summary on the Chart panel's right
    // edge. A row with room shows the drop indicator while hovering.
    let summary_title = bounds(cx, handle, "dashboard:title:summary");
    let chart = bounds(cx, handle, "panel:chart");
    let to = point(
        px(f32::from(chart.origin.x) + f32::from(chart.size.width) * 0.85),
        px(f32::from(chart.origin.y) + f32::from(chart.size.height) * 0.5),
    );
    drag_hold(
        cx,
        handle,
        point(
            px(f32::from(summary_title.origin.x) + 60.),
            px(f32::from(summary_title.origin.y) + 8.),
        ),
        to,
        12,
    );
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "dashboard:drop-indicator"),
        "a row with room offers the drop indicator"
    );
    release(cx, handle, to);
    settle(cx, handle);
    assert!(
        paints(cx, handle, "panel:summary"),
        "Summary joined the top row"
    );

    // The row is full now: dragging Table on to its edge shows nothing.
    let summary = bounds(cx, handle, "panel:summary");
    let table_title = bounds(cx, handle, "dashboard:title:table");
    let hover = point(
        px(f32::from(summary.origin.x) + f32::from(summary.size.width) * 0.9),
        px(f32::from(summary.origin.y) + f32::from(summary.size.height) * 0.5),
    );
    drag_hold(
        cx,
        handle,
        point(
            px(f32::from(table_title.origin.x) + 60.),
            px(f32::from(table_title.origin.y) + 8.),
        ),
        hover,
        12,
    );
    draw_frame(cx, handle);
    assert!(
        paints(cx, handle, "dashboard:new-row-drop"),
        "the drag is live (the frame shows the new-row zone)"
    );
    assert!(
        !paints(cx, handle, "dashboard:drop-indicator"),
        "no drop indicator on a row that already holds three panels"
    );
    // Release back over the Table title: the drag lands nowhere.
    release(
        cx,
        handle,
        point(
            px(f32::from(table_title.origin.x) + 60.),
            px(f32::from(table_title.origin.y) + 8.),
        ),
    );
    settle(cx, handle);

    assert!(
        paints(cx, handle, "panel:table"),
        "the Transactions panel kept its frame"
    );
    let chart_after = bounds(cx, handle, "panel:chart");
    let table_after = bounds(cx, handle, "panel:table");
    assert!(
        f32::from(table_after.origin.y)
            > f32::from(chart_after.origin.y) + f32::from(chart_after.size.height) - 2.,
        "the Transactions panel stayed in its own row\nchart: {chart_after:?}\ntable: {table_after:?}"
    );
    assert!(
        paints(cx, handle, "panel:stacked") && paints(cx, handle, "panel:summary"),
        "the filled row is unchanged"
    );
    let heights = cx.update(|cx| dash(cx, &shell).read(cx).dock_row_heights.clone());
    assert_eq!(heights.len(), 3, "no row was added by the refused drop");
}
