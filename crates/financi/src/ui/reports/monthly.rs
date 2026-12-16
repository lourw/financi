//! The *Monthly review* tab (024 T2, AC3; 028 T1, T2): the year stepper
//! (`‹ 2026 ›`, ±12 months) and the `Jan`…`Dec` month chips, then the
//! four panels over
//! [`MonthlyReview`] — totals (spend, income, net, spend vs the
//! trailing average), biggest changes, new merchants and largest
//! expenses. Amounts are `flow::money`; the review's cents are already
//! positive for spend.

use super::*;

use super::year::MONTH_NAMES;
use gpui_kit::base::Selectable as _;

use chrono::{Datelike, NaiveDate};

/// Shift a `YYYY-MM` month by `delta` calendar months (wraps years; an
/// unparsable month comes back unchanged).
pub(super) fn shift_month(month: &str, delta: i32) -> String {
    let Ok(first) = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d") else {
        return month.to_string();
    };
    let ix = first.year() * 12 + first.month0() as i32 + delta;
    NaiveDate::from_ymd_opt(ix.div_euclid(12), ix.rem_euclid(12) as u32 + 1, 1)
        .unwrap_or(first)
        .format("%Y-%m")
        .to_string()
}

/// A panel with the standard title row (ui-conventions, *Components*,
/// `Panel`): `text_sm` semibold title, content padded `p_4`.
pub(super) fn card(cx: &App, title: &'static str, selector: &'static str) -> Div {
    panel(cx, true)
        .w_full()
        .flex_none()
        .debug_selector(move || selector.to_string())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

/// One muted "nothing here" line inside a card.
pub(super) fn none_line(cx: &App, selector: &'static str, text: &'static str) -> Div {
    div()
        .debug_selector(move || selector.to_string())
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

impl ReportsPage {
    /// The whole Monthly tab: picker above the four cards, scrollable.
    pub(super) fn monthly_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let month = self.month.clone();
        let year = month.split('-').next().unwrap_or("").to_string();
        let year_label = year.clone();
        // 028 AC2: twelve month buttons pick any month of the shown
        // year in one click; the picked chip reads selected (`:active`).
        let month_num = month
            .get(5..7)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let mut chips = h_flex().gap_1();
        for (i, name) in MONTH_NAMES.iter().enumerate() {
            let mm = format!("{:02}", i + 1);
            let selected = i as u32 + 1 == month_num;
            let selector = format!(
                "reports:month-chip:{mm}{}",
                if selected { ":active" } else { "" }
            );
            chips = chips.child(
                Button::new(("reports-month-chip", i))
                    .label(*name)
                    .ghost()
                    .xsmall()
                    .selected(selected)
                    .debug_selector(move || selector.clone())
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        let year: String = this.month.chars().take(4).collect();
                        this.set_month(format!("{year}-{mm}"), cx);
                    })),
            );
        }
        let picker = h_flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("reports-monthly-prev-year")
                    .icon(IconName::ChevronLeft)
                    .debug_selector(|| "reports:monthly-prev-year".to_string())
                    .on_click(cx.listener(|this, _, _window, cx| {
                        let prev = shift_month(&this.month, -12);
                        this.set_month(prev, cx);
                    })),
            )
            .child(
                div()
                    .id("reports-month")
                    .debug_selector(move || format!("reports:month:{month}"))
                    .child(
                        div()
                            .id("reports-monthly-year")
                            .debug_selector(move || format!("reports:monthly-year:{year}"))
                            .text_sm()
                            .child(year_label),
                    ),
            )
            .child(
                Button::new("reports-monthly-next-year")
                    .icon(IconName::ChevronRight)
                    .debug_selector(|| "reports:monthly-next-year".to_string())
                    .on_click(cx.listener(|this, _, _window, cx| {
                        let next = shift_month(&this.month, 12);
                        this.set_month(next, cx);
                    })),
            )
            .child(chips);
        let body: AnyElement = match self.review.clone() {
            None => panel(cx, false)
                .child(none_line(cx, "reports:loading", "Loading…"))
                .into_any_element(),
            // 029 AC1: Totals full width as a stat strip, Biggest
            // changes and New merchants side by side in two equal
            // columns, Largest expenses full width below.
            Some(review) => v_flex()
                .w_full()
                .gap_3()
                .child(Self::totals_card(cx, &review))
                .child(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Self::changes_card(cx, &review)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Self::merchants_card(cx, &review)),
                        ),
                )
                .child(Self::expenses_card(cx, &review))
                .into_any_element(),
        };
        div()
            .id("reports-monthly-scroll")
            .debug_selector(|| "reports:monthly".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(v_flex().w_full().gap_3().child(picker).child(body))
            .into_any_element()
    }

    /// Spend, income, net and spend vs the trailing 6-month average.
    fn totals_card(cx: &App, review: &MonthlyReview) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let stat = |label: &'static str, selector: &'static str, value: String| {
            v_flex()
                .gap_0p5()
                .child(div().text_xs().text_color(muted).child(label))
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .debug_selector(move || selector.to_string())
                        .child(value),
                )
        };
        card(cx, "Totals", "reports:totals")
            .child(
                h_flex()
                    .w_full()
                    .gap_6()
                    .justify_between()
                    .child(stat(
                        "Spend",
                        "reports:spend",
                        flow::money(review.spend_cents),
                    ))
                    .child(stat(
                        "Income",
                        "reports:income",
                        flow::money(review.income_cents),
                    ))
                    .child(stat("Net", "reports:net", flow::money(review.net_cents)))
                    .child(stat(
                        "Spend vs 6-mo avg",
                        "reports:vs-avg",
                        flow::money(review.spend_vs_avg_cents),
                    )),
            )
            .into_any_element()
    }

    /// The five categories that moved most against their own trailing
    /// average: name, the month's spend, the Δ and its percentage.
    fn changes_card(cx: &App, review: &MonthlyReview) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let mut card = card(cx, "Biggest changes", "reports:changes");
        if review.category_changes.is_empty() {
            card = card.child(none_line(cx, "reports:changes-none", "No changes."));
        }
        for ch in &review.category_changes {
            let selector = format!("reports:change:{}:{}", ch.name, ch.change_cents);
            let pct = ch
                .change_pct
                .map(|p| format!("{p:+.0}%"))
                .unwrap_or_default();
            card = card.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .pt_2()
                    .debug_selector(move || selector)
                    .child(div().flex_1().min_w_0().text_sm().child(ch.name.clone()))
                    .child(div().text_sm().child(flow::money(ch.cents)))
                    .child(
                        div()
                            .w(px(110.))
                            .text_right()
                            .text_sm()
                            .child(flow::money(ch.change_cents)),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .text_right()
                            .text_xs()
                            .text_color(muted)
                            .child(pct),
                    ),
            );
        }
        card.into_any_element()
    }

    /// Merchants with a spend row this month and none before.
    fn merchants_card(cx: &App, review: &MonthlyReview) -> AnyElement {
        let mut card = card(cx, "New merchants", "reports:new-merchants");
        if review.new_merchants.is_empty() {
            card = card.child(none_line(
                cx,
                "reports:new-merchants-none",
                "No new merchants.",
            ));
        }
        for name in &review.new_merchants {
            let selector = format!("reports:new-merchant:{name}");
            card = card.child(
                div()
                    .w_full()
                    .pt_2()
                    .text_sm()
                    .debug_selector(move || selector)
                    .child(name.clone()),
            );
        }
        card.into_any_element()
    }

    /// The month's ten largest expense rows, biggest first.
    fn expenses_card(cx: &App, review: &MonthlyReview) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let mut card = card(cx, "Largest expenses", "reports:expenses");
        if review.top_expenses.is_empty() {
            card = card.child(none_line(cx, "reports:expenses-none", "No expenses."));
        }
        for e in &review.top_expenses {
            let selector = format!("reports:expense:{}", e.id);
            card = card.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .pt_2()
                    .debug_selector(move || selector)
                    .child(div().text_sm().child(e.date.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .child(e.merchant.clone().unwrap_or_else(|| e.description.clone())),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(flow::money(e.cents)),
                    ),
            );
        }
        card.into_any_element()
    }
}
