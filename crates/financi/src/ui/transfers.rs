//! The Transfers page (3.62), a page entity since 3.79.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use financi_db::TransferCandidate;

use super::*;
use crate::ui::page::{Cancel, PageEntity, PageEvent, watch_catalog};
use crate::ui::widgets::*;

/// The Transfers page (3.74 state, 3.79 entity): the open transfer reviews
/// left behind by pairing, and (21 T2) the transfers themselves. The
/// sidebar pill counts the reviews (from the `Catalog` snapshot, so a
/// hidden page's mirror being stale is fine); the page lists each review
/// with its candidates, then every paired transfer and unpaired transfer
/// row. 3.89: the list is a shared [`DataList`] — one collapsible group
/// per review — so the page also remembers which groups are collapsed and
/// the list's scroll position.
pub(super) struct TransfersPage {
    db: DbWorker,
    /// The shared data model (3.78); `apply` reads the review list off its
    /// snapshot, never a query of its own.
    catalog: Entity<Catalog>,
    /// 5.3 review fix: shared with the shell — while an export or restore
    /// is in flight every write here is refused (the row ids may name
    /// different transactions after it).
    writes_blocked: Rc<Cell<bool>>,
    focus: FocusHandle,
    visible: bool,
    dirty: bool,
    focus_pending: bool,
    /// The `Catalog` subscription (3.79); lives as long as the page.
    _catalog: Subscription,
    // -- State (3.74).
    /// 015 T1: shared with the render frame — `render` clones the `Rc`
    /// instead of deep-cloning every review and candidate.
    pub(super) transfer_reviews: Rc<Vec<TransferReview>>,
    /// 21 T2: the transfers list — paired transfers and unpaired
    /// transfer rows, newest first (the catalog's `list_transfers`).
    pub(super) transfers: Vec<TransferPair>,
    /// Review ids whose candidate rows are hidden (3.89).
    collapsed: HashSet<i64>,
    /// 015 T1 AC1: bumped by everything the review list is a pure
    /// function of — a fresh review list landing (`apply`) and a collapse
    /// (`toggle_review`) — and the items cache's fingerprint.
    items_gen: u64,
    /// 015 T1 AC1: the review list's items and size table, rebuilt only
    /// when `items_gen` changes (the queue page's pattern), so a scroll
    /// or unrelated repaint frame shares both `Rc`s.
    items_cache: DataListCache,
    /// The flat candidate list the row cells and actions index — rebuilt
    /// in the same pass as the items (also inside `items_cache`).
    candidates: RefCell<Rc<Vec<(i64, TransferCandidate)>>>,
    /// Group header amounts by review id — a map lookup in the header
    /// cells, where the old code scanned a Vec per header (015 T1).
    amounts: RefCell<Rc<HashMap<i64, i64>>>,
    /// Keeps the list's scroll position across re-renders (3.89).
    pub(super) scroll: VirtualListScrollHandle,
    /// 21 T2: the transfers list's own handle (one per list).
    pairs_scroll: VirtualListScrollHandle,
}

impl EventEmitter<PageEvent> for TransfersPage {}

impl PageEntity for TransfersPage {
    /// The review list follows pairing writes and imports; the undo of an
    /// import re-runs the engine and re-opens reviews, so the history too.
    const DEPENDS: Domains = Domains::TRANSFERS.union(Domains::IMPORTS);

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
        let snap = &self.catalog.read(cx).snap;
        self.transfer_reviews = Rc::new(snap.reviews.clone());
        self.transfers = snap.transfers.clone();
        // 015 T1: the review list moved — the next frame rebuilds the
        // items, the candidate list and the amounts off the new gen.
        self.items_gen += 1;
    }
}

impl TransfersPage {
    pub(super) fn new(
        db: DbWorker,
        writes_blocked: Rc<Cell<bool>>,
        catalog: Entity<Catalog>,
        cx: &mut Context<Self>,
    ) -> Self {
        let _catalog = watch_catalog(&catalog, cx);
        Self {
            db,
            catalog,
            writes_blocked,
            focus: cx.focus_handle(),
            // `Shell::new` marks the initial page visible right after
            // construction; every page starts hidden.
            visible: false,
            dirty: true,
            focus_pending: false,
            _catalog,
            transfer_reviews: Rc::new(Vec::new()),
            transfers: Vec::new(),
            collapsed: HashSet::new(),
            items_gen: 0,
            items_cache: DataListCache::new(),
            candidates: RefCell::new(Rc::new(Vec::new())),
            amounts: RefCell::new(Rc::new(HashMap::new())),
            scroll: VirtualListScrollHandle::new(),
            pairs_scroll: VirtualListScrollHandle::new(),
        }
    }

