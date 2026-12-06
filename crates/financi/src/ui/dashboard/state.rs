//! The dashboard's shared state entity (3.97): the filter, the loaded
//! rows, chart and summary data and the caches the panels paint from,
//! plus the page's one load job and the `PageEntity` lifecycle
//! (3.56, 3.65, 3.78, 3.82). The thin view entity lives in [`entity`];
//! the panels (`ui/dashboard/panels/…`) and the page subscribe to the
//! change events emitted here instead of sharing one repaint.

use super::panels::DashboardPanels;
use super::panels::chart::ChartBarsCache;
use super::panels::stacked::StackedColsCache;
use super::*;
use crate::ui::page::{PageEntity, PageEvent, watch_catalog};
use gpui_kit::base::dock::DockArea;

/// Which parts of [`DashboardState`] changed (3.97): a bitset the
/// panels filter their subscriptions with, mirroring
/// [`crate::ui::catalog::Domains`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct DashboardChanges(u8);

impl DashboardChanges {
    /// The newest load's answers: rows, chart rows, summary and the
    /// 3.85 caches derived from them.
    pub(in crate::ui) const DATA: Self = Self(1 << 0);
    /// The filter controls: date range, accounts, search, the toggles
    /// and the table sort.
    pub(in crate::ui) const FILTER: Self = Self(1 << 1);
    /// The legend, summary-cell, month and drill-down selections.
    pub(in crate::ui) const SELECTION: Self = Self(1 << 2);
    /// The measured mirrors the bounds probes feed (3.86): plot and
    /// panel widths and the scroller height.
    pub(in crate::ui) const MEASURED: Self = Self(1 << 3);

