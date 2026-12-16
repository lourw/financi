//! The *Year in review* tab (024 T3, AC3/AC4): the year picker, a
//! `DataList` of the category × month grid with a Total and a Δ vs last
//! year column, and the top-merchants card. **Export** offers the same
//! grid as CSV and as a self-contained HTML report, each through the
//! save dialog (the Imports page's export pattern) with a toast naming
//! the written path.

use super::*;

use super::monthly::{card, none_line};
use crate::ui::imports::save_dir;

use chrono::Datelike;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use financi_db::reports::YearReview;

/// Month-heading titles for the grid (ui-conventions, *Dates*: the year
/// rides in the picker, so the columns are bare months). `DataCol`
/// titles are `&'static str`, hence a const table.
pub(super) const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The year picker's default: the pinable today's calendar year.
pub(super) fn current_year() -> i32 {
    DashboardState::today().year()
}

/// The heading title for a `YYYY-MM` column; `""` when unparsable.
fn month_title(month: &str) -> &'static str {
    month
        .split('-')
        .nth(1)
        .and_then(|mm| mm.parse::<usize>().ok())
        .and_then(|n| MONTH_NAMES.get(n.saturating_sub(1)).copied())
        .unwrap_or("")
}

/// `cents` as plain decimal units for the exports (`-1234` → `-12.34`,
/// `30000` → `300.00`) — file format, not UI text (`flow::money`
/// carries the currency symbol and grouping).
fn units(cents: i64) -> String {
    let (sign, abs) = if cents < 0 {
        ("-", cents.unsigned_abs())
    } else {
        ("", cents as u64)
    };
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

/// One CSV field: quoted with doubled quotes when it contains a comma,
/// a quote or a line break; plain otherwise (`financi_db::export`'s
/// rule).
fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Write `bytes` to `path` atomically: a temp file beside the target,
/// then a rename; the temp file is removed if anything fails (the same
/// pattern as `financi_db::export::write_atomic`).
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_file_name(format!(".financi-year-{}.tmp", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// `name → year total` for the previous year's summary rows, so each
/// row's Δ is a lookup (a category absent last year has Δ = its own
/// total).
fn previous_totals(review: &YearReview) -> HashMap<&str, i64> {
    review
        .previous
        .summary
        .rows
        .iter()
        .map(|row| (row.name.as_str(), row.total))
        .collect()
}

/// The year's CSV export (AC4): the header is `Category` plus every
/// `YYYY-MM` column plus `Total` and `Δ vs <last year>`; one row per
/// summary row, amounts in plain decimal units.
fn year_csv(review: &YearReview) -> String {
    let prev = previous_totals(review);
    let mut out = String::from("Category");
    for month in &review.totals.summary.months {
        out.push(',');
        out.push_str(month);
    }
    out.push_str(&format!(",Total,Δ vs {}\n", review.year - 1));
    for row in &review.totals.summary.rows {
        out.push_str(&csv_field(&row.name));
        for cents in &row.months {
            out.push(',');
            out.push_str(&units(*cents));
        }
        let delta = row.total - prev.get(row.name.as_str()).copied().unwrap_or(0);
        out.push_str(&format!(",{},{}\n", units(row.total), units(delta)));
    }
    out
}

/// `&` `<` `>` escaped for the HTML report.
fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The self-contained HTML report (AC4): one inline-styled file with
/// the category × month grid (Total and Δ columns) and the top
/// merchants, no external assets.
fn year_html(review: &YearReview) -> Vec<u8> {
    let prev = previous_totals(review);
    let mut out = String::new();
    out.push_str(&format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <title>Financi — Year in review {year}</title><style>\
         body{{font:14px/1.5 system-ui;margin:2rem;color:#1a1a1a}}\
         table{{border-collapse:collapse;margin:1rem 0}}\
         th,td{{border:1px solid #ccc;padding:4px 10px;text-align:right}}\
         th:first-child,td:first-child{{text-align:left}}\
         h2{{margin-top:2rem}}</style></head><body>",
        year = review.year
    ));
    out.push_str(&format!(
        "<h1>Year in review {year}</h1><table><tr><th>Category</th>",
        year = review.year
    ));
    for month in &review.totals.summary.months {
        out.push_str(&format!("<th>{}</th>", html_escape(month)));
    }
    out.push_str(&format!(
        "<th>Total</th><th>Δ vs {}</th></tr>",
        review.year - 1
    ));
    for row in &review.totals.summary.rows {
        out.push_str(&format!("<tr><td>{}</td>", html_escape(&row.name)));
        for cents in &row.months {
            out.push_str(&format!("<td>{}</td>", units(*cents)));
        }
        let delta = row.total - prev.get(row.name.as_str()).copied().unwrap_or(0);
        out.push_str(&format!(
            "<td>{}</td><td>{}</td></tr>",
            units(row.total),
            units(delta)
        ));
    }
    out.push_str("</table><h2>Top merchants</h2><table><tr><th>Merchant</th><th>Total</th><th>Transactions</th></tr>");
    for merchant in &review.totals.top_merchants {
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            html_escape(&merchant.merchant),
            units(merchant.total_cents),
            merchant.count
        ));
    }
    out.push_str("</table></body></html>");
    out.into_bytes()
}

/// The save dialog's default (`~/Desktop/financi-year-2026.csv`).
fn year_default_path(year: i32, ext: &str) -> (PathBuf, String) {
    (save_dir(), format!("financi-year-{year}.{ext}"))
}

impl ReportsPage {
    /// The whole Year tab: picker and Export above the grid, top
    /// merchants under it.
    pub(super) fn year_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let year = self.year;
        let picker = h_flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("reports-prev-year")
                    .icon(IconName::ChevronLeft)
                    .debug_selector(|| "reports:prev-year".to_string())
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.set_year(this.year - 1, cx);
                    })),
            )
            .child(
                div()
                    .id("reports-year")
                    .debug_selector(move || format!("reports:year:{year}"))
                    .text_sm()
                    .child(year.to_string()),
            )
            .child(
                Button::new("reports-next-year")
                    .icon(IconName::ChevronRight)
                    .debug_selector(|| "reports:next-year".to_string())
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.set_year(this.year + 1, cx);
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("reports-export")
                    .icon(IconName::Download)
                    .label("Export")
                    .debug_selector(|| "reports:export".to_string())
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.export_menu = !this.export_menu;
                        cx.notify();
                    })),
            )
            .when(self.export_menu, |row| {
                row.child(
                    Button::new("reports-export-csv")
                        .label("CSV")
                        .ghost()
                        .xsmall()
                        .debug_selector(|| "reports:export-csv".to_string())
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.export_year(false, cx);
                        })),
                )
                .child(
                    Button::new("reports-export-html")
                        .label("HTML")
                        .ghost()
                        .xsmall()
                        .debug_selector(|| "reports:export-html".to_string())
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.export_year(true, cx);
                        })),
                )
            });
        let body: AnyElement = match self.year_review.clone() {
            None => panel(cx, false)
                .child(none_line(cx, "reports:year-loading", "Loading…"))
                .into_any_element(),
            Some(review) => v_flex()
                .w_full()
                .gap_3()
                .child(Self::grid_panel(cx, &review))
                .child(Self::year_merchants_card(cx, &review))
                .into_any_element(),
        };
        // 029 AC2: the tab body scrolls at its natural height instead of
        // stretching the grid to fill the viewport.
        v_flex()
            .id("reports-year-scroll")
            .debug_selector(|| "reports:year".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(v_flex().w_full().gap_3().child(picker).child(body))
            .into_any_element()
    }

    /// The category × month grid as one `DataList` (ui-conventions,
    /// *Reports*): Category flex, one 72 px right-aligned column per
    /// month, then Total and Δ vs last year.
    fn grid_panel(cx: &mut Context<Self>, review: &Rc<YearReview>) -> AnyElement {
        let review = review.clone();
        let months: Vec<&'static str> = review
            .totals
            .summary
            .months
            .iter()
            .map(|m| month_title(m))
            .collect();
        let deltas: Vec<i64> = {
            let prev = previous_totals(&review);
            review
                .totals
                .summary
                .rows
                .iter()
                .map(|row| row.total - prev.get(row.name.as_str()).copied().unwrap_or(0))
                .collect()
        };
        let items: Vec<DataItem> = review
            .totals
            .summary
            .rows
            .iter()
            .enumerate()
            .map(|(ix, row)| DataItem::Row {
                id: ix,
                selected: false,
                selector: format!("reports:year-category:{}:{}", row.name, deltas[ix]),
            })
            .collect();
        let mut columns = vec![DataCol::new("Category", Col::Flex, ColAlign::Left)];
        for title in &months {
            columns.push(DataCol::new(title, Col::Fixed(72.), ColAlign::Right));
        }
        columns.push(DataCol::new("Total", Col::Fixed(100.), ColAlign::Right));
        columns.push(DataCol::new(
            "Δ vs last year",
            Col::Fixed(110.),
            ColAlign::Right,
        ));
        // 029 AC2: the panel is exactly tall enough for the heading and
        // the rows (+2 px of border) — a bounded viewport for the
        // `DataList`, with no stretched empty space below the rows.
        let rows = items.len().max(1) as f32;
        let list = DataList::new(cx.entity(), columns, items)
            .cells(move |_, item, _measuring, _, _| {
                let DataItem::Row { id, .. } = item else {
                    return Vec::new();
                };
                let row = &review.totals.summary.rows[*id];
                let mut cells = vec![ListCell::text(row.name.clone())];
                for cents in &row.months {
                    cells.push(div().child(flow::money(*cents)).into_any_element().into());
                }
                cells.push(
                    div()
                        .child(flow::money(row.total))
                        .into_any_element()
                        .into(),
                );
                cells.push(
                    div()
                        .child(flow::money(deltas[*id]))
                        .into_any_element()
                        .into(),
                );
                cells
            })
            .heading_selectors("reports")
            .selector("reports:year-grid");
        panel(cx, false)
            .flex_none()
            .h(px(LIST_HEADING_HEIGHT + rows * LIST_ROW_HEIGHT + 2.))
            .child(list)
            .into_any_element()
    }

    /// The year's top-20 merchants: name, spend and row count.
    fn year_merchants_card(cx: &App, review: &YearReview) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let mut card = card(cx, "Top merchants", "reports:year-merchants");
        if review.totals.top_merchants.is_empty() {
            card = card.child(none_line(
                cx,
                "reports:year-merchants-none",
                "No merchants.",
            ));
        }
        for m in &review.totals.top_merchants {
            let selector = format!("reports:year-merchant:{}", m.merchant);
            card = card.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .pt_2()
                    .debug_selector(move || selector)
                    .child(div().flex_1().min_w_0().text_sm().child(m.merchant.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{}×", m.count)),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .text_right()
                            .text_sm()
                            .child(flow::money(m.total_cents)),
                    ),
            );
        }
        card.into_any_element()
    }

    /// Export CSV… / Export HTML… (AC4): the save dialog defaults to
    /// `~/Desktop/financi-year-<year>.<ext>`; the bytes come from the
    /// already-loaded review (no DB round trip), land atomically, and
    /// the toast names the full path. A cancelled prompt says nothing.
    fn export_year(&mut self, html: bool, cx: &mut Context<Self>) {
        self.export_menu = false;
        let Some(review) = self.year_review.clone() else {
            return;
        };
        let ext = if html { "html" } else { "csv" };
        let (dir, name) = year_default_path(review.year, ext);
        let response = cx.prompt_for_new_path(&dir, Some(&name));
        let bytes = if html {
            year_html(&review)
        } else {
            year_csv(&review).into_bytes()
        };
        cx.spawn(async move |this, cx| {
            let chosen = match response.await {
                Ok(Ok(Some(dest))) => Some(dest),
                _ => None,
            };
            let result =
                chosen.map(|dest| write_atomic(&dest, &bytes).map(|()| dest.display().to_string()));
            let _ = this.update(cx, |this, cx| match result {
                Some(Ok(label)) => this.toast(&format!("Exported to {label}"), false, cx),
                Some(Err(err)) => this.toast(&format!("Export failed: {err}"), true, cx),
                // Cancelled prompt: nothing happened, nothing to say.
                None => {}
            });
        })
        .detach();
    }
}
