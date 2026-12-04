//! The To categorize page (3.62, page entity in 3.83). 3.91: the list is
//! the shared `DataList` inside a `panel()` under a `page_header()`.

use std::cell::RefCell;

use super::*;
use crate::ui::page::{Cancel, PageEntity, PageEvent, watch_catalog};
use crate::ui::widgets::*;

/// The To-categorize columns (3.22, on the `DataList` in 3.91): heading row
/// and rows share the column definitions, and Merchant — the one flex
/// column — absorbs a narrow window instead of pushing the picker and the
/// Categorize button past the app's minimum width. 006 T1: the Transactions
/// and Dates columns folded into the Merchant cell (muted count) and its
/// tooltip (date range).
const QUEUE_TOTAL_W: f32 = 100.;
const QUEUE_PICKER_W: f32 = 200.;
/// 006 T2: the row's rule controls moved into an Edit rule popover opened
/// from the `DataList`'s reserved actions column — a single hover-revealed
/// pencil (`row_action_button`, like the Rules page's row actions), so 28
/// px and no column of its own.
const QUEUE_RULE_ACTION_W: f32 = 28.;
/// 006 T1: the Categorize column is a single ghost `xsmall` icon button
/// (`row_action_button`) with a "Categorize" tooltip, so 32 px and an
/// untitled heading — the tooltip names the action, and the narrower
/// column gives Merchant even more room at the minimum window.
const QUEUE_CATEGORIZE_W: f32 = 32.;

/// 3.83: how far outside the rendered range a picker survives a prune — a
/// screenful (24 rows at 40 px), so scrolling back by less than a page
/// never drops a row's picker or its pick.
const QUEUE_PICKER_MARGIN: usize = 24;

/// The To-categorize page (3.83): the pending list grouped by merchant,
/// the per-visible-row category pickers and the error banner. The list is
/// a mirror of the `Catalog` snapshot; `apply` refreshes it and retires
/// pickers whose merchant left the queue.
pub(super) struct QueuePage {
    db: DbWorker,
    /// The shared data model (3.78); `apply` reads the queue and the
    /// category tree off its snapshot, never a query of its own.
    catalog: Entity<Catalog>,
    /// 5.3 review fix: shared with the shell — while an export or restore
    /// is in flight every write here is refused (the group's row ids may
    /// name different rows after it).
    writes_blocked: Rc<Cell<bool>>,
    pub(super) focus: FocusHandle,
    visible: bool,
    dirty: bool,
    focus_pending: bool,
    /// The `Catalog` subscription (3.83); lives as long as the page.
    _catalog: Subscription,
    // -- Page state (3.74).
    /// The queue: uncategorized transactions grouped by merchant, newest
    /// first (as [`uncategorized_by_merchant`] returns them).
    pub(super) groups: Vec<UncategorizedGroup>,
    /// 011 T2: generation of `groups` — bumped at every mutation (the
    /// `apply` load, the categorize remove, the failed-write undo
    /// insert). The two caches below key on it, so a frame where the
    /// groups did not change — every scroll frame — rebuilds neither
    /// (011 AC3).
    groups_gen: u64,
    /// 011 T2: the list's `DataItem`s and size table, rebuilt only when
    /// `groups_gen` changes (008's `DataListCache`).
    items_cache: DataListCache,
    /// 011 T2: the header summary — pure in the groups (totals and
    /// merchant count), so it is cached against `groups_gen` too.
    summary: Option<(u64, String)>,
    /// 3.19: pickers exist only for rows the list has built, and 3.83
    /// prunes the ones that drift outside the rendered range, so this map
    /// stays the size of the visible slice, not the queue. 3.91: the
    /// `DataList` paints rows through `Fn(&V, …)`, so the map lives behind
    /// a `RefCell` — the cells callback gets or creates pickers through it
    /// with only `&self`.
    pub(super) pickers: RefCell<HashMap<String, Entity<SelectState<SubChoices>>>>,
    /// The grouped category items the pickers above currently hold (the
    /// `Catalog` Rc pushed into them); `apply` re-sets items only when
    /// that pointer changes, not on every refresh.
    pub(super) picker_items: Option<Rc<Vec<SelectGroup<SubChoice>>>>,
    /// 3.34: one per live picker — a `Confirm` re-renders the rows so the
    /// row's Categorize button flips from disabled to enabled the frame a
    /// category is picked. Retired with its picker in `apply` and in
    /// [`Self::prune_visible`].
    pub(super) picker_subs: RefCell<HashMap<String, Subscription>>,
    /// 3.95: the row's rule-pattern input, created lazily with its picker
    /// and pruned with it. Blank (or whitespace) means the merchant name —
    /// the placeholder shows it — and the regex switch is ignored then.
    pub(super) inputs: RefCell<HashMap<String, Entity<InputState>>>,
    /// 3.95: the regex switch per row, off by default (the Rules page's
    /// add-rule row is the reference for the control).
    pub(super) regexes: RefCell<HashMap<String, bool>>,
    /// 3.95: one per live input — Enter in the pattern input acts like the
    /// row's Categorize button. Retired with its input like `picker_subs`
    /// with its picker.
    input_subs: RefCell<HashMap<String, Subscription>>,
    /// 3.83: `apply` has no window, and `SelectState::set_items` needs one,
    /// so a category-list change is flagged here and the pickers catch up
    /// at the top of `render`.
    pickers_need_items: bool,
    /// The banner text above the list.
    pub(super) error: Option<String>,
    /// 3.21: the virtualized list's scroll handle, alive as long as the
    /// page (see the note on `tree_scroll` in 3.21).
    pub(super) scroll: VirtualListScrollHandle,
    /// 3.91: `[painted_lo, painted_hi)` — the group indices the current
    /// paint pass builds; the prune window (3.83). H4: set from the
    /// exact pass range `DataList::on_pass` reports.
    painted_lo: Cell<usize>,
    painted_hi: Cell<usize>,
    /// 011 T1: `on_pass` sets this when a frame reports its paint range,
    /// and the first real (non-measuring) cell of that frame prunes and
    /// clears it — the prune that used to run for every built row now
    /// runs exactly once per frame, with the current frame's window
    /// (`on_pass` fires during prepaint, after `render`, so pruning at
    /// the top of `render` would act a frame late).
    prune_due: Cell<bool>,
    /// 3.21: the range of rows the queue built last frame, for the
    /// long-queue tests (3.91: folded up from the `DataList` cells calls).
    #[cfg(test)]
    pub(super) range: std::cell::Cell<(usize, usize)>,
    /// 3.19: how many queue rows the virtualized list built for the last
    /// layout pass — the visible slice, not the whole queue. Observability
    /// for the long-queue tests (like `tree_rows_built`).
    #[cfg(test)]
    pub(super) rows_built: std::cell::Cell<usize>,
    /// 011 T1: how many row entities (pickers and pattern inputs) the
    /// row path has created in total — the entity-churn test reads it to
    /// prove a scroll inside the keep margin rebuilds nothing.
    #[cfg(test)]
    pub(super) queue_entities_created: std::cell::Cell<usize>,
}