    /// Resolve an open transfer review by pairing its row with `candidate`
    /// (Transfers page, 4.2). The engine re-runs on the same commit, so a
    /// fresh review list and table come back on the next refresh.
    pub(super) fn pair_transfer(
        &mut self,
        transaction_id: i64,
        candidate: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 5.3 review fix: refuse writes while an export/restore is in
        // flight — the row ids may name different transactions after it.
        if self.writes_blocked.get() {
            return;
        }
        let db = self.db.clone();
        // 3.64: detached — a later action must not cancel this write's
        // continuation and swallow its refresh.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db_undoable(&db, "pair transfer", move |c| {
                resolve_transfer_review(c, transaction_id, Some(candidate))
            })
            .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok((_, _action)) => this.toast("Paired transfer.", false, cx),
                    Err(e) => this.toast(&format!("Could not pair: {e}"), true, cx),
                }
                cx.emit(PageEvent::Changed(Domains::TRANSFERS_TX));
                cx.notify();
            });
        })
        .detach();
    }

    /// Mark an open review's row *not a transfer* (Transfers page, 4.2): the
    /// row is excluded from pairing for good and the review is dropped.
    pub(super) fn mark_not_transfer(
        &mut self,
        transaction_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 5.3 review fix: refuse writes while an export/restore is in flight.
        if self.writes_blocked.get() {
            return;
        }
        let db = self.db.clone();
        // 3.64: detached — see `pair_transfer`.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db_undoable(&db, "mark not a transfer", move |c| {
                resolve_transfer_review(c, transaction_id, None)
            })
            .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok((_, _action)) => this.toast("Marked as not a transfer.", false, cx),
                    Err(e) => this.toast(&format!("Could not update: {e}"), true, cx),
                }
                cx.emit(PageEvent::Changed(Domains::TRANSFERS_TX));
                cx.notify();
            });
        })
        .detach();
    }

    /// 3.89: show or hide one review's candidate rows — the group
    /// header's chevron calls this through the [`DataList`] toggle.
    /// 015 T1: the collapsed set feeds the items, so the cache's gen moves.
    fn toggle_review(&mut self, transaction_id: i64, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.collapsed.remove(&transaction_id) {
            self.collapsed.insert(transaction_id);
        }
        self.items_gen += 1;
        cx.notify();
    }

    /// Unpair a linked transaction from the row menu (4.2): both sides are
    /// cleared, rules re-apply, and the engine re-runs.
    pub(super) fn unpair_row(
        &mut self,
        transaction_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 5.3 review fix: refuse writes while an export/restore is in flight.
        if self.writes_blocked.get() {
            return;
        }
        let db = self.db.clone();
        // 3.64: detached — see `pair_transfer`.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db_undoable(&db, "unpair transaction", move |c| {
                unpair_transaction(c, transaction_id)
            })
            .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok((_, _action)) => this.toast("Unpaired transaction.", false, cx),
                    Err(e) => this.toast(&format!("Could not unpair: {e}"), true, cx),
                }
                cx.emit(PageEvent::Changed(Domains::TRANSFERS_TX));
                cx.notify();
            });
        })
        .detach();
    }

    /// Feedback goes to the shell's toast stack (3.79: a page never owns
    /// window chrome).
    fn toast(&mut self, message: &str, error: bool, cx: &mut Context<Self>) {
        cx.emit(PageEvent::Toast {
            message: message.to_string(),
            error,
            undo: None,
        });
    }

    /// The reviews section (4.2, unchanged by 21 T2): one [`DataList`] —
    /// a collapsible group header per open review over the review's
    /// candidate rows, each with a hover-revealed *Pair* button and a
    /// *Not a transfer* action on the header.
    fn reviews_section(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // 015 T1 AC1: the items, the flat candidate list the row cells
        // and actions index, and the group amounts ride on one cache —
        // rebuilt in a single pass only when `items_gen` moves (a review
        // change or a collapse). A scroll or unrelated repaint frame
        // shares the `Rc`s and builds nothing (build-counter test).
        let (items, sizes) = self.items_cache.get_or_build(self.items_gen, || {
            let mut candidates: Vec<(i64, TransferCandidate)> = Vec::new();
            let mut items: Vec<DataItem> = Vec::new();
            let mut amounts: HashMap<i64, i64> = HashMap::new();
            for r in self.transfer_reviews.iter() {
                let txn = r.transaction_id;
                let collapsed = self.collapsed.contains(&txn);
                items.push(DataItem::Group {
                    id: txn,
                    collapsed,
                    name: r.description.clone().into(),
                    count: Some(flow::count(r.candidates.len() as i64).into()),
                    selector: format!("transfers:review:{txn}"),
                });
                for c in &r.candidates {
                    candidates.push((txn, c.clone()));
                    if !collapsed {
                        items.push(DataItem::Row {
                            id: candidates.len() - 1,
                            selected: false,
                            selector: format!("transfers:candidate:{txn}:{}", c.id),
                        });
                    }
                }
                amounts.insert(txn, r.amount_cents);
            }
            *self.candidates.borrow_mut() = Rc::new(candidates);
            *self.amounts.borrow_mut() = Rc::new(amounts);
            items
        });
        let candidates = self.candidates.borrow().clone();
        let amounts = self.amounts.borrow().clone();
        let columns = vec![
            DataCol::new("Date", Col::Fixed(110.), ColAlign::Left),
            DataCol::new("Account", Col::Fixed(200.), ColAlign::Left),
            DataCol::new("Description", Col::Flex, ColAlign::Left),
            DataCol::new("Amount", Col::Fixed(120.), ColAlign::Right),
        ];
        let list = DataList::new(cx.entity(), columns, items)
            .sizes(sizes)
            .cells({
                let candidates = candidates.clone();
                move |_, item, _measuring, _, _| match item {
                    DataItem::Row { id, .. } => {
                        let c = &candidates[*id].1;
                        vec![
                            div().child(c.posted_date.clone()).into_any_element().into(),
                            // Account and description are text cells:
                            // the list ellipsizes them and attaches
                            // the full-text tooltip (3.89 review).
                            ListCell::text(c.account.clone()),
                            ListCell::text(c.description.clone()),
                            div()
                                .child(flow::money(c.amount_cents))
                                .into_any_element()
                                .into(),
                        ]
                    }
                    DataItem::Group { id, .. } => {
                        // 015 T1: a map lookup, not the old O(N) scan.
                        let amount = amounts.get(id).copied().unwrap_or(0);
                        vec![div().child(flow::money(amount)).into_any_element().into()]
                    }
                }
            })
            .scroll(self.scroll.clone())
            .heading_selectors("transfers")
            .selector("transfers:list")
            .toggle(|this, id, window, cx| this.toggle_review(id, window, cx))
            .actions(120., {
                let candidates = candidates.clone();
                move |_, item, _, cx| match item {
                    DataItem::Row { id, .. } => {
                        let txn = candidates[*id].0;
                        let cand = candidates[*id].1.id;
                        vec![
                            Button::new(SharedString::from(format!("pair-{txn}-{cand}")))
                                .label("Pair")
                                .xsmall()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.pair_transfer(txn, cand, window, cx);
                                }))
                                .into_any_element(),
                        ]
                    }
                    DataItem::Group { id, .. } => {
                        let txn = *id;
                        vec![
                            Button::new(SharedString::from(format!("not-transfer-{txn}")))
                                .label("Not a transfer")
                                .ghost()
                                .xsmall()
                                .tooltip("Never offer this row for pairing")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.mark_not_transfer(txn, window, cx);
                                }))
                                .into_any_element(),
                        ]
                    }
                }
            });
        panel(cx, false).child(list).into_any_element()
    }

    /// 21 T2: the transfers section — every paired transfer (one row,
    /// legs out → in) and every unpaired transfer row, newest first,
    /// each pair with a hover-revealed *Unpair* action
    /// ([`Self::unpair_row`]).
    fn pairs_section(&mut self, pairs: Vec<TransferPair>, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let items: Vec<DataItem> = pairs
            .iter()
            .enumerate()
            .map(|(ix, p)| DataItem::Row {
                id: ix,
                selected: false,
                selector: format!("transfers:pair:{}", p.out_id),
            })
            .collect();
        let columns = vec![
            DataCol::new("Date", Col::Fixed(110.), ColAlign::Left),
            DataCol::new("From → To", Col::Flex, ColAlign::Left),
            DataCol::new("Amount", Col::Fixed(120.), ColAlign::Right),
            DataCol::new("Kind", Col::Fixed(140.), ColAlign::Left),
        ];
        let pairs = Rc::new(pairs);
        let count = pairs.len();
        let list = DataList::new(cx.entity(), columns, items)
            .cells({
                let pairs = pairs.clone();
                move |_, item, _measuring, _, _| match item {
                    DataItem::Row { id, .. } => {
                        let p = &pairs[*id];
                        // An unpaired row shows its own account only.
                        let route = match &p.to_account {
                            Some(to) => format!("{} → {}", p.from_account, to),
                            None => p.from_account.clone(),
                        };
                        vec![
                            div().child(p.date.clone()).into_any_element().into(),
                            // Text cells: ellipsized with the full-text
                            // tooltip (3.89).
                            ListCell::text(route),
                            div()
                                .child(flow::money(p.amount_cents))
                                .into_any_element()
                                .into(),
                            ListCell::text(p.kind.clone()),
                        ]
                    }
                    DataItem::Group { .. } => Vec::new(),
                }
            })
            .scroll(self.pairs_scroll.clone())
            .heading_selectors("transfers-pairs")
            .selector("transfers:pairs")
            .actions(40., {
                let pairs = pairs.clone();
                move |_, item, _, cx| match item {
                    DataItem::Row { id, .. } => {
                        // Only a pair has a link to break; an unpaired
                        // row offers nothing.
                        if pairs[*id].in_id.is_none() {
                            return Vec::new();
                        }
                        let out = pairs[*id].out_id;
                        vec![
                            row_action_button(
                                SharedString::from(format!("transfers-unpair-{out}")),
                                IconName::X,
                                "Unpair",
                            )
                            .debug_selector(move || format!("transfers:unpair:{out}"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.unpair_row(out, window, cx);
                            }))
                            .into_any_element(),
                        ]
                    }
                    DataItem::Group { .. } => Vec::new(),
                }
            });
        panel(cx, false)
            .child(
                div()
                    .flex_shrink_0()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .text_sm()
                    .text_color(muted)
                    .debug_selector(|| "transfers:pairs-heading".to_string())
                    .child(format!("Transfers · {}", flow::count(count as i64))),
            )
            .child(list)
            .into_any_element()
    }
}