    /// Union of two sets, const-callable so a subscription mask can be
    /// a `const` (the [`Domains::union`] idiom).
    pub(in crate::ui) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Does a subscription to `self` care about `changes`?
    pub(in crate::ui) fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// What changed in [`DashboardState`] (3.97): emitted in place of the
/// page-wide `cx.notify()` the single-entity page used, so each panel
/// re-renders only when the state it reads changes.
pub(in crate::ui) struct DashboardEvent(pub DashboardChanges);

impl EventEmitter<DashboardEvent> for DashboardState {}
impl EventEmitter<PageEvent> for DashboardState {}

/// The Dashboard page's shared state (3.82, its own entity since
/// 3.97): the filter, the chart and summary panels' data, the
/// date-range pickers and the transaction table all live here, and
/// this entity drives its one load job (3.56) from the `Catalog`
/// events it watches (see [`crate::ui::page`]). The panels read it,
/// subscribe to it and write selections back through it; like the
/// other extracted pages it refreshes itself, and hears nothing from
/// `Shell` except through visibility calls; it keeps the two mirrors
/// the row menus need and the test idle counters through the same weak
/// handle back the Categories page uses (see `CategoriesPage`'s doc).
pub(crate) struct DashboardState {
    pub(super) db: DbWorker,
    /// The shared data model (3.78); `apply` reads the account list off
    /// its snapshot, never a query of its own.
    pub(in crate::ui) catalog: Entity<Catalog>,
    /// 5.3 review fix: shared with the shell — while an export or restore
    /// is in flight every write here is refused.
    pub(super) writes_blocked: Rc<Cell<bool>>,
    pub(in crate::ui) focus: FocusHandle,
    visible: bool,
    dirty: bool,
    pub(super) focus_pending: bool,
    /// The `Catalog` subscription (3.82); lives as long as the page.
    _catalog: Subscription,
    /// Back-pointer for the few things that are not this page's: the
    /// restore link (the Imports page owns the flow), *Unpair* (the
    /// Transfers page's), the rule-row mirrors the table delegate is
    /// filled from, and the test idle counters the load job shares with
    /// the shell's reloads.
    pub(super) shell: WeakEntity<Shell>,
    /// The Rules page entity: *Show rule* forwards there, and Esc
    /// cancels an open rule editor before clearing a selection (3.80).
    pub(super) rules_page: Entity<RulesPage>,
    /// 3.56: the dispatch generation of the newest load this page
    /// started. A result whose dispatch is older than this was overtaken
    /// — the newer load's result replaces it, so the stale one is
    /// dropped whole.
    pub(super) load_gen: u64,
    /// 3.55 paging: rows currently loaded in the table (the loaded pages).
    /// Mirrors the delegate's row count — read here instead of through
    /// the table entity because the component calls `load_more` from
    /// inside its own update, where reading it back would re-enter.
    pub(in crate::ui) loaded_rows: usize,
    /// 3.55 paging: an append job is in flight. The component keeps
    /// calling `load_more` every frame the user stays near the bottom,
    /// so dispatches are guarded by this.
    pub(in crate::ui) loading_more: bool,
    /// 3.55 paging: counts append dispatches. A full load replaces the
    /// rows whole, so appends older than the newest dispatch are
    /// discarded when they arrive.
    pub(in crate::ui) load_more_gen: u64,
    // -- Page state (3.74).
    /// 3.56: the whole filter state, one comparable value (see
    /// [`DashboardFilter`]).
    pub(in crate::ui) filter: DashboardFilter,
    /// The write-behind task for `ui.include_transfers`.
    pub(in crate::ui) include_transfers_task: Option<Task<()>>,
    /// 3.65: true until the first dashboard load has loaded the saved
    /// settings (`ui.date_range`, `ui.include_transfers`) inside its own
    /// query; the first load consumes it, so later ones skip the reads.
    pub(in crate::ui) startup_settings: bool,
    /// A persisted control (the date range or the transfers toggle) moved
    /// since launch. The 3.65 "their change wins" rule needs this in 3.82:
    /// a scripted change (the tests set a preset right after opening) can
    /// land *before* the launch load is even dispatched, so the generation
    /// guard alone would let the launch settings overwrite it.
    pub(super) filter_touched: bool,
    /// The search box.
    pub(in crate::ui) search_input: Entity<InputState>,
    /// 3.56: the pending debounced search. Each keystroke replaces it, so
    /// a burst of typing runs one query after the last key; Enter and the
    /// other controls apply at once (dropping this).
    pub(in crate::ui) search_task: Option<Task<()>>,
    /// The rows behind the chart and legend (top level or the drilled-in
    /// parent's children).
    pub(in crate::ui) chart_rows: Vec<CategorySpend>,
    /// The summary panel and the parents whose child rows are expanded.
    pub(in crate::ui) summary: MonthlySummary,
    /// 024 T4: the "vs last year" option's other half — the same summary
    /// over the range twelve months back, `Some` only while the option is
    /// on. The grid's Δ column is `summary` minus this, row by row.
    pub(in crate::ui) prior_summary: Option<MonthlySummary>,
    /// 025 T2: every tag in use with its count and amount — the Tags
    /// popover's list, loaded on the launch trip and refreshed while
    /// "Show tag totals" is on. See [`DashboardData::tags`].
    pub(in crate::ui) tag_totals: Vec<TagTotal>,
    /// 026 T2: the next three months projected by
    /// [`financi_db::forecast::forecast`] at the pinned
    /// [`today`](Self::today) — the Forecast panel's data, carried by
    /// every load (the projection ignores the filters).
    pub(in crate::ui) forecast: Vec<financi_db::ForecastMonth>,
    /// 025 AC2: the open row editor — `(row id, which editor, its
    /// input)`, `None` while none is open. Owned by the page; the render
    /// mounts it as a bordered form over the dock, and the input's Enter
    /// writes through the actions (note: save-and-close; tags: add and
    /// stay).
    pub(in crate::ui) row_editor: Option<(i64, RowEditorKind, Entity<InputState>)>,
    /// The open editor input's subscription (Enter, and Change for the
    /// tag suggestions); replaced with each editor, dropped on close.
    pub(in crate::ui) _row_editor_sub: Option<Subscription>,
    /// 3.85: the cached `summary_rows()` the grid renders from — built
    /// once per summary load, parent toggle or category change, not per
    /// frame.
    pub(in crate::ui) summary_views: Rc<Vec<SummaryRowView>>,
    pub(in crate::ui) summary_views_dirty: bool,
    /// 3.85 test hook: how many times the cached views were (re)built.
    #[cfg(test)]
    pub(in crate::ui) summary_views_built: std::cell::Cell<usize>,
    pub(in crate::ui) expanded_parents: HashSet<i64>,
    /// One horizontal scroll handle for the whole month strip of the
    /// dashboard summary (3.30): the header's month row and every row's
    /// month cells track it, so they scroll together, while the name
    /// column and the `Total` column stay pinned.
    pub(in crate::ui) summary_scroll: ScrollHandle,
    /// 3.102: the month zone's measured viewport width — the shared
    /// handle's viewport bounds, reported by the summary panel's probe
    /// after each frame. The horizontal column window is built from it
    /// (0 until the first measurement).
    pub(in crate::ui) summary_viewport_w: f32,
    /// 009 T2: the row scroller's measured viewport height — the
    /// `summary_rows_scroll` handle's viewport bounds, reported by the
    /// summary panel's probe after each frame. The vertical row window is
    /// built from it (0 until the first measurement).
    pub(in crate::ui) summary_viewport_h: f32,
    /// 3.93: the cached [`monthly_stacks`](crate::ui::dashboard::panels::stacked::monthly_stacks)
    /// for the stacked bar chart — rebuilt when the summary or the chart's
    /// drill changes, not per frame (the 3.85 pattern).
    pub(in crate::ui) stacks: Rc<Vec<MonthStack>>,
    pub(in crate::ui) stacks_dirty: bool,
    /// The drill level the cache was built for; a change rebuilds.
    pub(in crate::ui) stacks_drill: Option<i64>,
    /// 3.93: one horizontal scroll handle for the stacked bars' month
    /// strip, parked at the latest month when the range changes (the
    /// summary strip's 3.30 behaviour).
    pub(in crate::ui) stacks_scroll: ScrollHandle,
    /// 3.93: the stacked chart's measured plot viewport width, used only
    /// to thin the month labels (see [`Self::set_stacks_plot_width`]).
    pub(in crate::ui) stacks_plot_w: f32,
    /// 010: bumped by every [`Self::changed`] but a pure measurement —
    /// the generation the chart's and the stacked bars' caches of their
    /// derived paint data key on, so a panel repaint that moved nothing
    /// (another panel's probe, say) reads the cache instead of rebuilding
    /// rows, slices and columns per frame (the 3.85 cache pattern).
    pub(in crate::ui) bars_gen: u64,
    /// 010: bumped when the stacked bars' own measured input moves (the
    /// plot width; the label metrics are fixed at construction). Part of
    /// the stacked columns' cache key, alongside [`Self::bars_gen`].
    pub(in crate::ui) stacked_measure_gen: u64,
    /// 010: the chart panel's cached legend rows and donut slices, keyed
    /// on [`Self::bars_gen`] and the theme colours they bake in (see
    /// [`DashboardState::chart_bars_cached`]).
    pub(in crate::ui::dashboard) chart_bars: Option<ChartBarsCache>,
    /// 010: the stacked panel's cached shaped months and painted columns
    /// (see [`DashboardState::stacked_cols_cached`]).
    pub(in crate::ui::dashboard) stacked_cols: Option<StackedColsCache>,
    /// 010 test hooks: how many times each bar cache missed and rebuilt.
    #[cfg(test)]
    pub(in crate::ui) chart_bars_built: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(in crate::ui) stacked_cols_built: std::cell::Cell<usize>,
    /// 3.100: the summary panel's own vertical scroller (it replaces the
    /// old page scroller — the dock panels scroll inside themselves).
    /// `set_visible` resets it to the top on page entry.
    pub(in crate::ui) summary_rows_scroll: ScrollHandle,
    /// 3.26: the Accounts filter popover's list scroller — the list is
    /// capped in height so many accounts can't push the popover past the
    /// window, and this handle drives its always-visible scrollbar.
    pub(in crate::ui) accounts_filter_scroll: ScrollHandle,
    /// 3.100: the panel dock entity — created on the first dashboard
    /// paint (building it needs a window) and holding the 2×2 layout;
    /// 3.101 dumps and loads the user's arrangement through it.
    pub(in crate::ui) dock: Option<Entity<DockArea>>,
    /// 3.100: the dock's subscriptions (the min-size clamp); live as
    /// long as the dock.
    pub(in crate::ui) _dock_subs: Vec<Subscription>,
    /// 3.101: the four panel entities, stashed when the dock is built so
    /// a layout reset can rebuild the default 2×2 without the page
    /// entity (cheap `Entity` clones).
    pub(in crate::ui::dashboard) dock_panels: Option<DashboardPanels>,
    /// 3.102: the row stack's scroller — the body below the filter row
    /// scrolls vertically, and this handle drives its always-on
    /// scrollbar (ui-conventions, *Scrolling and overflow*).
    pub(in crate::ui) dock_scroll: ScrollHandle,
    /// 3.102: one height per row of the stack — the scroll content is
    /// their sum, so a divider drag grows the page instead of the next
    /// row. Empty = the default: rows flex to equal halves of the
    /// viewport.
    pub(in crate::ui) dock_row_heights: Vec<Pixels>,
    /// 3.101: the pending debounced dock-layout save — every
    /// `DockEvent::LayoutChanged` replaces it, so a drag writes once,
    /// 500 ms after the last event (the 3.56 search-debounce pattern).
    pub(in crate::ui) layout_save_task: Option<Task<()>>,
    /// 3.101: true once the stored-layout read has resolved. Gates the
    /// saves so the dock's own start-up edits — `set_center(default)`
    /// and a restore's own `load` — never write over the stored layout.
    pub(in crate::ui) layout_ready: bool,
    /// 3.101: bumped by a reset; a restore read still in flight is then
    /// stale (the reset wins), and a reset applied before the read even
    /// started is not overwritten by it.
    pub(in crate::ui) layout_restore_gen: u64,
    /// The [`ViewFilter`] the newest applied load ran with — the record
    /// of what produced the rows on screen (3.56). The pickers and the
    /// checkbox handlers keep it mirrored so it can be read directly.
    pub(in crate::ui) view_filter: ViewFilter,
    /// The date-range picker entities.
    pub(in crate::ui) date_preset_select: Entity<SelectState<Names>>,
    pub(in crate::ui) date_from_picker: Entity<DatePickerState>,
    pub(in crate::ui) date_to_picker: Entity<DatePickerState>,
    pub(in crate::ui) date_range_task: Option<Task<()>>,
    pub(in crate::ui) table: Entity<TableState<TxTable>>,
    pub(in crate::ui) row_count: usize,
    /// The transaction a manual category edit just made, `(transaction_id,
    /// category_id)`, whose row now offers to extend that choice to every
    /// matching row (2.6's rule offer, surfaced from the 2.9 menu).
    pub(in crate::ui) rule_offer: Option<(i64, i64)>,
    /// 3.64: the last manual category choice issued, `(transaction_id,
    /// category_id)`. The detached `change_row_category` offers its rule
    /// only while its own choice is the newest one on that row — the
    /// table's rows are a refresh behind, so they cannot answer that.
    pub(super) last_category_choice: Option<(i64, i64)>,
    /// The account list from the `Catalog` snapshot (3.82): the filter
    /// checkboxes and their labels, and what a load is resolved against.
    pub(in crate::ui) accounts: Vec<Account>,
    /// The category tree from the `Catalog` snapshot (3.82): the chart
    /// colors and the drill-down's parent lookup, like the shell mirror
    /// before the extraction.
    pub(in crate::ui) categories: Vec<CategoryNode>,
    /// The sidebar's visible-row total from the snapshot (3.82): the
    /// "empty database" signal for the empty state, like the shell mirror
    /// before the extraction.
    pub(in crate::ui) total_visible: i64,
    /// 3.75 idle markers shared with the shell: the page takes part in the
    /// same counting so `wait_idle` covers its loads too, and so the
    /// restore test can prove work happened between two points. Cells
    /// because `apply` runs while the shell is being borrowed, and a
    /// re-entrant `shell.update` there would panic.
    pub(super) refresh_started: Rc<Cell<u64>>,
    pub(super) refresh_applied: Rc<Cell<u64>>,
    /// 3.86: the chart's plot-area width in px, measured by the
    /// `chart:plot-area` bounds probe (0. until the first frame paints
    /// it). The donut's layout reads this, never window-width arithmetic.
    pub(in crate::ui) plot_w: f32,
    /// 3.99: the chart's content area height in px, measured by the same
    /// probe as [`Self::plot_w`] (0. until the first frame paints it). The
    /// donut's layout — side-by-side or stacked, and its size — reads
    /// this, never window-height arithmetic.
    pub(in crate::ui) plot_h: f32,
    /// 3.86: one 10 px chart label's advance width, measured once against
    /// the real text system at construction — the old `CHART_CHAR_PX`
    /// guess lives on only as the seed of that measurement's docs. The
    /// label-plan math converts px budgets to character counts with this.
    pub(in crate::ui) chart_char_px: f32,
    /// 3.98: one `text_xs` line's measured height (ascent + descent,
    /// the same `shape_line` metrics as [`Self::chart_char_px`], taken
    /// once at construction). The stacked chart's month-label row and
    /// the axis inset below the bars derive from it.
    pub(in crate::ui) chart_label_h: f32,
    /// 3.86: the transactions panel's (`panel:table`) measured width in px
    /// (0. until the first frame paints it). The flex column plan is
    /// derived from it through [`Self::set_table_width`].
    pub(in crate::ui) tx_panel_w: f32,
    /// 3.82: `set_date_range` marks the pickers; `render` re-syncs them
    /// (a load landing has no window, see [`Self::sync_date_widgets`]).
    pub(super) date_widgets_stale: bool,
    /// The pickers and inputs above subscribe here.
    _subs: Vec<Subscription>,
}

impl DashboardState {
    /// One thing changed (3.97): report it to the panels and the page
    /// as a [`DashboardEvent`]. Call from handlers and deferred probe
    /// reports, never from a render pass — the emit would re-enter the
    /// frame mid-paint through the subscribers.
    pub(in crate::ui) fn changed(&mut self, changes: DashboardChanges, cx: &mut Context<Self>) {
        // 010: every bit but a pure measurement moves data or selection
        // that the chart's and the stacked bars' derived paint data bake
        // in — bump the generation so both caches miss on the next paint.
        if changes.intersects(
            DashboardChanges::DATA
                .union(DashboardChanges::FILTER)
                .union(DashboardChanges::SELECTION),
        ) {
            self.bars_gen += 1;
        }
        cx.emit(DashboardEvent(changes));
        cx.notify();
    }
    /// 010 test hook: how many times the table and the chart panel
    /// entities have rendered — the counters behind the narrowed
    /// subscriptions (see the `dock` tests).
    #[cfg(test)]
    pub(in crate::ui) fn panel_renders(&self, cx: &App) -> (usize, usize) {
        let panels = self
            .dock_panels
            .as_ref()
            .expect("the dock is up once the page has painted");
        (
            panels.table.read(cx).renders(),
            panels.chart.read(cx).renders(),
        )
    }
}

impl DashboardState {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui) fn new(
        db: DbWorker,
        writes_blocked: Rc<Cell<bool>>,
        catalog: &Entity<Catalog>,
        rules_page: Entity<RulesPage>,
        shell: WeakEntity<Shell>,
        refresh_started: Rc<Cell<u64>>,
        refresh_applied: Rc<Cell<u64>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // 3.76: the table's callbacks capture the page *weakly* — the
        // table is a child entity, and a strong handle here would form a
        // reference cycle that keeps every page alive for the whole app.
        let on_set_category = {
            let shell = cx.weak_entity();
            Rc::new(
                move |txn: i64, category: i64, window: &mut Window, cx: &mut App| {
                    let _ = shell.update(cx, |this, cx| {
                        this.change_row_category(txn, category, window, cx);
                    });
                },
            ) as Rc<dyn Fn(i64, i64, &mut Window, &mut App)>
        };
        let on_set_hidden = {
            let shell = cx.weak_entity();
            Rc::new(
                move |txn: i64, hidden: bool, window: &mut Window, cx: &mut App| {
                    let _ = shell.update(cx, |this, cx| {
                        this.set_row_hidden(txn, hidden, window, cx);
                    });
                },
            ) as Rc<dyn Fn(i64, bool, &mut Window, &mut App)>
        };
        let on_apply_rule = {
            let shell = cx.weak_entity();
            Rc::new(move |txn: i64, window: &mut Window, cx: &mut App| {
                let _ = shell.update(cx, |this, cx| this.apply_row_rule(txn, window, cx));
            }) as Rc<dyn Fn(i64, &mut Window, &mut App)>
        };
        let on_sort = {
            let shell = cx.weak_entity();
            Rc::new(move |sort: TxSort, window: &mut Window, cx: &mut App| {
                let _ = shell.update(cx, |this, cx| this.set_tx_sort(sort, window, cx));
            }) as Rc<dyn Fn(TxSort, &mut Window, &mut App)>
        };
        let on_unpair = {
            let shell = cx.weak_entity();
            Rc::new(move |txn: i64, window: &mut Window, cx: &mut App| {
                let _ = shell.update(cx, |this, cx| this.unpair_row(txn, window, cx));
            }) as UnpairFn
        };
        let on_show_rule = {
            let shell = cx.weak_entity();
            Rc::new(move |rule: i64, window: &mut Window, cx: &mut App| {
                let _ = shell.update(cx, |this, cx| this.show_rule(rule, window, cx));
            }) as ShowRuleFn
        };
        let on_row_editor = {
            let shell = cx.weak_entity();
            Rc::new(
                move |txn: i64, kind: RowEditorKind, window: &mut Window, cx: &mut App| {
                    let _ = shell.update(cx, |this, cx| {
                        this.open_row_editor(txn, kind, window, cx);
                    });
                },
            ) as RowEditorFn
        };
        // 3.86: one 10 px chart label's advance width, measured against
        // the real text system instead of the old `CHART_CHAR_PX` guess.
        // Ten `M`s — the widest common capital — so the per-character
        // average is a safe upper bound for band labels.
        let chart_char_px =
            gpui_kit::base::plot::label::measure_text_width(&"MMMMMMMMMM".into(), px(10.), window)
                / 10.;
        // 3.55: the table asks for the next page when the user scrolls
        // near its bottom; the page owns the job.
        let on_load_more = {
            let page = cx.weak_entity();
            Rc::new(move |_: &mut Window, cx: &mut App| {
                let _ = page.update(cx, |this, cx| this.load_more(cx));
            }) as LoadMoreFn
        };
        // 3.98: the month-label row's height, measured from the real
        // font — never a literal (the stacked panel and its axis inset
        // both derive from it).
        let chart_label_h = crate::ui::widgets::text_xs_line_h(window);
        let table = cx.new(|cx| {
            TableState::new(
                TxTable {
                    rows: Vec::new(),
                    cells: Vec::new(),
                    total_rows: 0,
                    on_load_more: Some(on_load_more),
                    loading_more: false,
                    #[cfg(test)]
                    load_more_spawns: std::cell::Cell::new(0),
                    #[cfg(test)]
                    cells_built: std::cell::Cell::new(0),
                    child_choices: Vec::new(),
                    rule_offer: None,
                    rules: Rc::new(CompiledRules::new(&[])),
                    card_payment_category: None,
                    sort: TxSort::default(),
                    on_set_category,
                    on_set_hidden,
                    on_apply_rule,
                    on_unpair,
                    on_show_rule,
                    on_row_editor,
                    on_sort,
                    // 3.86: start collapsed; the `panel:table` bounds
                    // probe feeds the real width through `set_table_width`
                    // on the first frame.
                    flex_widths: tx_flex_widths(0.),
                },
                window,
                cx,
            )
        });
        // -- Dashboard date range (3.2). The picker starts on the default
        // (Last 3 months); the saved setting is restored from the database
        // below and shown once it arrives.
        let date_preset_select = cx.new(|cx| {
            SelectState::new(
                DatePreset::ALL.iter().map(|p| p.label().into()).collect(),
                Some(gpui_kit::component::IndexPath::new(
                    DatePreset::ALL
                        .iter()
                        .position(|p| *p == DateRange::default().preset())
                        .unwrap_or(0),
                )),
                window,
                cx,
            )
        });
        let date_from_picker =
            cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d"));
        let date_to_picker = cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d"));
        let date_preset_sub = cx.subscribe_in(
            &date_preset_select,
            window,
            |this, _, ev: &SelectEvent<Names>, window, cx| {
                let SelectEvent::Confirm(choice) = ev;
                if let Some(preset) = choice
                    .as_ref()
                    .and_then(|label| DatePreset::ALL.iter().find(|p| label.as_str() == p.label()))
                    .copied()
                {
                    this.change_date_preset(preset, window, cx);
                }
            },
        );
        let date_from_sub = cx.subscribe_in(
            &date_from_picker,
            window,
            |this, _, ev: &DatePickerEvent, window, cx| {
                let DatePickerEvent::Change(value) = ev;
                if let Some(day) = value.start().map(|dt| dt.date()) {
                    this.date_picked(false, day, window, cx);
                }
            },
        );
        let date_to_sub = cx.subscribe_in(
            &date_to_picker,
            window,
            |this, _, ev: &DatePickerEvent, window, cx| {
                let DatePickerEvent::Change(value) = ev;
                if let Some(day) = value.start().map(|dt| dt.date()) {
                    this.date_picked(true, day, window, cx);
                }
            },
        );
        // The dashboard search box (3.56): typing debounces 200 ms — each
        // keystroke replaces the pending task, so a burst of keys runs
        // one query after the last one. Enter applies at once.
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search transactions"));
        let search_sub = cx.subscribe_in(
            &search_input,
            window,
            |this, input, ev: &InputEvent, window, cx| {
                match ev {
                    InputEvent::Change => {
                        let value = input.read(cx).value().trim().to_string();
                        this.search_task = Some(cx.spawn_in(window, async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(200))
                                .await;
                            let _ = this.update_in(cx, move |this, window, cx| {
                                this.search_task = None;
                                this.apply_search(&value, window, cx);
                            });
                        }));
                    }
                    InputEvent::PressEnter { .. } => {
                        // Enter means "now": cancel the pending debounce
                        // and apply the current text.
                        this.search_task = None;
                        let value = input.read(cx).value().trim().to_string();
                        this.apply_search(&value, window, cx);
                    }
                    _ => {}
                }
            },
        );
        Self {
            db,
            catalog: catalog.clone(),
            writes_blocked,
            focus: cx.focus_handle(),
            visible: false,
            dirty: true,
            focus_pending: false,
            _catalog: watch_catalog(catalog, cx),
            shell,
            rules_page,
            load_gen: 0,
            loaded_rows: 0,
            loading_more: false,
            load_more_gen: 0,
            filter: DashboardFilter::default(),
            include_transfers_task: None,
            startup_settings: true,
            filter_touched: false,
            search_input,
            search_task: None,
            chart_rows: Vec::new(),
            summary: MonthlySummary {
                months: Vec::new(),
                rows: Vec::new(),
            },
            prior_summary: None,
            tag_totals: Vec::new(),
            forecast: Vec::new(),
            row_editor: None,
            _row_editor_sub: None,
            summary_views: Rc::new(Vec::new()),
            summary_views_dirty: true,
            #[cfg(test)]
            summary_views_built: std::cell::Cell::new(0),
            expanded_parents: HashSet::new(),
            summary_scroll: ScrollHandle::new(),
            summary_viewport_w: 0.,
            summary_viewport_h: 0.,
            stacks: Rc::new(Vec::new()),
            stacks_dirty: true,
            stacks_drill: None,
            stacks_scroll: ScrollHandle::new(),
            stacks_plot_w: 0.,
            bars_gen: 0,
            stacked_measure_gen: 0,
            chart_bars: None,
            stacked_cols: None,
            #[cfg(test)]
            chart_bars_built: std::cell::Cell::new(0),
            #[cfg(test)]
            stacked_cols_built: std::cell::Cell::new(0),
            summary_rows_scroll: ScrollHandle::new(),
            accounts_filter_scroll: ScrollHandle::new(),
            dock: None,
            _dock_subs: Vec::new(),
            dock_panels: None,
            dock_scroll: ScrollHandle::new(),
            dock_row_heights: Vec::new(),
            layout_save_task: None,
            layout_ready: false,
            layout_restore_gen: 0,
            view_filter: ViewFilter::default(),
            date_preset_select,
            date_from_picker,
            date_to_picker,
            date_range_task: None,
            table,
            row_count: 0,
            rule_offer: None,
            last_category_choice: None,
            accounts: Vec::new(),
            categories: Vec::new(),
            total_visible: 0,
            refresh_started,
            refresh_applied,
            // 3.86: the measured-width mirrors start at zero; the bounds
            // probes fill them on the first painted frame (the flex plan
            // is seeded collapsed to match).
            plot_w: 0.,
            plot_h: 0.,
            chart_char_px,
            chart_label_h,
            tx_panel_w: 0.,
            date_widgets_stale: false,
            _subs: vec![date_preset_sub, date_from_sub, date_to_sub, search_sub],
        }
    }
}

