//! The Recurring page (v1.3 AC5/AC6/AC7): the detected series in one
//! [`DataList`] — Merchant, Cadence, Last charge, Next expected and the
//! yearly cost — with *price up* / *stopped* tags, the yearly total in
//! the header summary, optimistic *Ignore* / *Confirm* row actions and a
//! click-to-expand list of the series' member charges underneath. The
//! page renders from the `Catalog` snapshot (`snap.recurring`); ignored
//! series never reach it (`list_recurring` drops them).

use std::rc::Rc;

use financi_db::RecurringRow;

use super::*;
use crate::ui::page::{Cancel, PageEntity, PageEvent, watch_catalog};
use crate::ui::widgets::*;

/// One member charge of the focused series (AC7): the row's own date,
/// merchant and amount, read on row click through a keyed query.
#[derive(Debug, Clone)]
pub(super) struct ChargeRow {
    pub transaction_id: i64,
    pub posted_date: String,
    pub merchant: String,
    pub amount_cents: i64,
}

/// Cadence days → the label the list shows (ui-conventions, *Recurring*).
fn cadence_label(days: i64) -> &'static str {
    match days {
        7 => "Weekly",
        30 => "Monthly",
        91 => "Quarterly",
        365 => "Yearly",
        _ => "Custom",
    }
}

/// The Recurring page. Ignore / Confirm are optimistic (3.84, the Flags
/// page's shape): the row leaves the page's own list in the click's
/// frame and the write follows; a failure puts it back. Recurring writes
/// are not undo-journaled (022), so the toasts pass `undo: None`.
pub(super) struct RecurringPage {
    db: DbWorker,
    /// The shared data model (3.78); `apply` reads the series list off
    /// its snapshot, never a query of its own.
    catalog: Entity<Catalog>,
    /// Shared with the shell — while an export or restore is in flight
    /// both actions are refused (the row ids may name different
    /// transactions after it).
    writes_blocked: Rc<Cell<bool>>,
    focus: FocusHandle,
    visible: bool,
    dirty: bool,
    focus_pending: bool,
    /// The `Catalog` subscription; lives as long as the page.
    _catalog: Subscription,
    // -- State.
    /// The series, minus optimistic removals awaiting their write.
    pub(super) series: Vec<RecurringRow>,
    /// Keeps the list's scroll position across re-renders.
    scroll: VirtualListScrollHandle,
    // -- AC7: the focused series' member charges, listed under the list.
    /// The series whose charges are open, if any (the rules page's
    /// focus shape: clicking the row again closes the panel).
    pub(super) focused: Option<i64>,
    /// The focused series' charges, newest list last by date.
    pub(super) charges: Rc<Vec<ChargeRow>>,
    /// Keeps the charges' scroll position across re-renders.
    charges_scroll: VirtualListScrollHandle,
    /// The in-flight charges load; dropped when the focus moves on.
    charges_task: Option<Task<()>>,
}

impl EventEmitter<PageEvent> for RecurringPage {}

impl PageEntity for RecurringPage {
    /// The list follows re-detection (which rides imports and the full
    /// reload) and the status writes; the charges under the list read
    /// the transaction rows.
    const DEPENDS: Domains = Domains::RECURRING.union(Domains::TX);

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
        self.series = self.catalog.read(cx).snap.recurring.clone();
        // A reload that dropped the focused series (ignored elsewhere,
        // or re-detection lost it) closes the charges panel with it.
        if let Some(id) = self.focused
            && !self.series.iter().any(|r| r.id == id)
        {
            self.focused = None;
            self.charges = Rc::new(Vec::new());
            self.charges_task = None;
        } else if self.focused.is_some() {
            // The charges read transaction rows a write may have changed.
            self.load_charges(cx);
        }
    }
}

impl RecurringPage {
    pub(super) fn new(
        db: DbWorker,
        writes_blocked: Rc<Cell<bool>>,
        catalog: &Entity<Catalog>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _catalog = watch_catalog(catalog, cx);
        Self {
            db,
            catalog: catalog.clone(),
            writes_blocked,
            focus: cx.focus_handle(),
            // `Shell::new` marks the initial page visible right after
            // construction; every page starts hidden.
            visible: false,
            dirty: true,
            focus_pending: false,
            _catalog,
            series: Vec::new(),
            scroll: VirtualListScrollHandle::new(),
            focused: None,
            charges: Rc::new(Vec::new()),
            charges_scroll: VirtualListScrollHandle::new(),
            charges_task: None,
        }
    }

