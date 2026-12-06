//! The summary grid panel (3.6, its own entity since 3.97): the
//! category × month grid, its row views and cell/month/expand handlers,
//! and the `SummaryPanel` entity. Split out of
//! `ui/dashboard_chart.rs`; the render methods stay on
//! [`DashboardState`] (see [`super::chart`]'s header).

use super::*;
use crate::ui::widgets::*;
use gpui_kit::base::dock::{Panel, PanelEvent};

// 3.102 test hook: the month cells (grid cells, `Total` cells and month
// headings) the last summary frame built. A windowed frame builds a
// viewport-sized window, not the whole grid;
// `ui/tests/dashboard/summary_scroll.rs` reads it per settled frame.
#[cfg(test)]
thread_local! {
    static SUMMARY_CELLS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::ui) fn summary_cells_built() -> usize {
    SUMMARY_CELLS_BUILT.with(|c| c.get())
}

#[cfg(test)]
fn add_summary_cells_built(n: usize) {
    SUMMARY_CELLS_BUILT.with(|c| c.set(c.get() + n));
}

impl DashboardState {
    /// Click a monthly summary cell (3.6): narrow the table to that
    /// category and month; clicking the same cell again clears both, the
    /// legend toggle. The `Total` column is the category with no month.
    /// The category part drives the shared `legend_selection`, and the
    /// chart moves so the selection stays one of the legend's rows —
    /// legend and summary can never disagree about what is selected.
    pub(in crate::ui) fn click_summary_cell(
        &mut self,
        id: Option<i64>,
        month: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same_category = match id {
            None => matches!(
                self.filter.legend_selection,
                Some(LegendSelection::Uncategorized)
            ),
            Some(id) => {
                matches!(self.filter.legend_selection, Some(LegendSelection::Category(c)) if c == id)
            }
        };
        if same_category && self.filter.summary_month == month {
            self.filter.legend_selection = None;
            self.filter.summary_month = None;
        } else {
            self.filter.legend_selection = Some(match id {
                None => LegendSelection::Uncategorized,
                Some(id) => LegendSelection::Category(id),
            });
            self.filter.summary_month = month;
            if id.is_some() {
                // A real category and the uncategorized checkbox can't
                // both narrow the table (the legend's rule).
                self.filter.uncategorized_only = false;
            }
            self.sync_chart_to_selection();
        }
        // 3.65: the cell and legend highlights paint with this click.
        self.changed(DashboardChanges::SELECTION, cx);
        self.reload(cx);
    }
    /// Click a summary month heading (3.46): that month alone is selected
    /// — the chart narrows to it, the summary tints its column, the table
    /// filters to it. No category is involved; clicking the selected
    /// heading again clears it.
    pub(in crate::ui) fn click_summary_month(&mut self, month: &str, cx: &mut Context<Self>) {
        self.filter.summary_month = if self.filter.summary_month.as_deref() == Some(month) {
            None
        } else {
            Some(month.to_string())
        };
        self.changed(DashboardChanges::SELECTION, cx);
        self.reload(cx);
    }
    /// Click a summary parent's name or chevron: show or hide its child
    /// rows (3.6). Pure view state, so no re-query — just a repaint.
    pub(in crate::ui) fn toggle_summary_parent(&mut self, id: i64) {
        if !self.expanded_parents.insert(id) {
            self.expanded_parents.remove(&id);
        }
        // 3.85: the expanded set picks which child rows are in the grid.
        self.summary_views_dirty = true;
    }
    /// 3.85: the grid's rows from the cache, rebuilt on the first render
    /// after a summary load, a parent toggle or a category change — the
    /// only inputs `summary_rows` reads.
    pub(in crate::ui) fn summary_views_mut(&mut self) -> Rc<Vec<SummaryRowView>> {
        if self.summary_views_dirty {
            #[cfg(test)]
            self.summary_views_built
                .set(self.summary_views_built.get() + 1);
            self.summary_views = Rc::new(self.summary_rows());
            self.summary_views_dirty = false;
        }
        Rc::clone(&self.summary_views)
    }
    /// The summary rows prepared for drawing: the grid's rows with their
    /// kinds resolved (children of collapsed parents left out) and the
    /// month values followed by the `Total`. The query's last three rows
    /// are always `Income`, `Spend` and `Net`.
    pub(in crate::ui) fn summary_rows(&self) -> Vec<SummaryRowView> {
        let n = self.summary.rows.len();
        // 024 T4: the prior-year row totals keyed the way the views key
        // rows (category id, `uncat`, or the fixed `income`/`spend`/`net`
        // by position — the prior summary has the query's row shape), so
        // the Δ lookup below is one map get per row.
        let prior: Option<std::collections::HashMap<SharedString, i64>> =
            self.prior_summary.as_ref().map(|p| {
                let n = p.rows.len();
                p.rows
                    .iter()
                    .enumerate()
                    .map(|(ix, row)| {
                        let key: SharedString = if ix + 3 >= n {
                            match n - ix {
                                3 => "income".into(),
                                2 => "spend".into(),
                                _ => "net".into(),
                            }
                        } else {
                            row.id
                                .map(|id| SharedString::from(id.to_string()))
                                .unwrap_or_else(|| "uncat".into())
                        };
                        (key, row.total)
                    })
                    .collect()
            });
        let mut views = Vec::with_capacity(n);
        for (ix, row) in self.summary.rows.iter().enumerate() {
            let kind = if ix + 3 >= n {
                match n - ix {
                    3 => SummaryRowKind::Income,
                    2 => SummaryRowKind::Spend,
                    _ => SummaryRowKind::Net,
                }
            } else {
                match row.id {
                    None => SummaryRowKind::Uncategorized,
                    Some(id) => match self.parent_of(id) {
                        Some(parent) => {
                            if !self.expanded_parents.contains(&parent) {
                                continue;
                            }
                            SummaryRowKind::Child
                        }
                        None => SummaryRowKind::Parent {
                            expandable: self
                                .categories
                                .iter()
                                .any(|p| p.id == id && !p.children.is_empty()),
                            expanded: self.expanded_parents.contains(&id),
                        },
                    },
                }
            };
            let cents: Vec<i64> = row
                .months
                .iter()
                .copied()
                .chain(std::iter::once(row.total))
                .collect();
            let cells = cents
                .iter()
                .map(|&c| SharedString::from(flow::money(c)))
                .collect();
            let key: SharedString = match kind {
                SummaryRowKind::Income => "income".into(),
                SummaryRowKind::Spend => "spend".into(),
                SummaryRowKind::Net => "net".into(),
                SummaryRowKind::Uncategorized => "uncat".into(),
                _ => row
                    .id
                    .map(|id| SharedString::from(id.to_string()))
                    .unwrap_or_else(|| SharedString::from(format!("row-{ix}"))),
            };
            // 024 T4: the Δ cell — this row's `Total` minus the same row's
            // `Total` over the range twelve months back (a row absent last
            // year carries its full total, the Reports grid's rule). The
            // percent is against the prior total's size; a zero prior has
            // no percentage.
            let delta = self.filter.vs_last_year.then(|| {
                let prev = prior
                    .as_ref()
                    .and_then(|m| m.get(&key))
                    .copied()
                    .unwrap_or(0);
                let cents = row.total - prev;
                SummaryDelta {
                    cents,
                    amount: SharedString::from(flow::money(cents)),
                    pct: (prev != 0).then(|| {
                        SharedString::from(format!(
                            "{:+.0}%",
                            cents as f64 / prev.abs() as f64 * 100.
                        ))
                    }),
                }
            });
            views.push(SummaryRowView {
                id: row.id,
                name: row.name.clone().into(),
                kind,
                cents,
                cells,
                delta,
                key,
            });
        }
        // Uncategorized is always the last category row, whatever its
        // amount (ui-conventions, *Numbers, dates and labels*), like the
        // legend; the three total rows stay after it.
        let categories_end = views.len().saturating_sub(3);
        views[..categories_end].sort_by_key(|v| v.kind == SummaryRowKind::Uncategorized);
        views
    }
    /// 3.102: store the month zone's measured viewport width — the probe
    /// on the summary panel reports after each frame, and the shared
    /// handle's viewport bounds are the month viewports' laid-out bounds
    /// from that frame. The horizontal column window reads this. Notify-
    /// on-change only, like [`Self::set_stacks_plot_width`].
    pub(in crate::ui) fn set_summary_viewport_w(&mut self, cx: &mut Context<Self>) {
        let w = f32::from(self.summary_scroll.bounds().size.width);
        if (self.summary_viewport_w - w).abs() < 0.5 {
            return;
        }
        self.summary_viewport_w = w;
        self.changed(DashboardChanges::MEASURED, cx);
    }
    /// 009 T2: store the row scroller's measured viewport height — the
    /// probe on the summary panel reports after each frame, and the
    /// `summary_rows_scroll` handle's viewport bounds are the
    /// `summary-vscroll` viewport's laid-out bounds from that frame. The
    /// vertical row window reads this. Notify-on-change only, like
    /// [`Self::set_summary_viewport_w`].
    pub(in crate::ui) fn set_summary_viewport_h(&mut self, cx: &mut Context<Self>) {
        let h = f32::from(self.summary_rows_scroll.bounds().size.height);
        if (self.summary_viewport_h - h).abs() < 0.5 {
            return;
        }
        self.summary_viewport_h = h;
        self.changed(DashboardChanges::MEASURED, cx);
    }
    /// The monthly summary panel (3.6, 3.45): its own full-width row under
    /// the chart, growing to its content height (the page scrolls it).
    /// Rows are the spend parents — clicking a name or chevron
    /// expands or collapses its children — then `Income`, `Spend` and
    /// `Net`; columns are the months in the range plus the `Total`.
    /// Clicking a category cell filters the table to that category and
    /// month, and clicking the same cell again clears it (ui-conventions,
    /// *Interaction*). Amounts are positive spend; `Net` is the one signed
    /// row, `danger` when negative; `Income` reads as money in (`success`).
    /// 025 AC4: the tag rows the Summary shows while "Show tag totals"
    /// is on — with tags selected, just those; otherwise every tag in
    /// use, in tag-name order as the query returns them.
    pub(in crate::ui) fn tag_summary_rows(&self) -> Vec<&TagTotal> {
        self.tag_totals
            .iter()
            .filter(|t| self.filter.tags.is_empty() || self.filter.tags.contains(&t.id))
            .collect()
    }

