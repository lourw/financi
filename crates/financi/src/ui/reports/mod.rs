//! The Reports page (024, AC3): *Monthly review* and *Year in review*
//! tabs over the report queries in `financi_db::reports`. Read-only —
//! it never writes to the database, so it carries no `writes_blocked`
//! guard and emits no `PageEvent` of its own beyond toasts (the shell
//! still subscribes, like every page). The Monthly tab is [`monthly`],
//! the Year tab (with the CSV/HTML exports, AC4) is [`year`].

mod monthly;
mod year;

use super::*;
use crate::ui::page::{Cancel, PageEntity, PageEvent, watch_catalog};
use crate::ui::widgets::*;

use financi_db::reports::{MonthlyReview, YearReview};
use gpui_kit::component::tab::{Tab, TabBar};

/// Tab indices: *Monthly review* first (AC3), *Year in review* second.
const TAB_MONTHLY: usize = 0;
const TAB_YEAR: usize = 1;

/// The Reports page. The review is a keyed read re-run on show, on
/// every month change, and whenever its catalog domains move; stale
/// answers are dropped (the Recurring charges pattern).
pub(super) struct ReportsPage {
    db: DbWorker,
    focus: FocusHandle,
    visible: bool,
    dirty: bool,
    focus_pending: bool,
    /// The `Catalog` subscription; lives as long as the page.
    _catalog: Subscription,
    // -- State.
    /// The selected tab (`TAB_MONTHLY` / `TAB_YEAR`).
    tab: usize,
    /// The month under review, `YYYY-MM`; defaults to the previous
    /// calendar month — the last *full* one.
    pub(super) month: String,
    /// The loaded review for `month`; `None` until the worker answers.
    pub(super) review: Option<Rc<MonthlyReview>>,
    /// The in-flight `monthly_review` load; a newer month supersedes it.
    review_task: Option<Task<()>>,
    /// The year under review; defaults to the pinable today's year.
    pub(super) year: i32,
    /// The loaded year review; `None` until the worker answers.
    pub(super) year_review: Option<Rc<YearReview>>,
    /// The in-flight `year_review` load; a newer year supersedes it.
    year_task: Option<Task<()>>,
    /// Whether the Export menu (CSV / HTML) is open.
    export_menu: bool,
}

impl EventEmitter<PageEvent> for ReportsPage {}

impl PageEntity for ReportsPage {
    /// The review reads spend rows and their categories; the rules'
    /// effects (transfers and hidden rows) leave it.
    const DEPENDS: Domains = Domains::CATEGORIES_RULES_TX;

    fn visible(&self) -> bool {
        self.visible
    }

    fn dirty(&self) -> bool {
        self.dirty
    }

    fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    fn set_shown(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn set_focus_pending(&mut self, pending: bool) {
        self.focus_pending = pending;
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        // Nothing to mirror off the snapshot — the review queries *are*
        // the page's data, so a change in their domains re-runs both.
        self.load_month(cx);
        self.load_year(cx);
    }
}

impl ReportsPage {
    pub(super) fn new(
        db: DbWorker,
        catalog: &Entity<Catalog>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _catalog = watch_catalog(catalog, cx);
        Self {
            db,
            focus: cx.focus_handle(),
            // `Shell::new` marks the initial page visible right after
            // construction; every page starts hidden.
            visible: false,
            dirty: true,
            focus_pending: false,
            _catalog,
            tab: TAB_MONTHLY,
            month: monthly::shift_month(&DashboardState::today().format("%Y-%m").to_string(), -1),
            review: None,
            review_task: None,
            year: year::current_year(),
            year_review: None,
            year_task: None,
            export_menu: false,
        }
    }

    /// The review for `self.month`, keyed per month so a switch
    /// supersedes the earlier job; a result that arrives after the
    /// month moved on is dropped and `Superseded` needs no message.
    fn load_month(&mut self, cx: &mut Context<Self>) {
        let month = self.month.clone();
        let db = self.db.clone();
        self.review_task = Some(cx.spawn(async move |this, cx| {
            let query = month.clone();
            let review = db
                .call_keyed(&format!("monthly_review:{month}"), move |conn| {
                    financi_db::reports::monthly_review(conn, &query)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.month != month {
                    return;
                }
                match review {
                    Ok(review) => {
                        this.review = Some(Rc::new(review));
                        cx.notify();
                    }
                    // A newer month's load took over.
                    Err(DbError::Superseded) => {}
                    Err(_) => {
                        this.review = None;
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// The month picker's prev / next: move the review window and
    /// reload it (the label and every panel follow).
    fn set_month(&mut self, month: String, cx: &mut Context<Self>) {
        if month == self.month {
            return;
        }
        self.month = month;
        self.review = None;
        self.load_month(cx);
        cx.notify();
    }

    /// The year picker's prev / next: move the review window and reload
    /// it (the label, the grid and every Δ follow).
    fn set_year(&mut self, year: i32, cx: &mut Context<Self>) {
        if year == self.year {
            return;
        }
        self.year = year;
        self.year_review = None;
        self.export_menu = false;
        self.load_year(cx);
        cx.notify();
    }

    /// The review for `self.year`, keyed per year like the monthly read;
    /// a result that arrives after the year moved on is dropped.
    fn load_year(&mut self, cx: &mut Context<Self>) {
        let year = self.year;
        let db = self.db.clone();
        self.year_task = Some(cx.spawn(async move |this, cx| {
            let review = db
                .call_keyed(&format!("year_review:{year}"), move |conn| {
                    financi_db::reports::year_review(conn, year)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.year != year {
                    return;
                }
                match review {
                    Ok(review) => {
                        this.year_review = Some(Rc::new(review));
                        cx.notify();
                    }
                    // A newer year's load took over.
                    Err(DbError::Superseded) => {}
                    Err(_) => {
                        this.year_review = None;
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// Feedback goes to the shell's toast stack (a page never owns
    /// window chrome; the Recurring page's pattern).
    fn toast(&mut self, message: &str, error: bool, cx: &mut Context<Self>) {
        cx.emit(PageEvent::Toast {
            message: message.to_string(),
            error,
            undo: None,
        });
    }
}

impl Render for ReportsPage {
    /// The Reports page (AC3): header, the two tabs, and the selected
    /// tab's body. No banner (ui-conventions, *Pages*, D8); no sidebar
    /// pill.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Focusing the root when the page is shown waits for the end of
        // the frame so its element exists first.
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let tab = self.tab;
        // The tab bar's callback is a plain closure, so it reaches the
        // page through its entity.
        let page = cx.entity();
        v_flex()
            .track_focus(&self.focus)
            .key_context("Reports")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| {
                // Nothing armed and no transient UI on this page; the
                // binding exists so the page owns Escape.
                cx.propagate();
            }))
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(page_header(cx, "Reports", "", Vec::new()))
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "reports:tabs".to_string())
                    .child(
                        TabBar::new("reports-tabs")
                            .child(
                                Tab::new()
                                    .label("Monthly review")
                                    .debug_selector(|| "reports:tab:monthly".to_string()),
                            )
                            .child(
                                Tab::new()
                                    .label("Year in review")
                                    .debug_selector(|| "reports:tab:year".to_string()),
                            )
                            .selected_index(tab)
                            .on_click(move |ix, _window, cx| {
                                page.update(cx, |this, cx| {
                                    this.tab = *ix;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(if tab == TAB_YEAR {
                self.year_body(cx)
            } else {
                self.monthly_body(cx)
            })
            .into_any_element()
    }
}