impl Render for TransfersPage {
    /// The Transfers page (4.2), on the shared design system (3.89): one
    /// panel holding one [`DataList`] — a collapsible group header per
    /// open review (description, candidate count, amount, and a *Not a
    /// transfer* action) over the review's candidate rows, each with a
    /// hover-revealed *Pair* button. No banner, no sheet (ui-conventions,
    /// *Pages*, D8); the sidebar pill carries the count.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 3.79: focusing the root when the page is shown waits for the end
        // of the frame so its element exists first (the Rules page's search
        // focus does the same, `rules_focus_pending`).
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let muted = cx.theme().muted_foreground;
        // 015 T1: the reviews clone is an `Rc` bump; the section reads
        // the mirror (and the caches) off `self`.
        let reviews = self.transfer_reviews.clone();
        let pairs = self.transfers.clone();
        let body: AnyElement = if reviews.is_empty() && pairs.is_empty() {
            // 21 T2: the page lists transfers too, so the empty state
            // appears only when there is nothing in either section.
            panel(cx, false)
                .child(
                    div()
                        .debug_selector(|| "transfers:empty".to_string())
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(muted)
                        .child("No transfers yet."),
                )
                .into_any_element()
        } else {
            // 21 T2: the open reviews first (unchanged), then the
            // transfers list; `panel` fills its share, so the two
            // sections split the page when both show.
            let mut sections: Vec<AnyElement> = Vec::new();
            if !reviews.is_empty() {
                sections.push(self.reviews_section(cx));
            }
            if !pairs.is_empty() {
                sections.push(self.pairs_section(pairs, cx));
            }
            v_flex()
                .flex_1()
                .min_h_0()
                .gap_3()
                .children(sections)
                .into_any_element()
        };
        // 3.79: the page's own key context, so Escape is *this* page's
        // Cancel (`ui::init` binds it per context); the root takes focus
        // when the page is shown.
        v_flex()
            .track_focus(&self.focus)
            .key_context("Transfers")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| {
                // Nothing armed and no transient UI on this page (3.79);
                // the binding exists so the page owns Escape.
                cx.propagate();
            }))
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(page_header(
                cx,
                "Transfers",
                format!(
                    "{} to review",
                    flow::count(self.transfer_reviews.len() as i64)
                ),
                Vec::new(),
            ))
            .child(body)
            .into_any_element()
    }
}