    /// 025 AC4: the Summary's tag grouping — one row per tag with its
    /// count and amount, in place of the month grid while "Show tag
    /// totals" is on.
    fn summary_tag_totals_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let rows = self.tag_summary_rows();
        if rows.is_empty() {
            return v_flex()
                .size_full()
                .min_w_0()
                .p_4()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child("No tagged rows in this range"),
                )
                .into_any_element();
        }
        v_flex()
            .id("tags:totals-list")
            .debug_selector(|| "summary:tag-totals".into())
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p_2()
            .gap_1()
            .children(rows.iter().enumerate().map(|(ix, t)| {
                div()
                    .id(SharedString::from(format!("tag-total-{}", t.id)))
                    .debug_selector(move || format!("summary:tag-row-{ix}"))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2()
                    .py_0p5()
                    .child(div().text_sm().child(t.name.clone()))
                    .child(div().text_sm().text_color(muted).child(format!(
                        "{} · {}",
                        t.count,
                        flow::money(t.total_cents)
                    )))
            }))
            .into_any_element()
    }

    pub(in crate::ui) fn summary_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // 3.102: the cell counter counts this frame's builds.
        #[cfg(test)]
        SUMMARY_CELLS_BUILT.with(|c| c.set(0));
        // 025 AC4: "Show tag totals" swaps the month grid for one row
        // per tag.
        if self.filter.show_tag_totals {
            return self.summary_tag_totals_panel(cx);
        }
        // 3.85: palette indices from the Catalog (see `chart_panel`).
        let (border, muted, list_active, list_hover, danger, success, radius, colors, palette) = {
            let theme = cx.theme();
            (
                theme.border,
                theme.muted_foreground,
                theme.list_active,
                theme.list_hover,
                theme.danger,
                theme.success,
                theme.radius,
                self.catalog.read(cx).cat_colors(),
                category_palette(theme),
            )
        };
        // `month_grid` fills the range's months even when no transaction
        // falls in it, so a range that excludes all data yields a grid of
        // zeros rather than an empty `months`. Treat an all-zero grid as
        // empty too (task 3.10): the panel says "No spending in this range".
        if !self.summary_has_data() {
            return v_flex()
                .size_full()
                .min_w_0()
                .p_4()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child("No spending in this range"),
                )
                .into_any_element();
        }
        let selection = self.filter.legend_selection;
        let selected_month = self.filter.summary_month.clone();
        // 3.46: the "Uncategorized only" checkbox and the legend's
        // Uncategorized chip light the same thing, so the summary's
        // Uncategorized row highlights for either.
        let unc_active = matches!(selection, Some(LegendSelection::Uncategorized))
            || self.filter.uncategorized_only;
        let month_values = self.summary.months.clone();
        // 3.85: the cached, pre-formatted rows (see `summary_views_mut`).
        let views = self.summary_views_mut();

        // Pinned columns and scrolling months (3.30): the name column and
        // `Total` keep fixed widths at the row edges, and the month columns
        // — 88px each, as before — live in a viewport between them that
        // scrolls horizontally. One `ScrollHandle` is tracked by every
        // month viewport, the header's included, so they always show the
        // same slice of months.
        const NAME_W: f32 = 160.;
        const MONTH_W: f32 = 88.;
        const TOTAL_W: f32 = 96.;
        // 024 T4: the pinned Δ column after `Total` — as wide as the
        // Reports grid's Δ column. Present only while "vs last year" is on.
        const DELTA_W: f32 = 110.;
        let show_delta = self.filter.vs_last_year;
        let month_count = month_values.len();
        // 3.102: horizontal windowing — only the columns inside the month
        // zone, plus two of overscan on each side, are built; leading and
        // trailing spacers keep the strip's full scroll width, so the
        // shared handle, the scrollbars and the 3.30 stick-to-end parking
        // all behave exactly as before. A column is `MONTH_W` wide and the
        // strip's `gap_2` puts 8 px between columns.
        const GAP_W: f32 = 8.;
        const COL_W: f32 = MONTH_W + GAP_W;
        let strip_w = month_count as f32 * MONTH_W + (month_count as f32 - 1.) * GAP_W;
        let viewport_w = self.summary_viewport_w;
        // The 3.30 park sentinel (`-1_000_000.`) clamps during paint;
        // clamp here too, so even the frame before the first measurement
        // builds a window at the parked end rather than the whole grid.
        let scroll_x =
            f32::from(-self.summary_scroll.offset().x).clamp(0., (strip_w - viewport_w).max(0.));
        let last_col = month_count - 1;
        let first = ((scroll_x / COL_W).floor() - 2.).clamp(0., last_col as f32) as usize;
        let last =
            (((scroll_x + viewport_w) / COL_W).ceil() + 2.).clamp(0., last_col as f32) as usize;
        // A spacer plus the gap before the first built column lands it at
        // `first * COL_W`; when the window touches an end there is no
        // spacer, and the strip lays out exactly as it did unwindowed.
        let left_w = if first > 0 {
            first as f32 * COL_W - GAP_W
        } else {
            0.
        };
        let right_w = if last < last_col {
            (last_col - last) as f32 * COL_W - GAP_W
        } else {
            0.
        };
        // 3.85: the viewport's element id is keyed by the row's category
        // (or kind) key, never its index, so collapsing a sibling cannot
        // hand one row's scroll state to another. The debug selector
        // stays index-based for the tests.
        let month_viewport = |id: String, selector: String, handle: &ScrollHandle| {
            div()
                .id(SharedString::from(id))
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                // Keep a vertical wheel moving the rows: without this a
                // vertical-only delta on an x-scrollable div is remapped to
                // the horizontal axis instead of reaching `summary-rows`.
                .restrict_scroll_to_axis()
                .track_scroll(handle)
                .debug_selector(move || selector.clone())
        };
        // The strip is flush right against `Total` while every month fits —
        // today's look — and once it overflows it packs to its natural
        // width and scrolls.
        let months_strip = move || {
            div()
                .flex()
                .gap_2()
                .w_full()
                .min_w(px(
                    month_count as f32 * MONTH_W + (month_count as f32 - 1.) * 8.
                ))
                .justify_end()
        };

        // 3.102: the headings window and space exactly like the row cells
        // below, so the shared handle keeps them aligned.
        let heading_strip = months_strip()
            .when(first > 0, |s| s.child(div().w(px(left_w)).flex_none()))
            .children(
                month_values
                    .iter()
                    .enumerate()
                    .filter_map(|(col_ix, month)| {
                        if col_ix < first || col_ix > last {
                            return None;
                        }
                        // 3.102 test hook: count the built cells.
                        #[cfg(test)]
                        add_summary_cells_built(1);
                        // 3.46: the heading selects its month on its own
                        // (chart, summary column tint and table), and the
                        // selected one is tinted like the column below it.
                        let month = month.clone();
                        let is_month = selected_month.as_deref() == Some(month.as_str());
                        let label = flow::month_label(month.as_str());
                        Some(
                            div()
                                .id(SharedString::from(format!(
                                    "summary:month-heading-{}",
                                    month
                                )))
                                .w(px(MONTH_W))
                                .flex_none()
                                .rounded(px(2.))
                                .debug_selector(move || format!("summary:month-label-{col_ix}"))
                                .text_right()
                                .text_sm()
                                .text_color(muted)
                                .when(is_month, |d| d.bg(list_hover))
                                .cursor_pointer()
                                .child(label)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.click_summary_month(&month, cx);
                                })),
                        )
                    }),
            )
            .when(last < last_col, |s| {
                s.child(div().w(px(right_w)).flex_none())
            });
        let header = h_flex()
            .gap_2()
            .px_1()
            .child(div().w(px(NAME_W)).flex_none())
            .child(
                month_viewport(
                    "summary:months-header".into(),
                    "summary:months-header".into(),
                    &self.summary_scroll,
                )
                .child(heading_strip),
            )
            .child(
                div()
                    .w(px(TOTAL_W))
                    .flex_none()
                    .text_right()
                    .text_sm()
                    .text_color(muted)
                    .child("Total"),
            )
            // 024 T4: the Δ column's heading, pinned like `Total`.
            .when(show_delta, |h| {
                h.child(
                    div()
                        .w(px(DELTA_W))
                        .flex_none()
                        .text_right()
                        .text_sm()
                        .text_color(muted)
                        .debug_selector(|| "summary:delta-header".into())
                        .child("Δ"),
                )
            });

        // Pinned row height: the row markup pins a fixed height —
        // `text_sm` (15 px, a 22.5 px line box) plus `py_1`
        // (2 × 4 px); the `Income` row adds its 1 px top border.
        const ROW_H: f32 = 30.5;
        const INCOME_ROW_H: f32 = 31.5;
        // 3.45: the rows are plain children of a `v_flex` — the panel's
        // own scroller owns the vertical scroll (3.100) — and 009 T2
        // windows them inside that v_flex (the cached, pre-formatted
        // `views` still do all the per-row work).
        let strip_months = month_values.clone();
        let scroll_handle = self.summary_scroll.clone();
        // 009 T2: vertical windowing — only the rows overlapping the row
        // viewport, plus two rows of overscan on each side, are built;
        // leading and trailing spacers carry the heights above and below,
        // so the body keeps its full content height and the always-visible
        // scrollbar's thumb size and extent are exactly as unwindowed. The
        // body `v_flex` lays its rows out flush (the scroller's `gap_1` is
        // the header→body gap only), so a spacer is simply the sum of the
        // skipped row heights. The header block (a `text_sm` line plus that
        // gap) sits above row 0 inside the scroller; two rows of overscan
        // cover it, so the window plans off the raw scroll offset.
        let row_h = |row: &SummaryRowView| {
            if matches!(row.kind, SummaryRowKind::Income) {
                INCOME_ROW_H
            } else {
                ROW_H
            }
        };
        let n_rows = views.len();
        // Running top offset of each row inside the body.
        let mut row_tops: Vec<f32> = Vec::with_capacity(n_rows);
        let mut y = 0.;
        for row in views.iter() {
            row_tops.push(y);
            y += row_h(row);
        }
        let body_h = y;
        let viewport_h = self.summary_viewport_h;
        // Clamp like the column window: the park sentinel and the frame
        // before the first measurement both plan a window at the top.
        let scroll_y = f32::from(-self.summary_rows_scroll.offset().y)
            .clamp(0., (body_h - viewport_h).max(0.));
        let win_bottom = scroll_y + viewport_h;
        let last_row_ix = n_rows.saturating_sub(1);
        // (`first_row`/`last_row` — the column window above owns
        // `first`/`last`, and the row builder below closes over those.)
        let mut first_row = 0usize;
        let mut last_row = last_row_ix;
        if n_rows > 0 {
            while first_row < last_row_ix
                && row_tops[first_row] + row_h(&views[first_row]) < scroll_y
            {
                first_row += 1;
            }
            first_row = first_row.saturating_sub(2);
            last_row = first_row;
            while last_row < last_row_ix && row_tops[last_row] < win_bottom {
                last_row += 1;
            }
            last_row = (last_row + 2).min(last_row_ix);
        }
        // Zero at the ends, where the window touches them — the
        // spacer-vs-gap bookkeeping of T1's column window with no gap to
        // subtract in a flush column.
        let top_spacer = if first_row > 0 {
            row_tops[first_row]
        } else {
            0.
        };
        let bottom_spacer = if n_rows > 0 && last_row < last_row_ix {
            body_h - row_tops[last_row] - row_h(&views[last_row])
        } else {
            0.
        };
        let mut body = v_flex();
        if top_spacer > 0. {
            body = body.child(div().h(px(top_spacer)).flex_none());
        }
        body = body.children(views.iter().enumerate().filter_map(|(ix, row)| {
            // 009 T2: rows outside the window are never built at all, so
            // their month cells never run and never reach the 3.102 cell
            // counter.
            if ix < first_row || ix > last_row {
                return None;
            }
            let id = row.id;
            let key = row.key.clone();
            let is_category = !matches!(
                row.kind,
                SummaryRowKind::Income | SummaryRowKind::Spend | SummaryRowKind::Net
            );
            let swatch = match row.kind {
                SummaryRowKind::Parent { .. } | SummaryRowKind::Child => Some(
                    id.and_then(|id| colors.get(&id))
                        .map(|ix| palette[*ix % 12])
                        .unwrap_or(muted),
                ),
                SummaryRowKind::Uncategorized => Some(muted),
                _ => None,
            };
            let is_income = matches!(row.kind, SummaryRowKind::Income);

            // Name cell: chevron + swatch + name. On a parent it also
            // toggles the child rows.
            let (chevron, expandable) = match row.kind {
                SummaryRowKind::Parent {
                    expandable,
                    expanded,
                } => (
                    if expandable {
                        if expanded { "▾" } else { "▸" }
                    } else {
                        ""
                    },
                    expandable,
                ),
                _ => ("", false),
            };
            let name_cell = h_flex()
                .id(SharedString::from(format!("summary-name-{key}")))
                .w(px(NAME_W))
                .flex_none()
                .debug_selector(move || format!("summary:name-{ix}"))
                .gap_2()
                .items_center()
                .when(matches!(row.kind, SummaryRowKind::Child), |c| c.pl(px(14.)))
                .when(expandable, |c| {
                    c.cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if let Some(id) = id {
                                this.toggle_summary_parent(id);
                                this.changed(DashboardChanges::SELECTION, cx);
                            }
                        }))
                })
                .child(
                    div()
                        .w(px(12.))
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child(chevron),
                )
                .when_some(swatch, |c, color| {
                    c.child(div().size(px(10.)).flex_none().rounded(px(2.)).bg(color))
                })
                // The fixed name column truncates long names, so hover
                // shows the full one (3.30), same tooltip idiom as the
                // queue's merchants.
                .tooltip({
                    let full = row.name.clone();
                    move |window, cx| {
                        let tip = full.clone();
                        Tooltip::element(move |_, _| {
                            div()
                                .debug_selector({
                                    let n = tip.clone();
                                    move || format!("summary:name-tooltip:{n}")
                                })
                                .child(tip.clone())
                        })
                        .build(window, cx)
                    }
                })
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_sm()
                        .when(matches!(row.kind, SummaryRowKind::Parent { .. }), |d| {
                            d.font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(matches!(row.kind, SummaryRowKind::Uncategorized), |d| {
                            d.text_color(muted)
                        })
                        .child(row.name.clone()),
                );

            // The month cells go into the scrolling viewport; the
            // `Total` cell stays pinned right. Both keep their exact
            // behaviour — click-to-filter, the selected highlight, the
            // `Income`/`Net` colours (3.6).
            // 3.102: only the columns inside the window (3.102, `first`
            // ..=`last`) are built; the `Total` cell is pinned right and
            // always built.
            let mut month_cells: Vec<AnyElement> = Vec::with_capacity(last - first + 1);
            let mut total_cell: AnyElement = div().w(px(TOTAL_W)).flex_none().into_any_element();
            for (col_ix, &cents) in row.cents.iter().enumerate() {
                let is_total = col_ix >= month_count;
                if !is_total && (col_ix < first || col_ix > last) {
                    continue;
                }
                // 3.102 test hook: count the built cells.
                #[cfg(test)]
                add_summary_cells_built(1);
                let cell_month = strip_months.get(col_ix).cloned();
                // 3.46: the selected month tints its whole column; the
                // selected cell (category and month together) keeps the
                // stronger `list_active`.
                let in_month_col =
                    !is_total && selected_month.is_some() && cell_month == selected_month;
                let selected = is_category
                    && cell_month == selected_month
                    && match (id, selection) {
                        (None, Some(LegendSelection::Uncategorized)) => true,
                        (Some(id), Some(LegendSelection::Category(c))) => c == id,
                        _ => false,
                    };
                let color = match row.kind {
                    SummaryRowKind::Income => Some(success),
                    SummaryRowKind::Net if cents < 0 => Some(danger),
                    _ => None,
                };
                let cell = div()
                    .id(SharedString::from(format!("summary-cell-{key}-{col_ix}")))
                    .w(if is_total { px(TOTAL_W) } else { px(MONTH_W) })
                    .flex_none()
                    .debug_selector(move || format!("summary:cell:{ix}:{col_ix}"))
                    .text_right()
                    .text_sm()
                    .rounded(px(2.))
                    .when_some(color, |c, color| c.text_color(color))
                    .when(selected, |c| c.bg(list_active))
                    .when(in_month_col && !selected, |c| c.bg(list_hover))
                    .when(is_category, |c| {
                        let month = cell_month.clone();
                        c.cursor_pointer().on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                this.click_summary_cell(id, month.clone(), window, cx);
                            },
                        ))
                    })
                    .child(row.cells[col_ix].clone())
                    .into_any_element();
                if is_total {
                    total_cell = cell;
                } else {
                    month_cells.push(cell);
                }
            }

            // 024 T4: the pinned Δ cell, built outside the month window
            // exactly like `Total`. Amount then muted percent; more spend
            // than last year is `danger` on the spend rows (parents,
            // children, `Uncategorized`, `Spend`) — more income and a
            // rising `Net` keep the default colour.
            let delta_cell: AnyElement = match row.delta.as_ref() {
                Some(d) => {
                    let up = d.cents > 0
                        && matches!(
                            row.kind,
                            SummaryRowKind::Parent { .. }
                                | SummaryRowKind::Child
                                | SummaryRowKind::Uncategorized
                                | SummaryRowKind::Spend
                        );
                    h_flex()
                        .w(px(DELTA_W))
                        .flex_none()
                        .justify_end()
                        .gap_1()
                        .text_sm()
                        .debug_selector(move || format!("summary:delta:{ix}"))
                        .when(up, |c| c.text_color(danger))
                        .child(d.amount.clone())
                        .when_some(d.pct.clone(), |c, pct| {
                            c.child(div().text_xs().text_color(muted).child(pct))
                        })
                        .into_any_element()
                }
                None => div().w(px(DELTA_W)).flex_none().into_any_element(),
            };

            // 3.46: the selected category's whole row carries `list_active`
            // (the legend and summary always agree on the selection); the
            // `Uncategorized` row highlights for the checkbox too.
            let row_selected = is_category
                && match (id, selection) {
                    (None, Some(LegendSelection::Uncategorized)) => true,
                    (None, None) => unc_active,
                    (Some(id), Some(LegendSelection::Category(c))) => c == id,
                    _ => false,
                };
            // 3.46: the selector records the highlight, so a test can see
            // the selected row paint (same rule as the legend rows).
            let row_selector = format!(
                "summary:row:{ix}{}",
                if row_selected { ":active" } else { "" }
            );
            Some(
                h_flex()
                    .id(SharedString::from(format!("summary-row-{key}")))
                    .w_full()
                    .gap_2()
                    .items_center()
                    .debug_selector(move || row_selector.clone())
                    // 3.85: the row markup pins its height so the measured
                    // height never drifts (3.45 moved the vertical scroll to
                    // the page, so there is no item cache to match).
                    .h(px(if is_income { INCOME_ROW_H } else { ROW_H }))
                    .overflow_hidden()
                    .px_1()
                    .py_1()
                    .rounded(radius)
                    .when(row_selected, |r| r.bg(list_active))
                    // A hairline above `Income` separates the totals from
                    // the category rows.
                    .when(is_income, |r| r.border_t_1().border_color(border))
                    .child(name_cell)
                    .child(
                        month_viewport(
                            format!("summary:months-{key}"),
                            format!("summary:months-{ix}"),
                            &scroll_handle,
                        )
                        // 3.102: window + spacers, the same slice the header
                        // builds.
                        .child(
                            months_strip()
                                .when(first > 0, |s| s.child(div().w(px(left_w)).flex_none()))
                                .children(month_cells)
                                .when(last < last_col, |s| {
                                    s.child(div().w(px(right_w)).flex_none())
                                }),
                        ),
                    )
                    .child(total_cell)
                    .when(show_delta, |r| r.child(delta_cell))
                    .into_any_element(),
            )
        }));
        if bottom_spacer > 0. {
            body = body.child(div().h(px(bottom_spacer)).flex_none());
        }

        // 3.100: the dock owns the panel box and the title; the grid
        // scrolls inside the panel now (there is no page scroll), with an
        // always-visible vertical scrollbar and the month strip's own
        // horizontal one overlaid as before.
        v_flex()
            .size_full()
            .min_w_0()
            .p_4()
            .gap_2()
            .relative()
            // 3.102: the column window plans off the month zone's own
            // measured width — the probe reports after the frame whose
            // layout laid the viewports out, and the setter reads the
            // shared handle's viewport bounds (no width arithmetic).
            // 009 T2: the same probe drives the row window's height —
            // the `summary_rows_scroll` setter reads the vscroll
            // viewport's laid-out bounds from that frame.
            .child(bounds_probe(cx.entity().downgrade(), |this, _, cx| {
                this.set_summary_viewport_w(cx);
                this.set_summary_viewport_h(cx);
            }))
            .child(
                div()
                    .id("summary-vscroll")
                    .debug_selector(|| "dashboard:summary-scroll".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    // 3.30, 3.100: a horizontal swipe over the months
                    // must not be remapped onto this scroller's axis.
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.summary_rows_scroll)
                    // Month header and rows keep their tighter `gap_1`.
                    .child(v_flex().w_full().gap_1().child(header).child(body)),
            )
            // The always-visible vertical scrollbar (3.100): a thin overlay
            // at the panel's right edge, inside the padding.
            .child(
                div()
                    .id("summary-vscrollbar")
                    .debug_selector(|| "dashboard:summary-vscrollbar".into())
                    .absolute()
                    .right(px(4.))
                    .top(px(4.))
                    .bottom(px(4.))
                    .w(px(12.))
                    .child(Scrollbar::vertical(&self.summary_rows_scroll).viewport_from_layout()),
            )
            // The month strip's horizontal scrollbar (3.30): a thin overlay
            // pinned to the panel's bottom edge, inset to span only the
            // month zone — the name column and `Total` stay clear of it.
            // 024 T4: the Δ column, when it shows, is inset too.
            // 3.26: `Always` comes from the app-wide theme mode now; it
            // disappears by itself when every month fits.
            .child(
                div()
                    .id("summary-hscrollbar")
                    .absolute()
                    .left(px(20. + NAME_W + 8.))
                    .right(px(20.
                        + TOTAL_W
                        + 8.
                        + if show_delta { DELTA_W + 8. } else { 0. }))
                    .bottom(px(4.))
                    .h(px(12.))
                    .child(Scrollbar::horizontal(&self.summary_scroll).viewport_from_layout()),
            )
            .into_any_element()
    }
    /// Whether the monthly summary has anything to draw. `month_grid` pads
    /// the range with zero months, so an empty range is an all-zero grid
    /// rather than an empty `months` (task 3.10).
    pub(in crate::ui) fn summary_has_data(&self) -> bool {
        !self.summary.months.is_empty()
            && self
                .summary
                .rows
                .iter()
                .any(|r| r.months.iter().any(|v| *v != 0))
    }
}

