//! The page's render (3.35, 3.82): the body lives on the shared state
//! as [`DashboardState::render_dashboard`] (3.97), and the thin view
//! entity in [`entity`](super::entity) forwards to it.

use std::rc::Rc;

use super::dock::{
    DOCK_GUTTER, DashboardDock, NEW_ROW_DROP_H, apply_row_resize, clamp_min_sizes, default_layout,
    drop_to_new_row, prune_row_heights,
};
use super::dock_layout::{LAYOUT_VERSION, register_dock_panels};
use super::panels::DashboardPanels;
use super::*;
use crate::ui::dashboard_filters::{
    FILTER_DATE_MIN_W, FILTER_DATE_RANGE_W, FILTER_DATE_W, FILTER_SEARCH_MIN_W,
};
use crate::ui::page::Cancel;
use gpui_kit::base::dock::{DockArea, DockAreaRenderer, DockEvent, DragPanel};

/// The row note/tag editor's width (025 AC2): a compact floating form.
const ROW_EDITOR_W: Pixels = px(360.);

impl DashboardState {
    /// The whole page body (3.97): the filter row, the chips and the
    /// panel stack — the four [`DashboardPanels`] entities, mounted in
    /// the scroller — painted from the shared state. Called by
    /// [`DashboardPage`]'s `Render` impl; it returns `AnyElement`
    /// because the body's shape (empty state vs. scroller) varies.
    pub(in crate::ui::dashboard) fn render_dashboard(
        &mut self,
        panels: &DashboardPanels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // 3.82: the page takes focus on the frame it is first shown, like
        // the other extracted pages — deferred so no element is borrowed
        // while the focus moves, and only once (D5).
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        // A load that landed without a window (3.82) marked the pickers;
        // re-sync them now that one is here.
        self.sync_date_widgets(window, cx);
        let muted = cx.theme().muted_foreground;
        // 3.46: "Clear all" shows while any filter differs from the default.
        let filtered = self.filter != DashboardFilter::default();
        let body = self.dashboard_body();
        let page = v_flex()
            .w_full()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap_3()
            // 3.82: the page is a focus root on its own key context, and
            // Esc — `Cancel` on "Dashboard" (bound in `ui::init`) — clears
            // the category selection, the behaviour the Root-scoped
            // `ClearCategorySelection` binding had before the extraction
            // (3.5). Deeper contexts still win: an open picker or menu
            // takes the Escape first.
            .track_focus(&self.focus)
            .key_context("Dashboard")
            .on_action(cx.listener(|this, action: &Cancel, window, cx| {
                this.clear_category_selection(action, window, cx);
            }))
            // One filter row (3.35, ui-conventions *Pages*; 3.91: the
            // shared `filter_row` strip): no region title and no label
            // lines. Every control is 32 px tall and
            // centred on the row; the controls without a visible label
            // name themselves in a hover tooltip. Left to right: date
            // range, the custom From/To pickers, accounts, search (takes
            // the slack), Options (the three toggles), then the count.
            .child(
                filter_row()
                    .debug_selector(|| "filters:region".into())
                    .child(
                        filter_tip(
                            "filters:date-range-tip",
                            "Date range",
                            div()
                                .debug_selector(|| "filters:date-range".into())
                                .w_full()
                                .min_w_0()
                                .child(Select::new(&self.date_preset_select)),
                        )
                        // 3.46: with Clear all shown and the custom range
                        // open the row runs out of room at 1200 px, so the
                        // preset select shrinks with the pickers (floor
                        // 120 px) instead of pushing the count off-page.
                        .flex_shrink(1.)
                        .w(FILTER_DATE_RANGE_W)
                        .min_w(px(120.)),
                    )
                    // The From/To pickers want 140 px but shrink first
                    // (floor 110 px) when the row runs out of room, so the
                    // custom range fits the minimum window (3.25, 3.35).
                    .when(
                        matches!(self.filter.date_range, DateRange::Custom { .. }),
                        |g| {
                            g.child(
                                div()
                                    .debug_selector(|| "filters:from".into())
                                    .w(FILTER_DATE_W)
                                    .flex_shrink(1.)
                                    .min_w(FILTER_DATE_MIN_W)
                                    .child(DatePicker::new(&self.date_from_picker)),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "filters:to".into())
                                    .w(FILTER_DATE_W)
                                    .flex_shrink(1.)
                                    .min_w(FILTER_DATE_MIN_W)
                                    .child(DatePicker::new(&self.date_to_picker)),
                            )
                        },
                    )
                    // Accounts multi-select (3.3): a dropdown popover of
                    // checkboxes, one per account, all checked by default.
                    // The selector (test builds only, 3.11) lets headless
                    // tests find the trigger and click it.
                    .child(
                        filter_tip(
                            "filters:accounts-tip",
                            "Accounts",
                            div()
                                .debug_selector(|| "accounts:filter".into())
                                .child(self.accounts_popover(cx)),
                        )
                        .flex_none(),
                    )
                    // 025 AC4: Tags multi-select — the accounts popover's
                    // shape, narrowing the whole dashboard to rows
                    // carrying any selected tag.
                    .child(
                        filter_tip(
                            "filters:tags-tip",
                            "Tags",
                            div()
                                .debug_selector(|| "filters:tags".into())
                                .child(self.tags_popover(cx)),
                        )
                        .flex_none(),
                    )
                    // Search (3.4) takes the row's slack; the placeholder
                    // and the leading icon say what it is.
                    .child(
                        div()
                            .debug_selector(|| "filters:search".into())
                            .flex_1()
                            .min_w(FILTER_SEARCH_MIN_W)
                            .child(
                                Input::new(&self.search_input)
                                    .prefix(Icon::new(IconName::Search).small().text_color(muted)),
                            ),
                    )
                    .child(
                        filter_tip(
                            "filters:options-tip",
                            "Options",
                            div()
                                .debug_selector(|| "filters:options".into())
                                .child(self.options_popover(cx)),
                        )
                        .flex_none(),
                    )
                    // 3.46: "Clear all" sits at the right of the filter
                    // row, just before the count, and appears only when
                    // some filter differs from the default. It resets
                    // everything — the persisted settings included.
                    .when(filtered, |g| {
                        g.child(
                            Button::new("clear-all")
                                .xsmall()
                                .ghost()
                                .icon(IconName::X)
                                .label("Clear all")
                                .debug_selector(|| "filters:clear-all".into())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_all_filters(window, cx);
                                })),
                        )
                    })
                    // The count ends the row at the page's right edge;
                    // the Clear all button takes the slack when it shows.
                    .child(
                        div()
                            .debug_selector(|| "filters:count".into())
                            .flex_none()
                            .when(!filtered, |d| d.ml_auto())
                            .whitespace_nowrap()
                            .text_sm()
                            .text_color(muted)
                            .child(format!(
                                "{} transactions",
                                flow::count(self.row_count as i64)
                            )),
                    )
                    // 3.101: the layout reset — the last thing on the
                    // row's right edge, beside the count it never
                    // shifts. Puts the default 2×2 back and saves it;
                    // *View ▸ Reset dashboard layout* does the same.
                    .child(
                        div()
                            .debug_selector(|| "filters:reset-layout".into())
                            .flex_none()
                            .child(
                                row_action_button(
                                    "reset-layout",
                                    IconName::LayoutDashboard,
                                    "Reset layout",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.reset_dock_layout(window, cx);
                                    },
                                )),
                            ),
                    ),
            )
            // 3.46: the filter chips row — each active narrowing the row
            // itself doesn't show — pinned under the filter row, above
            // the scroller. Empty (no space) when nothing is active.
            .child(self.filter_chips_row(cx))
            .child(match body {
                // 5.3: an empty database is also where a restore begins,
                // so the empty state offers it beside the import hint.
                DashboardBody::NoData => v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_color(muted)
                    .child("Drop an Amex or Simplii CSV export here, or press ⌘O")
                    .child(
                        Button::new("restore-from-export")
                            .link()
                            .label("Restore from export…")
                            .debug_selector(|| "dashboard:restore-link".into())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.restore_backup(window, cx);
                            })),
                    )
                    .into_any_element(),
                _ => {
                    // 3.100: the dock — the four panels in a resizable,
                    // movable 2×2 — replaces the page scroller. There is
                    // no page scroll: each panel scrolls its own content.
                    // The area is built on the first paint (building it
                    // needs a window); its subscription re-applies the
                    // panel minimums after every layout edit or divider
                    // drag.
                    if self.dock.is_none() {
                        let weak = cx.entity().downgrade();
                        // The skin's row-drag latch rides the
                        // subscription below (3.102).
                        let skin = Rc::new(DashboardDock::new(weak));
                        let dock = cx.new(|cx| {
                            DockArea::new("dashboard-dock", Some(LAYOUT_VERSION), window, cx)
                                .with_renderer(Rc::clone(&skin) as Rc<dyn DockAreaRenderer>)
                        });
                        let page = cx.entity().downgrade();
                        let sub = cx.subscribe_in(
                            &dock,
                            window,
                            move |_,
                                  area: &Entity<DockArea>,
                                  ev: &DockEvent,
                                  window: &mut Window,
                                  cx| {
                                if matches!(ev, DockEvent::LayoutChanged) {
                                    // 020 AC3: prune the saved row
                                    // heights first — an edit that
                                    // emptied a row takes its saved
                                    // height with it, and the fold
                                    // below must read the shortened
                                    // list.
                                    let prune_area = area.clone();
                                    let prune_page = page.clone();
                                    window.defer(cx, move |_window, cx| {
                                        prune_row_heights(&prune_area, &prune_page, cx);
                                    });
                                    // 3.102: fold a row-divider drag
                                    // first — it rewrites the split
                                    // sizes the clamp and the save
                                    // read, and grows the page. The
                                    // skin's latch says whether this
                                    // edit was that drag.
                                    let fold_area = area.clone();
                                    let fold_page = page.clone();
                                    let skin = skin.clone();
                                    window.defer(cx, move |window, cx| {
                                        apply_row_resize(
                                            &fold_area,
                                            &fold_page,
                                            skin.take_row_drag(),
                                            window,
                                            cx,
                                        );
                                    });
                                    // Deferred: the clamp must not re-enter
                                    // the dock mid-edit (this event *is* the
                                    // edit settling).
                                    let area = area.clone();
                                    window.defer(cx, move |window, cx| {
                                        clamp_min_sizes(&area, window, cx);
                                    });
                                    // 3.101: the debounced layout save, on
                                    // the same deferral — the page is being
                                    // borrowed here, and it starts its timer
                                    // outside the dock's edit.
                                    let page = page.clone();
                                    window.defer(cx, move |_, cx| {
                                        let _ = page.update(cx, |page, cx| {
                                            page.schedule_layout_save(cx);
                                        });
                                    });
                                }
                            },
                        );
                        self._dock_subs.push(sub);
                        // 3.101: the panel builders a restored layout loads
                        // through, and the handles a layout reset rebuilds
                        // the default 2×2 from.
                        register_dock_panels(panels, cx);
                        self.dock_panels = Some(panels.clone());
                        dock.update(cx, |area, cx| {
                            area.set_center(default_layout(panels), window, cx)
                        });
                        self.dock = Some(dock);
                        // Read the stored layout behind the default; the
                        // save gate lifts when the read resolves.
                        self.start_layout_restore(window, cx);
                    }
                    let dock = self.dock.clone().expect("just created");
                    // 020 AC3: the new-row drop zone's handle on the
                    // dock (the `dock` element itself moves below).
                    let drop_dock = dock.clone();
                    let (list_active, border, radius) = {
                        let theme = cx.theme();
                        (theme.list_active, theme.border, theme.radius)
                    };
                    // 3.102: the rows scroll as a page. The scroll content
                    // is as tall as the row stack — the saved row heights
                    // once a divider drag has settled them, the flex halves
                    // of the viewport until then — so growing a row grows
                    // the page, and the filter row above never moves. The
                    // 12 px gutters: the negative margins live on the
                    // scroller, so the groups' 6 px rings bleed with the
                    // viewport into the page's 16 px padding (as before)
                    // and the content never overflows sideways.
                    let rows_h = if self.dock_row_heights.is_empty() {
                        None
                    } else {
                        Some(self.dock_row_heights.iter().fold(px(0.), |sum, h| sum + *h))
                    };
                    div()
                        .min_w_0()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .ml(-DOCK_GUTTER)
                        .mr(-DOCK_GUTTER)
                        .mb(-DOCK_GUTTER)
                        .child(
                            div()
                                .id("dashboard:dock-scroller")
                                .size_full()
                                .overflow_y_scroll()
                                .restrict_scroll_to_axis()
                                .track_scroll(&self.dock_scroll)
                                .child(
                                    div()
                                        .w_full()
                                        .when_some(rows_h, |d, h| d.h(h))
                                        .when(rows_h.is_none(), |d| d.h_full())
                                        .child(dock),
                                ),
                        )
                        // The always-on bar (ui-conventions, *Scrolling and
                        // overflow*): it overlays the scroller's right edge
                        // once the rows have settled heights; gpui-base's
                        // `Scrollbar` paints its thumb only while the
                        // content overflows, so the bar shows exactly when
                        // the page does.
                        .when(rows_h.is_some(), |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .right_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(px(SCROLLBAR_GUTTER))
                                    .id("dashboard:vscrollbar")
                                    .debug_selector(|| "dashboard:vscrollbar".into())
                                    .child(
                                        Scrollbar::vertical(&self.dock_scroll)
                                            .viewport_from_layout(),
                                    ),
                            )
                        })
                        // 020 AC3: while a panel is being dragged, a
                        // "Drop here for a new row" zone pinned to the
                        // bottom of the dock; releasing over it inserts
                        // the panel as a new row of one below the last.
                        // It exists only for the drag — the window
                        // refreshes on drag start and end, so the zone
                        // appears and goes with the drag itself.
                        .when(cx.has_active_drag(), move |d| {
                            d.child(
                                div()
                                    .id("dashboard:new-row-drop")
                                    .debug_selector(|| "dashboard:new-row-drop".into())
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom_0()
                                    .h(NEW_ROW_DROP_H)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_b(radius)
                                    .bg(list_active.opacity(0.2))
                                    .border_t_1()
                                    .border_color(border)
                                    .text_xs()
                                    .text_color(muted)
                                    .overflow_hidden()
                                    .child("Drop here for a new row")
                                    .on_drop(move |drag: &DragPanel, window, cx| {
                                        drop_to_new_row(&drop_dock, drag.panel(), window, cx);
                                    }),
                            )
                        })
                        .into_any_element()
                }
            });
        // 025 AC2: the row note/tag editor floats over the dock — the
        // page gains a relative wrapper only while an editor is open,
        // and the panel is its absolute child (overlay idiom, as the
        // summary panel's scrollbar overlays), so the layout never moves.
        match self.row_editor.clone() {
            None => page.into_any_element(),
            Some((txn, kind, input)) => v_flex()
                .w_full()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .relative()
                .child(page)
                .child(self.row_editor_panel(txn, kind, &input, cx))
                .into_any_element(),
        }
    }
    /// The row's note/tag editor (025 AC2): the *inline_form* (ui-conventions
    /// *Forms*) floating top-centre over the dock, holding the editor's
    /// input and a Cancel. The Tags editor also lists the row's current
    /// tags as chips, each with a × that detaches it (`remove_row_tag`);
    /// Enter in the input saves/adds (actions.rs). Built only while an
    /// editor is open; its stable id keeps the input and buttons' state
    /// across frames.
    fn row_editor_panel(
        &self,
        txn: i64,
        kind: RowEditorKind,
        input: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (border, radius, bg, muted) = {
            let theme = cx.theme();
            (
                theme.border,
                theme.radius,
                theme.background,
                theme.muted_foreground,
            )
        };
        // The row's tags, read from the table at render time: each write's
        // reload repaints the chip row.
        let tags: Vec<String> = match kind {
            RowEditorKind::Note => Vec::new(),
            RowEditorKind::Tags => self
                .table
                .read(cx)
                .delegate()
                .rows
                .iter()
                .find(|r| r.id == txn)
                .map(|r| r.tags.clone())
                .unwrap_or_default(),
        };
        // 025 T4: tag autocomplete — while the Tags input holds text, the
        // editor lists up to 8 existing tags whose name contains it
        // (case-insensitive), excluding the tags already on the row. The
        // `Change` subscription repaints the page as the user types, and
        // the `tag_totals` mirror (refreshed on load) is read right here:
        // no query at type time.
        let query = match kind {
            RowEditorKind::Note => String::new(),
            RowEditorKind::Tags => input.read(cx).value().trim().to_lowercase(),
        };
        let suggestions: Vec<String> = if query.is_empty() {
            Vec::new()
        } else {
            self.tag_totals
                .iter()
                .filter(|t| t.name.to_lowercase().contains(&query) && !tags.contains(&t.name))
                .take(8)
                .map(|t| t.name.clone())
                .collect()
        };
        div()
            .id("dashboard:row-editor")
            .debug_selector(|| "dashboard:row-editor".into())
            .absolute()
            .top_4()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                inline_form(cx).w(ROW_EDITOR_W).bg(bg).child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .child(field_label(
                            muted,
                            match kind {
                                RowEditorKind::Note => "Note",
                                RowEditorKind::Tags => "Tags",
                            },
                        ))
                        .child(Input::new(input))
                        .when(!tags.is_empty(), |v| {
                            v.child(h_flex().gap_1().flex_wrap().children(
                                tags.iter().cloned().map(|name| {
                                    h_flex()
                                        .gap_1()
                                        .items_center()
                                        .px_1()
                                        .rounded(radius)
                                        .border_1()
                                        .border_color(border)
                                        .text_xs()
                                        .child(name.clone())
                                        .child(
                                            Button::new(format!("tag-remove-{txn}-{name}"))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::X)
                                                .debug_selector({
                                                    let name = name.clone();
                                                    move || {
                                                        format!("dashboard:tag-remove:{txn}:{name}")
                                                    }
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_row_tag(txn, name.clone(), cx);
                                                })),
                                        )
                                }),
                            ))
                        })
                        .when(!suggestions.is_empty(), |v| {
                            v.child(v_flex().gap_1().children(suggestions.into_iter().map(
                                |name| {
                                    Button::new(format!("tag-suggest-{name}"))
                                        .label(name.clone())
                                        .xsmall()
                                        .ghost()
                                        .debug_selector({
                                            let name = name.clone();
                                            move || format!("dashboard:tag-suggest:{name}")
                                        })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.add_row_tag(txn, name.clone(), window, cx);
                                        }))
                                },
                            )))
                        })
                        .child(
                            h_flex().w_full().justify_end().child(
                                Button::new("row-editor-cancel")
                                    .label("Cancel")
                                    .debug_selector(|| "dashboard:row-editor-cancel".into())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_row_editor(cx);
                                    })),
                            ),
                        ),
                ),
            )
            .into_any_element()
    }
    /// Which dashboard empty state applies (task 3.10, ui-conventions
    /// *States*). `total_visible` counts every non-hidden row ignoring all
    /// filters, so it is the "empty database" signal; `row_count` is the
    /// filtered table, so `0` with data present means the filters excluded
    /// everything.
    pub(in crate::ui) fn dashboard_body(&self) -> DashboardBody {
        if self.total_visible == 0 {
            DashboardBody::NoData
        } else if self.row_count == 0 {
            DashboardBody::NoMatches
        } else {
            DashboardBody::Rows
        }
    }
}