impl EventEmitter<PageEvent> for QueuePage {}

impl PageEntity for QueuePage {
    /// The list renders the uncategorized transactions and the category
    /// labels; the writes here (a new rule plus its re-run) move both.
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
        let (groups, choices) = {
            let cat = self.catalog.read(cx);
            (cat.snap.queue.clone(), cat.cat_choices())
        };
        self.groups = groups;
        // 011 T2: the groups changed — the next frame rebuilds the list's
        // items and the summary off the new generation.
        self.groups_gen += 1;
        // 3.19: a refresh that dropped a group drops its picker; 3.34: the
        // Categorize-mirror subscription retires with it.
        let current: HashSet<&str> = self.groups.iter().map(|g| g.merchant.as_str()).collect();
        self.pickers
            .borrow_mut()
            .retain(|merchant, _| current.contains(merchant.as_str()));
        self.picker_subs
            .borrow_mut()
            .retain(|merchant, _| self.pickers.borrow().contains_key(merchant.as_str()));
        // 3.95: the row's rule pattern retires with its picker — the same
        // rule a refresh that dropped the group applies to both maps.
        self.inputs
            .borrow_mut()
            .retain(|merchant, _| current.contains(merchant.as_str()));
        self.regexes
            .borrow_mut()
            .retain(|merchant, _| current.contains(merchant.as_str()));
        self.input_subs
            .borrow_mut()
            .retain(|merchant, _| self.inputs.borrow().contains_key(merchant.as_str()));
        // 3.19: re-set the survivors' items only when the category list
        // changed, not on every refresh — and 3.83: `set_items` needs a
        // window, so flag it and let `render` push the new items.
        // 3.59: the items are the shared grouped list; a rebuild in
        // `Catalog` hands out a fresh `Rc`, so a pointer compare is the
        // change test. 011 T1: the pickers' menu width is pure in that
        // same list, so the `Catalog` recomputes it once per rebuild
        // (`cat_menu_width`) — the page never computes it per frame.
        if self
            .picker_items
            .as_ref()
            .is_none_or(|held| !Rc::ptr_eq(held, &choices))
        {
            self.picker_items = Some(choices);
            self.pickers_need_items = true;
        }
    }
}