    /// The write behind both row actions: set a series' status.
    /// Optimistic (3.84, like the Flags page): an ignored row leaves the
    /// page's own list in the click's frame and returns at its index if
    /// the write fails; a confirmed row stays in place and gains the
    /// status there (AC2), reverted on failure. Recurring writes are not
    /// undo-journaled (022), so this is `on_db`, never `on_db_undoable`.
    fn set_status(
        &mut self,
        id: i64,
        status: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Refuse writes while an export/restore is in flight — the row
        // ids may name different transactions after it.
        if self.writes_blocked.get() {
            return;
        }
        let (verb, ok_toast) = if status == "ignored" {
            ("ignore", "Ignored.")
        } else {
            ("confirm", "Confirmed.")
        };
        // Ignoring closes the charges panel with the row; a reload would
        // drop it anyway (the series leaves `list_recurring`).
        let ignoring = status == "ignored";
        // The paint: remember where the row was so a failure can put it
        // back (unless a reload has meanwhile brought it back). Confirm
        // keeps the row and flips its status in place (AC2).
        let at = self.series.iter().position(|r| r.id == id);
        let undo = at.map(|index| {
            let old = self.series[index].clone();
            if ignoring {
                self.series.remove(index);
            } else {
                self.series[index].status = status.to_string();
            }
            (index, old)
        });
        if ignoring && self.focused == Some(id) {
            self.focused = None;
            self.charges = Rc::new(Vec::new());
            self.charges_task = None;
        }
        let db = self.db.clone();
        // 3.64: detached — a later action must not cancel this write's
        // continuation and swallow its refresh.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db(&db, move |c| set_recurring_status(c, id, status)).await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok(()) => this.toast(ok_toast, false, cx),
                    Err(e) => {
                        if let Some((index, row)) = undo {
                            match this.series.iter().position(|r| r.id == id) {
                                // Ignore: put the removed row back at its
                                // index. Confirm: just revert the status.
                                None if ignoring => {
                                    let at = index.min(this.series.len());
                                    this.series.insert(at, row);
                                }
                                Some(at) => this.series[at].status = row.status,
                                None => {}
                            }
                        }
                        this.toast(&format!("Could not {verb}: {e}"), true, cx);
                    }
                }
                // Reload the section either way so the snapshot matches
                // the database again.
                cx.emit(PageEvent::Changed(Domains::RECURRING));
                cx.notify();
            });
        })
        .detach();
    }

    /// Feedback goes to the shell's toast stack (a page never owns
    /// window chrome); recurring writes have no Undo, so `undo: None`.
    fn toast(&mut self, message: &str, error: bool, cx: &mut Context<Self>) {
        cx.emit(PageEvent::Toast {
            message: message.to_string(),
            error,
            undo: None,
        });
    }

    /// AC7: open or close one series' charges — the row click calls
    /// this, and clicking the focused row again closes it (the rules
    /// page's `toggle_rule_focus` shape).
    fn toggle_focus(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.focused == Some(id) {
            self.focused = None;
            self.charges = Rc::new(Vec::new());
            self.charges_task = None;
        } else {
            self.focused = Some(id);
            self.charges_scroll = VirtualListScrollHandle::new();
            self.load_charges(cx);
        }
        cx.notify();
    }

    /// Loads the focused series' charges through the worker, keyed per
    /// series id so switching series supersedes the earlier job. A
    /// result that arrives after the focus moved on is dropped;
    /// `Superseded` needs no message.
    fn load_charges(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.focused else { return };
        let db = self.db.clone();
        self.charges_task = Some(cx.spawn(async move |this, cx| {
            let rows = db
                .call_keyed(&format!("recurring_charges:{id}"), move |conn| {
                    let mut stmt = conn.prepare(
                        "SELECT t.id, t.posted_date, t.merchant, t.amount_cents
                           FROM recurring_members rm
                           JOIN transactions t ON t.id = rm.transaction_id
                          WHERE rm.series_id = ?1
                          ORDER BY t.posted_date, t.id",
                    )?;
                    let rows = stmt
                        .query_map([id], |r| {
                            Ok(ChargeRow {
                                transaction_id: r.get(0)?,
                                posted_date: r.get(1)?,
                                merchant: r.get(2)?,
                                amount_cents: r.get(3)?,
                            })
                        })?
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(rows)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.focused != Some(id) {
                    return;
                }
                match rows {
                    Ok(rows) => {
                        this.charges = Rc::new(rows);
                        cx.notify();
                    }
                    // A newer load for the same series took over.
                    Err(DbError::Superseded) => {}
                    Err(_) => {
                        this.charges = Rc::new(Vec::new());
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// The one `DataList` of series, plus the AC7 charges panel under it
    /// when a row is focused (the rules page's split).
    fn series_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let items: Vec<DataItem> = self
            .series
            .iter()
            .enumerate()
            .map(|(ix, r)| DataItem::Row {
                id: ix,
                selected: self.focused == Some(r.id),
                selector: format!("recurring:row:{}", r.id),
            })
            .collect();
        let muted = cx.theme().muted_foreground;
        // Row index → series id, so the cells and actions closures never
        // borrow the page (the Flags page's `shown` pattern).
        let ids: Rc<Vec<i64>> = Rc::new(self.series.iter().map(|r| r.id).collect());
        // AC2: a confirmed row no longer offers *Confirm*.
        let confirmed: Rc<Vec<bool>> = Rc::new(
            self.series
                .iter()
                .map(|r| r.status == "confirmed")
                .collect(),
        );
        let columns = vec![
            DataCol::new("Merchant", Col::Flex, ColAlign::Left),
            DataCol::new("Cadence", Col::Fixed(100.), ColAlign::Left),
            DataCol::new("Last charge", Col::Fixed(110.), ColAlign::Left),
            DataCol::new("Next expected", Col::Fixed(120.), ColAlign::Left),
            DataCol::new("Yearly cost", Col::Fixed(120.), ColAlign::Right),
        ];
        let list = DataList::new(cx.entity(), columns, items)
            .cells({
                let series = self.series.clone();
                move |_, item, _measuring, _, _| match item {
                    DataItem::Row { id, .. } => {
                        let r = &series[*id];
                        let merchant = h_flex()
                            .gap_1()
                            .items_center()
                            .min_w_0()
                            .overflow_hidden()
                            .child(div().child(r.merchant.clone()))
                            .when(r.price_up, |d| {
                                d.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(muted)
                                        .debug_selector({
                                            let id = r.id;
                                            move || format!("recurring:tag:price-up:{id}")
                                        })
                                        .child("price up"),
                                )
                            })
                            .when(r.stopped, |d| {
                                d.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(muted)
                                        .debug_selector({
                                            let id = r.id;
                                            move || format!("recurring:tag:stopped:{id}")
                                        })
                                        .child("stopped"),
                                )
                            })
                            .when(r.status == "confirmed", |d| {
                                d.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(muted)
                                        .debug_selector({
                                            let id = r.id;
                                            move || format!("recurring:tag:confirmed:{id}")
                                        })
                                        .child("confirmed"),
                                )
                            });
                        vec![
                            ListCell::from(merchant.into_any_element()),
                            div()
                                .debug_selector({
                                    let id = r.id;
                                    let label = cadence_label(r.cadence_days);
                                    move || format!("recurring:cadence:{id}:{label}")
                                })
                                .child(cadence_label(r.cadence_days))
                                .into_any_element()
                                .into(),
                            div().child(r.last_date.clone()).into_any_element().into(),
                            div()
                                .child(r.next_expected.clone())
                                .into_any_element()
                                .into(),
                            div()
                                .child(flow::money(r.yearly_cost_cents))
                                .into_any_element()
                                .into(),
                        ]
                    }
                    DataItem::Group { .. } => Vec::new(),
                }
            })
            .scroll(self.scroll.clone())
            .heading_selectors("recurring")
            .selector("recurring:list")
            .row_click(|this, ix, _window, cx| {
                if let Some(r) = this.series.get(ix) {
                    let id = r.id;
                    this.toggle_focus(id, cx);
                }
            })
            .actions(170., move |_, item, _, cx| match item {
                DataItem::Row { id, .. } => {
                    let is_confirmed = confirmed[*id];
                    let id = ids[*id];
                    let mut actions = vec![
                        Button::new(SharedString::from(format!("recurring-ignore-{id}")))
                            .label("Ignore")
                            .ghost()
                            .xsmall()
                            .debug_selector(move || format!("recurring:ignore:{id}"))
                            .tooltip("This merchant is not a subscription")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_status(id, "ignored", window, cx);
                            }))
                            .into_any_element(),
                    ];
                    // AC2: a confirmed row keeps *Ignore* but not *Confirm*.
                    if !is_confirmed {
                        actions.push(
                            Button::new(SharedString::from(format!("recurring-confirm-{id}")))
                                .label("Confirm")
                                .ghost()
                                .xsmall()
                                .debug_selector(move || format!("recurring:confirm:{id}"))
                                .tooltip("Keep watching this subscription")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_status(id, "confirmed", window, cx);
                                }))
                                .into_any_element(),
                        );
                    }
                    actions
                }
                DataItem::Group { .. } => Vec::new(),
            });
        if self.focused.is_none() {
            return panel(cx, false).child(list).into_any_element();
        }
        // AC7: with a series focused the panel splits — the series list
        // on top (~55 %), its charges below (~45 %), divided by a border
        // (the rules page's matches-panel shape).
        let border = cx.theme().border;
        let charges = self.charges.clone();
        let charge_items: Vec<DataItem> = charges
            .iter()
            .map(|c| DataItem::Row {
                id: c.transaction_id as usize,
                selected: false,
                selector: format!("recurring:charge:{}", c.transaction_id),
            })
            .collect();
        panel(cx, false)
            .child(
                v_flex()
                    .flex_grow(55.)
                    .flex_basis(px(0.))
                    .min_h(px(120.))
                    .overflow_hidden()
                    .child(list),
            )
            .child(
                v_flex()
                    .flex_grow(45.)
                    .flex_basis(px(0.))
                    .min_h(px(160.))
                    .border_t_1()
                    .border_color(border)
                    .overflow_hidden()
                    .debug_selector(|| "recurring:charges".into())
                    .child(
                        DataList::new(cx.entity(), Self::charges_columns(), Rc::new(charge_items))
                            .cells(move |_, item, _measuring, _, _| match item {
                                DataItem::Row { id, .. } => {
                                    let c =
                                        charges.iter().find(|c| c.transaction_id as usize == *id);
                                    let Some(c) = c else {
                                        return Vec::new();
                                    };
                                    vec![
                                        div()
                                            .child(c.posted_date.clone())
                                            .into_any_element()
                                            .into(),
                                        ListCell::text(c.merchant.clone()),
                                        div()
                                            .child(flow::money(c.amount_cents))
                                            .into_any_element()
                                            .into(),
                                    ]
                                }
                                DataItem::Group { .. } => Vec::new(),
                            })
                            .scroll(self.charges_scroll.clone())
                            .hide_heading()
                            .selector("recurring:charges-list"),
                    ),
            )
            .into_any_element()
    }

    /// The charges panel's columns: Date, the one flex Merchant,
    /// Amount right (ui-conventions, *Recurring*).
    fn charges_columns() -> Vec<DataCol> {
        vec![
            DataCol::new("Date", Col::Fixed(110.), ColAlign::Left),
            DataCol::new("Merchant", Col::Flex, ColAlign::Left),
            DataCol::new("Amount", Col::Fixed(120.), ColAlign::Right),
        ]
    }
}