impl PageEntity for DashboardState {
    /// The rows, chart and summary answer to everything except the
    /// transfer reviews (3.56's `dash_touched`, now the watcher's filter):
    /// accounts, categories, rules, transactions, imports — and the
    /// page's own settings domain, which the launch load consumes.
    const DEPENDS: Domains = Domains::CATEGORIES_RULES_TX
        .union(Domains::ACCOUNTS)
        .union(Domains::IMPORTS)
        .union(Domains::SETTINGS);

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

    /// 3.11: no transient UI travels across a page switch — the rule offer
    /// belongs to the dashboard it was raised on. The filter selections are
    /// *not* cleared: the date range and toggles are persisted settings and
    /// the legend/month selection survives a visit like they do (3.5/3.6).
    ///
    /// Unlike the trait default, hiding does **not** raise the dirty flag:
    /// this page's `apply` runs a query, not just a snapshot copy, and 3.78's
    /// page-switch invariant holds — a revisit with nothing changed issues
    /// no query. Staleness is exactly a `DataChanged` arriving while hidden,
    /// which `watch_catalog` already records.
    fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.rule_offer = None;
        self.set_shown(visible);
        if visible {
            // 3.100: with no page scroll, a page entry puts the summary
            // panel's own scroller back at the top; within a visit the
            // position survives refreshes and filter changes (the handle
            // is page-owned).
            self.summary_rows_scroll.set_offset(gpui::Point::default());
            self.apply_if_dirty(cx);
            self.set_focus_pending(true);
        }
    }

    fn set_focus_pending(&mut self, pending: bool) {
        self.focus_pending = pending;
    }

    /// Pull the account list out of the snapshot — the checkboxes resolve
    /// against it (task 3.17) — and start the page's one load (3.56).
    /// The snapshot is merged before `DataChanged` is emitted, so the
    /// list handed to the job is the one the write produced: the same
    /// round trip still settles the checkboxes (3.17), and the job never
    /// runs `list_accounts` of its own. The launch call carries the
    /// `startup_settings` flag, so the saved date range and transfers
    /// choice are queried in the same trip (3.65).
    fn apply(&mut self, cx: &mut Context<Self>) {
        // Applying consumes the drift `watch_catalog` recorded, whether it
        // arrived through a show or straight through the visible branch.
        self.set_dirty(false);
        let snap = {
            let cat = self.catalog.read(cx);
            (
                cat.snap.accounts.clone(),
                cat.snap.tree.clone(),
                cat.snap.total,
            )
        };
        self.accounts = snap.0;
        self.categories = snap.1;
        // 3.85: row kinds (expandable parents, child grouping) derive
        // from the tree, so the summary view cache follows it.
        self.summary_views_dirty = true;
        // 3.93: so does the stacked bars' shape — its segments are read
        // off the tree too.
        self.stacks_dirty = true;
        self.total_visible = snap.2;
        self.sync_account_filter();
        let startup = std::mem::take(&mut self.startup_settings);
        // An empty account list means the snapshot has not landed yet
        // (the launch `apply` runs off the first `DataChanged`, which may
        // carry only some sections): the job then reads the accounts
        // itself, like the stale-filter re-query below.
        let accounts = (!self.accounts.is_empty()).then(|| self.accounts.clone());
        self.start_load(accounts, startup, cx);
        // 3.97: the snapshot's mirrors moved — the account checkboxes,
        // the chart colors and the empty-state signal read them off this
        // entity now, and the page repaints on the event (`watch_catalog`'s
        // notify would be a no-op on a non-view entity).
        self.changed(DashboardChanges::DATA, cx);
    }
}