impl QueuePage {
    pub(super) fn new(
        db: DbWorker,
        writes_blocked: Rc<Cell<bool>>,
        catalog: &Entity<Catalog>,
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
            groups: Vec::new(),
            groups_gen: 0,
            items_cache: DataListCache::new(),
            summary: None,
            pickers: RefCell::new(HashMap::new()),
            picker_items: None,
            picker_subs: RefCell::new(HashMap::new()),
            inputs: RefCell::new(HashMap::new()),
            regexes: RefCell::new(HashMap::new()),
            input_subs: RefCell::new(HashMap::new()),
            pickers_need_items: false,
            error: None,
            scroll: VirtualListScrollHandle::new(),
            painted_lo: Cell::new(0),
            painted_hi: Cell::new(0),
            prune_due: Cell::new(false),
            #[cfg(test)]
            range: std::cell::Cell::new((0, 0)),
            #[cfg(test)]
            rows_built: std::cell::Cell::new(0),
            #[cfg(test)]
            queue_entities_created: std::cell::Cell::new(0),
        }
    }

    /// 5.3: a restore replaced the database — every picker selection names
    /// a row or category that may not exist in the new file.
    pub(super) fn reset_after_restore(&mut self, cx: &mut Context<Self>) {
        self.pickers.borrow_mut().clear();
        self.picker_subs.borrow_mut().clear();
        self.inputs.borrow_mut().clear();
        self.regexes.borrow_mut().clear();
        self.input_subs.borrow_mut().clear();
        self.picker_items = None;
        self.pickers_need_items = false;
        self.error = None;
        cx.notify();
    }

    /// 3.19: the picker for one queue row, built on first use. Only visible
    /// rows render, so the page holds a picker for what's on screen — a
    /// new one gets the current category list. 3.91: the `DataList` cells
    /// callback only has `&self`, so the map is a `RefCell` and this takes
    /// `&self` too; `queue_picker` is the same call for tests and callers
    /// holding `&mut`.
    fn picker_for_row(
        &self,
        merchant: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SelectState<SubChoices>> {
        let existing = self.pickers.borrow().get(merchant).cloned();
        if let Some(picker) = existing {
            return picker;
        }
        // 3.59: the shared grouped items — every row's picker offers the
        // same list, searchable, and each owns its own filter state.
        // 011 T1: the items arrive as the `Catalog` `Rc`, and the
        // delegate holds that same `Rc` — building a picker for a row is
        // a pointer clone, not a deep copy of the category tree.
        let items = self
            .picker_items
            .clone()
            .unwrap_or_else(|| self.catalog.read(cx).cat_choices());
        let picker = cx
            .new(|cx| SelectState::new(SubChoices::new(items), None, window, cx).searchable(true));
        // 011 T1: entity-creation counter for the reuse test.
        #[cfg(test)]
        self.queue_entities_created
            .set(self.queue_entities_created.get() + 1);
        // 3.34: the row's Categorize button mirrors the picker — disabled
        // with no pick, enabled with one — so a confirmed pick re-renders
        // the rows. The subscription lives exactly as long as the picker.
        let sub = cx.subscribe(&picker, |_, _, ev: &SelectEvent<SubChoices>, cx| {
            if matches!(ev, SelectEvent::Confirm(_)) {
                cx.notify();
            }
        });
        self.pickers
            .borrow_mut()
            .insert(merchant.to_string(), picker.clone());
        self.picker_subs
            .borrow_mut()
            .insert(merchant.to_string(), sub);
        picker
    }

    /// 3.19: the picker for one queue row (see [`Self::picker_for_row`]).
    /// 3.91: rows build their picker through `picker_for_row` directly, so
    /// this entry point is the tests' (they drive a pick the way the
    /// popup's `Confirm` would).
    #[cfg(test)]
    pub(super) fn queue_picker(
        &mut self,
        merchant: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SelectState<SubChoices>> {
        self.picker_for_row(merchant, window, cx)
    }

    /// 3.95: the test entry point to [`Self::input_for_row`], mirroring
    /// `queue_picker`.
    #[cfg(test)]
    pub(super) fn queue_input(
        &mut self,
        merchant: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        self.input_for_row(merchant, window, cx)
    }

    /// 3.95: the row's rule-pattern input, built on first use with its
    /// picker (the cells callback builds both). The placeholder is the
    /// merchant — blank means "the merchant name as a substring rule" —
    /// and Enter acts as the row's Categorize button when the row's picker
    /// holds a pick.
    fn input_for_row(
        &self,
        merchant: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let existing = self.inputs.borrow().get(merchant).cloned();
        if let Some(input) = existing {
            return input;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(merchant.to_string()));
        // 011 T1: entity-creation counter for the reuse test.
        #[cfg(test)]
        self.queue_entities_created
            .set(self.queue_entities_created.get() + 1);
        // Enter in the pattern input is the row's Categorize button — but
        // only with a pick, exactly like the disabled button. The
        // subscription lives exactly as long as the input.
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, input, ev: &InputEvent, window, cx| {
                if !matches!(ev, InputEvent::PressEnter { .. }) {
                    return;
                }
                let picked = this
                    .inputs
                    .borrow()
                    .iter()
                    .find(|(_, held)| **held == *input)
                    .and_then(|(merchant, _)| {
                        this.pickers.borrow().get(merchant).map(|picker| {
                            (merchant.clone(), picker.read(cx).selected_value().is_some())
                        })
                    });
                if let Some((merchant, true)) = picked {
                    this.categorize_merchant(merchant, window, cx);
                }
            },
        );
        self.inputs
            .borrow_mut()
            .insert(merchant.to_string(), input.clone());
        self.input_subs
            .borrow_mut()
            .insert(merchant.to_string(), sub);
        input
    }

    /// 3.91: record the lines one `DataList` paint pass builds. H4:
    /// `DataList::on_pass` hands over the exact range — the range
    /// argument the old `v_virtual_list` closure got — so the window is
    /// set, not inferred from the row ids: an exact-page scroll (PageDown
    /// at a viewport height that's a multiple of the 40 px row)
    /// continues the ids with no break, and the old sequence heuristic
    /// let the pass, and the prune window below it, grow unbounded.
    /// `pub(super)` so the tests can drive passes the list would report.
    pub(super) fn note_paint_pass(&self, range: std::ops::Range<usize>) {
        self.painted_lo.set(range.start);
        self.painted_hi.set(range.end);
        #[cfg(test)]
        {
            self.rows_built.set(range.len());
            self.range.set((range.start, range.end));
        }
    }

    /// 3.83: pickers are built with their rows, so they must also go when
    /// their rows stop being built: keep the pickers whose merchant sits in
    /// `[painted_lo - margin, painted_hi + margin]` of the range the list
    /// just drew, plus any picker holding an active selection — a pick made
    /// further up the list is a pending action, and the user may be
    /// mid-interaction with it. A pruned picker rebuilds lazily from the
    /// current category list the next time its row renders. 011 T1: the
    /// prune runs once per frame, from the first real cell after
    /// `on_pass` reported the frame's range (it used to run for every
    /// built row, on the same window). `pub(super)` for the tests that
    /// drive passes directly.
    pub(super) fn prune_visible(&self, cx: &App) {
        if self.pickers.borrow().is_empty() && self.inputs.borrow().is_empty() {
            return;
        }
        let lo = self.painted_lo.get().saturating_sub(QUEUE_PICKER_MARGIN);
        let hi = (self.painted_hi.get() + QUEUE_PICKER_MARGIN).min(self.groups.len());
        let keep: HashSet<&str> = self.groups[lo..hi]
            .iter()
            .map(|g| g.merchant.as_str())
            .collect();
        self.pickers.borrow_mut().retain(|merchant, picker| {
            keep.contains(merchant.as_str()) || picker.read(cx).selected_value().is_some()
        });
        // 3.34: the Categorize-mirror subscriptions retire with pickers.
        self.picker_subs
            .borrow_mut()
            .retain(|merchant, _| self.pickers.borrow().contains_key(merchant.as_str()));
        // 3.95: the row's rule pattern retires with its picker, with one
        // extra survival of its own — typed text a scroll must not eat.
        self.inputs.borrow_mut().retain(|merchant, input| {
            keep.contains(merchant.as_str()) || !input.read(cx).value().trim().is_empty()
        });
        self.regexes
            .borrow_mut()
            .retain(|merchant, _| self.inputs.borrow().contains_key(merchant.as_str()));
        self.input_subs
            .borrow_mut()
            .retain(|merchant, _| self.inputs.borrow().contains_key(merchant.as_str()));
    }

    /// Categorize a whole merchant group: creates the rule the row's
    /// pattern input holds (blank: the merchant-name substring rule) and
    /// re-runs the rules (3.95's `categorize_group`). 017: the write
    /// carries the fresh rule-use counts, so the reload skips its own
    /// `rule_use_stats` pass.
    pub(super) fn categorize_merchant(
        &mut self,
        merchant: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 5.3 review fix: refuse writes while an export/restore is in
        // flight — the group's row ids may name different rows after it.
        if self.writes_blocked.get() {
            return;
        }
        let Some(picker) = self.pickers.borrow().get(&merchant).cloned() else {
            return;
        };
        // 3.59: the grouped items carry the sub-category id as their
        // value, so the pick resolves directly — no positional lookup.
        let Some(category_id) = picker.read(cx).selected_value().copied() else {
            self.error = Some("Choose a category for this merchant first.".into());
            cx.notify();
            return;
        };
        // 3.95: the row's rule pattern — trimmed, and `None` when blank
        // (the placeholder's merchant name then, whatever the switch
        // says). Read once here, like the pick.
        let pattern = self
            .inputs
            .borrow()
            .get(&merchant)
            .map(|input| input.read(cx).value().trim().to_string())
            .filter(|p| !p.is_empty());
        let is_regex = pattern.is_some()
            && self
                .regexes
                .borrow()
                .get(&merchant)
                .copied()
                .unwrap_or(false);
        // 3.84: the paint — the group leaves the queue in the click's
        // frame, the way its rows leave the list on the write's reload.
        // A failed write puts it back at its index (unless a reload has
        // meanwhile brought it back); the row's picker kept its pick
        // through the removal, so a rolled-back row reads as it did.
        let at = self.groups.iter().position(|g| g.merchant == merchant);
        let undo = at.map(|index| (index, self.groups.remove(index)));
        // 011 T2: the group left the list — new generation.
        self.groups_gen += 1;
        let db = self.db.clone();
        let merchant_for_db = merchant.clone();
        // 3.95: the toast names the rule only when the user wrote one —
        // "Categorized BEANERY · rule: BEAN CAFFE".
        let toast = match &pattern {
            Some(p) if p != &merchant => format!("Categorized {merchant} · rule: {p}"),
            _ => format!("Categorized {merchant}"),
        };
        // 3.64: detached — a later action must not cancel this write's
        // continuation and swallow its refresh.
        // 022 T4: the journal label rides back with the action id — the
        // shell names the write in *Edit ▸ Undo <label>*.
        let journal_label = format!("categorize {merchant}");
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db_undoable(&db, journal_label.clone(), move |c| {
                categorize_group_with_use(
                    c,
                    &merchant_for_db,
                    pattern.as_deref(),
                    is_regex,
                    category_id,
                )
            })
            .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok(((_rule_id, rule_use), action)) => {
                        // 022 T3: the toast carries the write's journal id.
                        cx.emit(PageEvent::Toast {
                            message: toast,
                            error: false,
                            undo: Some((action, journal_label.into())),
                        });
                        this.error = None;
                        // 017 AC2/AC4: the counts came off the write, so
                        // the rules section skips the `rule_use_stats`
                        // scan, and only the queue reloads now — the
                        // other sections wait for their page to be shown.
                        cx.emit(PageEvent::Categorized(rule_use));
                    }
                    Err(e) => {
                        if let Some((index, group)) = undo
                            && !this.groups.iter().any(|g| g.merchant == group.merchant)
                        {
                            let at = index.min(this.groups.len());
                            this.groups.insert(at, group);
                            // 011 T2: the rollback put the row back.
                            this.groups_gen += 1;
                        }
                        // 3.95: the refusal ("That rule doesn't match
                        // BEANERY") is about this click, not a page-wide
                        // fault — the error toast, and the row keeps its
                        // pattern text for the next try.
                        this.error = None;
                        cx.emit(PageEvent::Toast {
                            message: e,
                            error: true,
                            undo: None,
                        });
                        // Nothing was written, so there are no counts to
                        // carry: the plain reload as before.
                        cx.emit(PageEvent::Changed(Domains::RULES_TX));
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    // -- Test-only views of the picker maps (3.91: they live behind
    // RefCells now; the long-queue tests read them through here).
    #[cfg(test)]
    pub(super) fn has_picker(&self, merchant: &str) -> bool {
        self.pickers.borrow().contains_key(merchant)
    }

    #[cfg(test)]
    pub(super) fn picker(&self, merchant: &str) -> Option<Entity<SelectState<SubChoices>>> {
        self.pickers.borrow().get(merchant).cloned()
    }

    #[cfg(test)]
    pub(super) fn picker_count(&self) -> usize {
        self.pickers.borrow().len()
    }

    #[cfg(test)]
    pub(super) fn picker_sub_count(&self) -> usize {
        self.picker_subs.borrow().len()
    }

    /// 3.95: the row's pattern input, for the tests that type a pattern
    /// the way the real widget would (`set_value` on the state).
    #[cfg(test)]
    pub(super) fn row_input(&self, merchant: &str) -> Option<Entity<InputState>> {
        self.inputs.borrow().get(merchant).cloned()
    }
}

impl Render for QueuePage {
    /// The To-categorize page (3.16, 3.19, 3.22, 3.34, 3.91): page header
    /// with the counts summary, one bordered panel holding the shared
    /// `DataList` — its heading row over the virtualized merchant rows,
    /// each row with its category picker and Categorize button.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 3.83: focusing the root when the page is shown waits for the end
        // of the frame so its element exists first (as the other pages).
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        // 3.83: a category-list change from `apply` lands here, where the
        // window exists for `set_items`.
        if self.pickers_need_items {
            self.pickers_need_items = false;
            if let Some(items) = self.picker_items.clone() {
                let pickers: Vec<_> = self.pickers.borrow().values().cloned().collect();
                for picker in pickers {
                    picker.update(cx, |s, cx| {
                        // 011 T1: push the same `Rc` into every picker.
                        s.set_items(SubChoices::new(Rc::clone(&items)), window, cx)
                    });
                }
            }
        }
        // 3.59: menu width for the row pickers — the longest grouped
        // label up to 320 px. 014 T1: the row pickers' menu width is
        // cached in the catalog with the grouped items — computing it is
        // the one thing that must happen once per category change, not
        // per frame (011 AC1), and the catalog does exactly that.
        let picker_menu_w = self.catalog.read(cx).cat_menu_width();
        let (muted, danger) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.danger)
        };
        // 3.34: the header summary counts what the list below shows —
        // transactions and merchants, both through `flow::count`. Its
        // debug selector records the exact text so a test can pin it;
        // 3.91: `page_header` builds the row, so the selector rides on
        // it. 011 T2: the counts are an O(N) walk of the groups, so the
        // string is cached against `groups_gen` — a scroll frame reuses
        // it, and only a groups change rebuilds it (AC3).
        if self
            .summary
            .as_ref()
            .is_none_or(|(built, _)| *built != self.groups_gen)
        {
            let text = format!(
                "{} transactions · {} merchants",
                flow::count(self.groups.iter().map(|g| g.count).sum()),
                flow::count(self.groups.len() as i64)
            );
            self.summary = Some((self.groups_gen, text));
        }
        let summary = self
            .summary
            .as_ref()
            .map(|(_, text)| text.clone())
            .unwrap_or_default();
        let header = page_header(cx, "To categorize", summary.clone(), Vec::new())
            .debug_selector(move || format!("queue:summary:{summary}"));
        // 3.34: one bordered panel (D7: bordered, never filled) fills the
        // rest of the page and holds the list; the empty state is centered
        // inside it.
        let panel = panel(cx, false).debug_selector(|| "queue:panel".to_string());
        let body: AnyElement = if self.groups.is_empty() {
            panel
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(muted)
                        .child("Nothing waiting — every transaction has a category."),
                )
                .into_any_element()
        } else {
            // 3.91: the shared `DataList` (ui-conventions *Lists*, *To
            // categorize*): its 32 px heading row labels every column —
            // the category picker included, its placeholder alone is not a
            // label — and, unlike the hand-built row this replaces, the
            // headings share the rows' column widths by construction, so
            // every heading sits over its column and the invisible
            // spacer-button hack is gone. Merchant is the one flex column,
            // so the whole row fits the minimum window (3.22).
            // 011 T2: the items and their size table come from the page's
            // cache — rebuilt only when the groups generation changes, so
            // a scroll frame shares both `Rc`s instead of rebuilding the
            // whole Vec (AC3).
            let (items, sizes) = self.items_cache.get_or_build(self.groups_gen, || {
                self.groups
                    .iter()
                    .enumerate()
                    .map(|(id, g)| DataItem::Row {
                        id,
                        selected: false,
                        selector: format!("queue:row:{}", g.merchant),
                    })
                    .collect()
            });
            let columns = vec![
                DataCol::new("Merchant", Col::Flex, ColAlign::Left),
                DataCol::new("Total", Col::Fixed(QUEUE_TOTAL_W), ColAlign::Right),
                DataCol::new("Category", Col::Fixed(QUEUE_PICKER_W), ColAlign::Left),
                // 006 T1: the Categorize icon column is untitled — an
                // icon-only action names itself on hover (ui-conventions
                // *Interaction*).
                DataCol::new("", Col::Fixed(QUEUE_CATEGORIZE_W), ColAlign::Left),
            ];
            panel
                .child(
                    DataList::new(cx.entity(), columns, items)
                        // 011 T2: the cached size table rides along with
                        // the cached items.
                        .sizes(sizes)
                        // H4: the prune window is the exact pass range,
                        // so an exact-page scroll moves it instead of
                        // growing it (see [`Self::note_paint_pass`]).
                        // 011 T1: `on_pass` also flags the frame for the
                        // once-per-frame prune below.
                        .on_pass(move |this, range| {
                            this.note_paint_pass(range);
                            this.prune_due.set(true);
                        })
                        // 3.19: the cells callback runs during layout for
                        // the visible slice only, so a queue of thousands
                        // builds (and picks) only what can be on screen;
                        // 011 T1: the prune still runs here, but only in
                        // the first real cell of a reported pass — once
                        // per frame, not once per row.
                        .cells(move |this, item, measuring, window, cx| {
                            let DataItem::Row { id, .. } = item else {
                                return Vec::new();
                            };
                            let g = &this.groups[*id];
                            let merchant = g.merchant.clone();
                            // 3.105: the list's per-frame measure call
                            // (row 0, before the visible pass) must not
                            // create entities or prune: creating a picker
                            // for row 0 and pruning with that window
                            // dropped every un-picked picker below the
                            // viewport and rebuilt the visible rows' as
                            // new entities each frame — the menu never
                            // opened and a pick never landed. While
                            // measuring, take the row's entities from the
                            // maps as they stand; a not-yet-built row
                            // paints an empty cell (its column is a fixed
                            // width, so the measured row is unchanged).
                            let picker = if measuring {
                                this.pickers.borrow().get(&merchant).cloned()
                            } else {
                                Some(this.picker_for_row(&merchant, window, cx))
                            };
                            // 3.95: the row's rule pattern, built lazily
                            // with the picker (and pruned with it below).
                            // 006 T2: it paints in the Edit rule popover
                            // now, but it is still built here — the
                            // popover's content borrows the entity.
                            if !measuring {
                                this.input_for_row(&merchant, window, cx);
                            }
                            // 011 T1: the prune runs once per frame — the
                            // first real cell of the pass `on_pass` just
                            // reported does it, not every row. Never on
                            // the measuring call (see 3.105 above).
                            if !measuring && this.prune_due.take() {
                                this.prune_visible(cx);
                            }
                            // 3.34: `list_hover`, dividers and the 40 px
                            // `text_sm` row come from the list; the cells
                            // are the page's own elements so every test
                            // selector survives the move.
                            //
                            // 3.22: Merchant is the flex column; a name
                            // too long for the leftover space truncates,
                            // and the tooltip still shows the full one.
                            // 3.34: normal weight `foreground` — the row's
                            // action is what stands out, not its label.
                            // 006 T1: the Transactions and Dates columns
                            // folded in — the count rides behind the name
                            // as muted ` · N` (its `queue:txns-text:`
                            // selector kept), and the tooltip grows the
                            // count and `flow::date_range` line the Dates
                            // column used to paint.
                            let n = g.count;
                            let merchant_cell = div()
                                .id(SharedString::from(format!("queue-merchant-{merchant}")))
                                .w_full()
                                .min_w_0()
                                .overflow_hidden()
                                .debug_selector({
                                    let m = merchant.clone();
                                    move || format!("queue:merchant-col:{m}")
                                })
                                .tooltip({
                                    let full = merchant.clone();
                                    let (first, last) = (g.first_date.clone(), g.last_date.clone());
                                    move |window, cx| {
                                        let tip = full.clone();
                                        // Line 2 is the count and date
                                        // range; its debug selector
                                        // records the exact text so a
                                        // test can pin it (the sidebar
                                        // path-tooltip pattern).
                                        let detail = format!(
                                            "{} transactions · {}",
                                            flow::count(n),
                                            flow::date_range(&first, &last)
                                        );
                                        Tooltip::element(move |_, _| {
                                            let sel =
                                                format!("queue:merchant-tooltip:{}", tip.clone());
                                            let detail_sel = format!(
                                                "queue:merchant-tooltip-detail:{}:{}",
                                                tip.clone(),
                                                detail.clone()
                                            );
                                            div()
                                                .debug_selector(move || sel.clone())
                                                .child(tip.clone())
                                                .child(
                                                    div()
                                                        .text_color(muted)
                                                        .debug_selector(move || detail_sel.clone())
                                                        .child(detail.clone()),
                                                )
                                        })
                                        .build(window, cx)
                                    }
                                })
                                .child(
                                    h_flex()
                                        .items_center()
                                        .min_w_0()
                                        // Only the name ellipsizes…
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .child(merchant.clone()),
                                        )
                                        // …the muted count never does.
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_color(muted)
                                                .debug_selector({
                                                    let m = merchant.clone();
                                                    move || {
                                                        format!(
                                                            "queue:txns-text:{m}:{}",
                                                            flow::count(n)
                                                        )
                                                    }
                                                })
                                                .child(format!(" · {}", flow::count(n))),
                                        ),
                                );
                            let total_cell = div()
                                .w_full()
                                .debug_selector({
                                    let m = merchant.clone();
                                    move || format!("queue:total-col:{m}")
                                })
                                .child(flow::money(g.total_cents));
                            let picker_cell = div()
                                .w_full()
                                .debug_selector({
                                    let m = merchant.clone();
                                    move || format!("queue:picker-col:{m}")
                                })
                                .child(match &picker {
                                    Some(picker) => Select::new(picker)
                                        .menu_width(picker_menu_w)
                                        .placeholder("Category…")
                                        .into_any_element(),
                                    None => div().into_any_element(),
                                });
                            // 3.34: quiet and disabled until the row's
                            // picker holds a category. 006 T1: an
                            // icon-only row action (`row_action_button`,
                            // ui-conventions *Interaction*: icon-only
                            // actions explain themselves on hover) — the
                            // 32 px column has no room for a label, and
                            // the "Categorize" tooltip names it. Row-level
                            // buttons are never primary (D12), so only
                            // rows ready to apply are clickable. The debug
                            // selector records the state for tests.
                            let picked = picker
                                .as_ref()
                                .is_some_and(|picker| picker.read(cx).selected_value().is_some());
                            let categorize_cell = div()
                                .w_full()
                                .debug_selector({
                                    let m = merchant.clone();
                                    move || format!("queue:categorize-col:{m}")
                                })
                                .child({
                                    let m = merchant.clone();
                                    row_action_button(
                                        format!("categorize-{merchant}"),
                                        IconName::Check,
                                        "Categorize",
                                    )
                                    .disabled(!picked)
                                    .debug_selector(move || {
                                        format!(
                                            "queue:categorize-state:{m}:{}",
                                            if picked { "enabled" } else { "disabled" }
                                        )
                                    })
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.categorize_merchant(merchant.clone(), window, cx);
                                        },
                                    ))
                                });
                            vec![
                                ListCell::from(merchant_cell.into_any_element()),
                                ListCell::from(total_cell.into_any_element()),
                                ListCell::from(picker_cell.into_any_element()),
                                ListCell::from(categorize_cell.into_any_element()),
                            ]
                        })
                        // 006 T2: the row's Edit rule popover — a pencil
                        // row action in the list's reserved, hover-revealed
                        // actions column (the Rules page's row-action
                        // pattern). See [`rule_popover`].
                        .actions(QUEUE_RULE_ACTION_W, move |this, item, _window, cx| {
                            let DataItem::Row { id, .. } = item else {
                                return Vec::new();
                            };
                            let merchant = this.groups[*id].merchant.clone();
                            vec![rule_popover(cx.entity(), *id, merchant).into_any_element()]
                        })
                        .heading_selectors("queue")
                        // 3.21: page-owned handle (see the tree).
                        .scroll(self.scroll.clone())
                        .selector("queue:list"),
                )
                .into_any_element()
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .gap_3()
            // 3.83: the page's own key context, so Escape is *this* page's
            // Cancel (`ui::init` binds it per context); the root takes
            // focus when the page is shown.
            .track_focus(&self.focus)
            .key_context("Queue")
            .on_action(cx.listener(|this, _: &Cancel, _, cx| {
                // Escape unwinds one level per press (3.80,
                // *Interaction*): the error banner first; with nothing
                // left it propagates to the window-level bindings.
                if this.error.take().is_some() {
                    cx.notify();
                    return;
                }
                cx.propagate();
            }))
            .child(header)
            .children(self.error.clone().map(|e| {
                div()
                    .text_sm()
                    .text_color(danger)
                    .debug_selector({
                        let e = e.clone();
                        move || format!("queue:error:{e}")
                    })
                    .child(e)
            }))
            .child(body)
            .into_any_element()
    }
}