impl Render for RecurringPage {
    /// The Recurring page (AC5/AC6/AC7): header with the count and the
    /// yearly total, one panel holding the series list (and the charges
    /// panel under it when a row is focused), the empty state. No
    /// banner (ui-conventions, *Pages*, D8); no sidebar pill.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Focusing the root when the page is shown waits for the end of
        // the frame so its element exists first.
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let muted = cx.theme().muted_foreground;
        let total: i64 = self.series.iter().map(|r| r.yearly_cost_cents).sum();
        let summary = format!(
            "{} subscriptions · {} a year",
            flow::count(self.series.len() as i64),
            flow::money(total)
        );
        let body: AnyElement = if self.series.is_empty() {
            panel(cx, false)
                .child(
                    v_flex()
                        .debug_selector(|| "recurring:empty".to_string())
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .text_color(muted)
                        .child("No subscriptions yet.")
                        .child(
                            div()
                                .debug_selector(|| "recurring:empty-help".to_string())
                                .text_sm()
                                .max_w(px(420.))
                                .text_center()
                                .child(
                                    "Subscriptions appear here automatically once a \
                                     merchant charges you 3 or more times on a weekly, \
                                     monthly, quarterly or yearly schedule at about the \
                                     same amount.",
                                ),
                        ),
                )
                .into_any_element()
        } else {
            // 033: a muted hint above the list explains where the series
            // come from and what the row actions mean.
            v_flex()
                .flex_1()
                .min_h_0()
                .gap_1()
                .child(
                    div()
                        .debug_selector(|| "recurring:hint".to_string())
                        .text_sm()
                        .text_color(muted)
                        .child(
                            "Found in your transactions. Confirm the real subscriptions \
                             and ignore the rest; click a row to see its charges.",
                        ),
                )
                .child(self.series_list(cx))
                .into_any_element()
        };
        // The page's own key context, so Escape is *this* page's Cancel
        // (`ui::init` binds it per context); the root takes focus when
        // the page is shown. The header carries the summary's test
        // selector, so a probe checks the exact text it renders.
        v_flex()
            .track_focus(&self.focus)
            .key_context("Recurring")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| {
                // Nothing armed and no transient UI on this page; the
                // binding exists so the page owns Escape.
                cx.propagate();
            }))
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(
                page_header(cx, "Recurring", summary.clone(), Vec::new())
                    .debug_selector(move || format!("recurring:summary:{summary}")),
            )
            .child(body)
            .into_any_element()
    }
}
