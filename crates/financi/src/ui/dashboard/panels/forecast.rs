//! The Forecast panel (026): the next three months projected by
//! [`financi_db::forecast`] — one column per month with a stacked bar of
//! the month's scheduled bills over its median variable spend, an income
//! marker at the recurring-income line, and the projected net under the
//! month label — plus the list of bills due in the next 30 days. The
//! projection ignores the dashboard filters, so it rides every load
//! ([`crate::ui::dashboard::load`]) and repaints on `DATA`.
//!
//! The bars scale to the tallest column of the window (income line or
//! stack) and paint as fixed-height flex children, the same
//! proportional-height recipe [`crate::ui::widgets::StackedBarChart`]
//! uses, but without the measurement machinery: three columns always
//! fit, so nothing scrolls.

use super::*;
use crate::flow::{money, month_label};
use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::tooltip::Tooltip;

/// Height of one month's bar area, in pixels (ui-conventions: chart
/// regions keep one fixed content height per panel).
const CHART_H: f32 = 128.;
/// Width of one month's bar, in pixels.
const BAR_W: f32 = 40.;
/// Thickness of the income marker, in pixels.
const INCOME_H: f32 = 3.;
/// The upcoming-bills window, in days.
const UPCOMING_DAYS: i64 = 30;

impl DashboardState {
    /// The Forecast panel body (the dock draws the title row).
    pub(in crate::ui) fn forecast_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (muted, success, danger, blue, cyan) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.success,
                theme.danger,
                theme.blue,
                theme.cyan,
            )
        };
        // *States*: with no recurring anything there is nothing to
        // project — the empty state names where to fix it.
        if self.forecast.is_empty() {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("No recurring income or bills yet."),
                )
                .into_any_element();
        }
        // The vertical scale: the tallest column across the window,
        // comparing each month's income line against its bill+variable
        // stack. Centred on absolute values — bills and variable spend
        // are stored signed (negative = money out).
        let spend_of = |m: &financi_db::ForecastMonth| -> i64 {
            -(m.bills.iter().map(|b| b.1).sum::<i64>() + m.variable_spend_cents)
        };
        let max = self
            .forecast
            .iter()
            .map(|m| m.recurring_income_cents.max(spend_of(m)))
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        // Space left for the stack once the marker's thickness is
        // taken off the top of its column.
        let area = CHART_H - INCOME_H;
        let columns = self.forecast.iter().enumerate().map(|(ix, m)| {
            // Owned copies: the tooltip closures are 'static.
            let income = m.recurring_income_cents;
            let var = -m.variable_spend_cents;
            let bills_spend = -m.bills.iter().map(|b| b.1).sum::<i64>();
            let spend = spend_of(m);
            let scale = |cents: i64| px(area * cents.max(0) as f32 / max);
            let bills_h = scale(bills_spend);
            let var_h = scale(var);
            // The marker floats above the stack by the income surplus;
            // when the stack tops the income it sits on the stack.
            let gap = scale(income - spend);
            let bar = div()
                .id(SharedString::from(format!("forecast:bar:{ix}")))
                .debug_selector(move || format!("forecast:bar:{ix}"))
                .w(px(BAR_W))
                .flex()
                .flex_col()
                .justify_end()
                .when(bills_h > px(0.), |col| {
                    col.child(
                        div()
                            .id(SharedString::from(format!("forecast:bar:{ix}:bills")))
                            .size_full()
                            .h(bills_h)
                            .bg(blue)
                            .rounded_t_xs()
                            .tooltip(move |window, cx| {
                                Tooltip::element(move |_, _| {
                                    div()
                                        .debug_selector(move || {
                                            format!("forecast:tooltip:bills:{ix}")
                                        })
                                        .child(format!("Bills {}", money(-bills_spend)))
                                })
                                .build(window, cx)
                            }),
                    )
                })
                .when(var_h > px(0.), |col| {
                    col.child(
                        div()
                            .id(SharedString::from(format!("forecast:bar:{ix}:variable")))
                            .size_full()
                            .h(var_h)
                            .bg(cyan)
                            .tooltip(move |window, cx| {
                                Tooltip::element(move |_, _| {
                                    div()
                                        .debug_selector(move || {
                                            format!("forecast:tooltip:variable:{ix}")
                                        })
                                        .child(format!("Variable {}", money(var)))
                                })
                                .build(window, cx)
                            }),
                    )
                });
            v_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_1()
                .child(
                    v_flex()
                        .h(px(CHART_H))
                        .w_full()
                        .justify_end()
                        .items_center()
                        .when(income > 0, |col| {
                            col.child(
                                div()
                                    .id(SharedString::from(format!("forecast:income:{ix}")))
                                    .debug_selector(move || format!("forecast:income:{ix}"))
                                    .w(px(BAR_W + 24.))
                                    .h(px(INCOME_H))
                                    .rounded_full()
                                    .bg(success)
                                    .tooltip(move |window, cx| {
                                        Tooltip::element(move |_, _| {
                                            div()
                                                .debug_selector(move || {
                                                    format!("forecast:tooltip:income:{ix}")
                                                })
                                                .child(format!("Income {}", money(income)))
                                        })
                                        .build(window, cx)
                                    }),
                            )
                        })
                        .when(income > spend, |col| col.child(div().w_full().h(gap)))
                        .child(bar),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(month_label(&m.month)),
                )
                .child(
                    div()
                        .debug_selector(move || format!("forecast:net:{ix}"))
                        .text_xs()
                        .text_color(if m.net_cents < 0 { danger } else { success })
                        .child(money(m.net_cents)),
                )
        });
        // The next 30 days of scheduled bills, soonest first. The
        // window can straddle a month boundary, so walk every
        // projected month (months, and bills within them, are sorted).
        let cutoff = Self::today() + chrono::Duration::days(UPCOMING_DAYS);
        let upcoming: Vec<_> = self
            .forecast
            .iter()
            .flat_map(|m| m.bills.iter())
            .filter(|(_, _, d)| *d <= cutoff)
            .collect();
        let bill_rows = upcoming
            .iter()
            .enumerate()
            .map(|(ix, (merchant, amount, date))| {
                h_flex()
                    .id(SharedString::from(format!("forecast:bill:{ix}")))
                    .debug_selector(move || format!("forecast:bill:{ix}"))
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(date.format("%Y-%m-%d").to_string()),
                    )
                    .child(div().text_xs().truncate().child(merchant.clone()))
                    .child(div().flex_1())
                    .child(div().text_xs().child(money(*amount)))
            });
        v_flex()
            .size_full()
            .min_w_0()
            .p_4()
            .gap_2()
            .child(
                h_flex()
                    .debug_selector(|| "forecast:chart".to_string())
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .items_end()
                    .gap_4()
                    .children(columns),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(legend_swatch(blue, muted, "Bills"))
                    .child(legend_swatch(cyan, muted, "Variable"))
                    .child(legend_swatch(success, muted, "Income")),
            )
            .child(
                v_flex()
                    .id("forecast:bills")
                    .debug_selector(|| "forecast:bills".into())
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Bills in the next 30 days"),
                    )
                    .when(upcoming.is_empty(), |list| {
                        list.child(div().text_xs().text_color(muted).child("None."))
                    })
                    .children(bill_rows),
            )
            .into_any_element()
    }
}