/// 006 T2: the queue row's Edit rule popover. Its trigger is a pencil
/// `row_action_button` (hover-revealed in the `DataList`'s reserved
/// actions column, the Rules page's row-action pattern); the content
/// holds the row's pattern input and the regex `Switch` — the same
/// per-row entities and state the old Rule cell used, so the pick, the
/// Enter-in-input subscription and the no-match refusal are unchanged.
/// The content *borrows* the input entity (built in `cells` with the
/// picker, 3.105: no entity creation in a content closure) and writes
/// the regex flag through the page entity — the content closure has no
/// `Context<QueuePage>` of its own.
fn rule_popover(page: Entity<QueuePage>, id: usize, merchant: String) -> Popover {
    let trigger_merchant = merchant.clone();
    Popover::new(("queue-rule", id))
        .anchor(Anchor::TopRight)
        .trigger(
            row_action_button(
                format!("queue-rule-btn-{id}"),
                IconName::Pencil,
                "Edit rule",
            )
            .debug_selector(move || format!("queue:rule-btn:{trigger_merchant}")),
        )
        .content(move |_, _, cx| {
            let input = page.read(cx).inputs.borrow().get(&merchant).cloned();
            let is_regex = page
                .read(cx)
                .regexes
                .borrow()
                .get(&merchant)
                .copied()
                .unwrap_or(false);
            v_flex()
                .gap_2()
                // The popover's own width: room for the pattern input
                // and the Regex switch (ui-conventions *To categorize*).
                .w(px(260.))
                .child(
                    div()
                        .debug_selector({
                            let m = merchant.clone();
                            move || format!("queue:rule-input:{m}")
                        })
                        .child(match &input {
                            Some(input) => Input::new(input)
                                .aria_label("Rule pattern")
                                .into_any_element(),
                            None => div().into_any_element(),
                        }),
                )
                .child(
                    // The Switch widget carries no selector (see
                    // `control_slot`), so the probe div holds it.
                    div()
                        .debug_selector({
                            let m = merchant.clone();
                            move || format!("queue:regex-switch:{m}")
                        })
                        .child(
                            Switch::new(format!("queue-regex-{merchant}"))
                                .accessibility_label("Regex")
                                .tooltip("Regex")
                                .checked(is_regex)
                                .on_click({
                                    let page = page.clone();
                                    let m = merchant.clone();
                                    move |on: &bool, _window, cx| {
                                        page.update(cx, |this, cx| {
                                            this.regexes.borrow_mut().insert(m.clone(), *on);
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                )
        })
}