/// Debug-only pin for the filter clock (project lesson: views and seeded
/// tests must not read the wall clock directly, or date-relative fixtures
/// rot). 0 = unset; otherwise the pinned day as `num_days_from_ce()`.
/// Process-wide on purpose: one process, one "today" for every shell.
#[cfg(debug_assertions)]
static TODAY_PIN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Pin [`DashboardState::today`] to `day` (debug builds only). Idempotent,
/// so every shell-creating test helper may call it; the UI test suite pins
/// to a date inside the demo fixtures so `DateRange::default()` keeps
/// covering them whatever day the suite runs. Test builds only — the
/// app never moves its own clock (the `#[cfg(test)]` hook pattern).
#[cfg(all(debug_assertions, test))]
pub(in crate::ui) fn pin_today(day: NaiveDate) {
    use std::sync::atomic::Ordering;
    TODAY_PIN.store(chrono::Datelike::num_days_from_ce(&day), Ordering::Relaxed);
}

impl DashboardState {
    /// Today, for the preset ranges; `preset_range` itself never reads a
    /// clock. Debug builds honor the [`pin_today`] pin; release builds
    /// always read the local clock.
    ///
    /// Fixture rot: under `cfg(test)` the clock is pinned even when
    /// nothing called [`pin_today`] (the lesson's pinable "today"), never
    /// read from the wall clock — every demo fixture and test seed is
    /// dated 2026-09-01..2026-11-08 and a real calendar past the preset
    /// windows rots the date-relative tests (on 2026-12-01 `Last 3
    /// months` dropped the September rows and 35 import-driven tests
    /// timed out waiting for a dashboard that could no longer reach its
    /// expected rows). The fallback is 2026-11-07, so every fixture row
    /// falls inside every preset the tests exercise and the pinned month
    /// keeps the default preset what the expectations assume; the UI
    /// suite pins later still (its seeds run through 2026-11-08, see
    /// `tests::PINNED_TODAY`). Tests that derive their own dates read
    /// them from this same seam, so they stay self-consistent against
    /// whichever pin is in effect.
    pub(in crate::ui) fn today() -> NaiveDate {
        #[cfg(debug_assertions)]
        {
            use std::sync::atomic::Ordering;
            let pinned = TODAY_PIN.load(Ordering::Relaxed);
            if pinned != 0
                && let Some(day) = NaiveDate::from_num_days_from_ce_opt(pinned)
            {
                return day;
            }
        }
        #[cfg(test)]
        {
            NaiveDate::from_ymd_opt(2026, 11, 7).unwrap()
        }
        #[cfg(not(test))]
        {
            chrono::Local::now().date_naive()
        }
    }
}