/// The monthly summary grid (3.97): a dock-shaped entity (3.100) that owns nothing but
/// its handle on [`DashboardState`] and a subscription narrowed to the
/// changes it paints from — a repaint of this panel is a `cx.notify()`
/// on this entity alone, and its paint reads the state back through
/// [`DashboardState::summary_panel`].
pub(in crate::ui::dashboard) struct SummaryPanel {
    /// The shared state this panel reads and writes selections through.
    state: Entity<DashboardState>,
    /// The state subscription; lives as long as the panel.
    _subs: Subscription,
    /// Dock focus handle (3.100: `Panel`'s `Focusable` bound).
    focus: FocusHandle,
}

impl SummaryPanel {
    pub(super) fn new(state: Entity<DashboardState>, cx: &mut Context<Self>) -> Self {
        const MASK: DashboardChanges = DashboardChanges::DATA
            .union(DashboardChanges::SELECTION)
            .union(DashboardChanges::MEASURED);
        let _subs = cx.subscribe(&state, |_, _, ev: &DashboardEvent, cx| {
            if MASK.intersects(ev.0) {
                cx.notify();
            }
        });
        Self {
            state,
            _subs,
            focus: cx.focus_handle(),
        }
    }
}

impl Render for SummaryPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.state.update(cx, |state, cx| state.summary_panel(cx))
    }
}

/// Dock plumbing (3.100): the focus handle and the `Panel` identity. The
/// four panels are the dock's fixed set, so none of them is closable or
/// zoomable — the grid is only ever moved and resized.
impl Focusable for SummaryPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<PanelEvent> for SummaryPanel {}

impl Panel for SummaryPanel {
    fn panel_name(&self) -> &'static str {
        "summary"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}