/// One legend chip: a small filled square and its `text_xs` label.
fn legend_swatch(color: Hsla, muted: Hsla, label: &'static str) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_1()
        .child(div().size_2().rounded_xs().bg(color))
        .child(div().text_xs().text_color(muted).child(label))
}

/// The Forecast panel as a dock-shaped entity (3.100 pattern): owns
/// nothing but its handle on [`DashboardState`] and a subscription
/// narrowed to the changes it paints from.
pub(in crate::ui::dashboard) struct ForecastPanel {
    /// The shared state this panel reads.
    state: Entity<DashboardState>,
    /// The state subscription; lives as long as the panel.
    _subs: Subscription,
    /// Dock focus handle (`Panel`'s `Focusable` bound).
    focus: FocusHandle,
}

impl ForecastPanel {
    pub(super) fn new(state: Entity<DashboardState>, cx: &mut Context<Self>) -> Self {
        const MASK: DashboardChanges = DashboardChanges::DATA.union(DashboardChanges::MEASURED);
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

impl Render for ForecastPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.state.update(cx, |state, cx| state.forecast_panel(cx))
    }
}

impl Focusable for ForecastPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<PanelEvent> for ForecastPanel {}

impl Panel for ForecastPanel {
    fn panel_name(&self) -> &'static str {
        "forecast"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}
