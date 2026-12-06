//! The Imports page: the import panel and its history table (3.62), a
//! page entity since 3.79.

use super::*;
use crate::ui::page::{Cancel, PageEntity, PageEvent, watch_catalog};
use crate::ui::widgets::*;
use financi_db::export;
use financi_db::import::NearMatch;

fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Shorten an ISO timestamp for a history row: `2026-11-08T14:23:05` ->
/// `2026-11-08 14:23`. Anything unparseable comes back unchanged.
fn history_time(iso: &str) -> String {
    match iso.split_once('T') {
        Some((date, time)) if time.len() >= 5 => format!("{date} {}", &time[..5]),
        _ => iso.to_string(),
    }
}

/// The save dialogs' directory (5.3, 004 T4): the Desktop, falling back
/// to the home directory where the platform has no Desktop (and `.`
/// where there is neither).
pub(crate) fn save_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|dirs| {
            dirs.desktop_dir()
                .or_else(|| Some(dirs.home_dir()))
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The save dialog's default for Export… (5.3):
/// `~/Desktop/financi-export-<today>.zip`, falling back to the home
/// directory where the platform has no Desktop. Returned as directory
/// and name separately, which is what `App::prompt_for_new_path` takes.
pub(crate) fn export_default_path() -> (PathBuf, String) {
    let name = format!(
        "financi-export-{}.zip",
        chrono::Local::now().format("%Y-%m-%d")
    );
    (save_dir(), name)
}

/// The save dialog's default for *Export table as CSV…* (004 T4 AC5):
/// `financi-<from>-<to>.csv`, named after the exported range.
pub(crate) fn export_table_default_path(range: &ViewFilter) -> (PathBuf, String) {
    (
        save_dir(),
        format!(
            "financi-{}-{}.csv",
            range.from.format("%Y-%m-%d"),
            range.to.format("%Y-%m-%d")
        ),
    )
}

// ---------------------------------------------------------------------------
// Navigation

pub struct ImportHistoryTable {
    pub(super) rows: Vec<ImportEntry>,
    /// One row's display cells, formatted once when the history loads
    /// (015 T2, the dashboard table's 3.85 `set_rows` pattern):
    /// `render_td` clones a `SharedString` from here instead of
    /// re-formatting per paint.
    cells: Vec<HistoryRowCells>,
    /// The import whose Undo button is waiting for its second click.
    pub(super) confirm_id: Option<i64>,
    /// Widths of the two flexible columns (`File`, `Account`), kept in
    /// step with the measured container by [`ImportsPage::set_history_width`]
    /// (3.86); they truncate with an ellipsis rather than push the table
    /// past the page.
    pub(super) flex_widths: (f32, f32),
    /// The Undo column's width in px, from [`history_undo_col_w`] with
    /// the label measured at construction (3.86).
    pub(super) undo_col_w: f32,
    pub(super) on_undo: UndoFn,
    /// How many times the display cells were built (015 T2, the
    /// dashboard table's counter): only [`ImportHistoryTable::set_rows`]
    /// bumps it (3.85).
    #[cfg(test)]
    pub(super) cells_built: std::cell::Cell<usize>,
}

/// One history row's cached display text, columns 0..5 — the Undo
/// column paints a button, not text (015 T2).
struct HistoryRowCells {
    text: [SharedString; 5],
}

/// Callback from the history table's Undo button back to the [`Shell`].
type UndoFn = Rc<dyn Fn(i64, &mut Window, &mut App)>;

impl ImportHistoryTable {
    pub(super) fn time(entry: &ImportEntry) -> String {
        history_time(&entry.imported_at)
    }

    pub(super) fn dates(entry: &ImportEntry) -> String {
        match (&entry.first_date, &entry.last_date) {
            (Some(first), Some(last)) => flow::date_range(first, last),
            _ => "—".into(),
        }
    }

    /// Mirror a loaded history list, formatting every row's cells once
    /// (015 T2, like the dashboard table's `set_rows`); `render_td` only
    /// clones from them after this.
    pub(super) fn set_rows(&mut self, rows: Vec<ImportEntry>) {
        self.cells = rows.iter().map(Self::row_cells).collect();
        #[cfg(test)]
        self.cells_built.set(self.cells_built.get() + 1);
        self.rows = rows;
    }

    /// One row's display cells, shared by every load so the formatting
    /// lives in exactly one place.
    fn row_cells(entry: &ImportEntry) -> HistoryRowCells {
        HistoryRowCells {
            text: [
                Self::time(entry).into(),
                entry.file_name.clone().into(),
                entry.account.clone().into(),
                entry.rows_added.to_string().into(),
                Self::dates(entry).into(),
            ],
        }
    }
}

impl TableDelegate for ImportHistoryTable {
    fn columns_count(&self, _: &App) -> usize {
        6
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        match col_ix {
            0 => Column::new("time", "Imported").width(px(HISTORY_TIME_W)),
            1 => Column::new("file", "File").width(px(self.flex_widths.0)),
            2 => Column::new("account", "Account").width(px(self.flex_widths.1)),
            3 => Column::new("rows", "Rows added")
                .width(px(HISTORY_ROWS_W))
                .text_right(),
            4 => Column::new("dates", "Dates").width(px(HISTORY_DATES_W)),
            // Wide enough for both labels (3.20, 3.86: measured), so
            // neither clips.
            _ => Column::new("undo", "").width(px(self.undo_col_w)),
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if col_ix == 5 {
            let entry = &self.rows[row_ix];
            // The Undo column (3.32): a `h_full` marker spans the cell's
            // content box on every row, so tests can pin the button's
            // vertical centring and that the newest row is no taller than
            // the others; the cell itself centers it.
            let cell = div().h_full().flex().items_center();
            // Undo only on the newest row (ui-conventions, Pages).
            if row_ix == 0 {
                let id = entry.id;
                let armed = self.confirm_id == Some(id);
                let on_undo = self.on_undo.clone();
                // xsmall ghost button (3.37): the undo icon plus the label
                // "Undo" at rest — the icon alone read as unclear; armed,
                // the label becomes the prompt in danger text. The selector
                // records the label it was built with.
                let label = if armed { UNDO_LABEL_MAX } else { UNDO_LABEL };
                let btn = Button::new("undo-import")
                    .xsmall()
                    .ghost()
                    .icon(IconName::Undo2)
                    .label(label)
                    .debug_selector(move || format!("history:undo-btn:{label}"))
                    .on_click(move |_, window, cx| on_undo(id, window, cx));
                let btn = if armed {
                    btn.text_color(cx.theme().danger).into_any_element()
                } else {
                    btn.into_any_element()
                };
                return cell
                    .id(SharedString::from("undo-import-tip"))
                    .debug_selector(|| "history:undo-cell:0".to_string())
                    .tooltip(|window, cx| {
                        Tooltip::element(|_, _| {
                            div()
                                .debug_selector(|| "history:undo-tooltip".to_string())
                                .child("Undo this import")
                        })
                        .build(window, cx)
                    })
                    .child(btn)
                    .into_any_element();
            }
            return cell
                .debug_selector(move || format!("history:undo-cell:{row_ix}"))
                .into_any_element();
        }
        // 015 T2: the cells were formatted when the history loaded —
        // painting a text cell is one `SharedString` clone.
        let text = self.cells[row_ix].text[col_ix].clone();
        if col_ix == 1 || col_ix == 2 {
            // The flexible columns truncate (3.20): a long file name or
            // account name ends in an ellipsis instead of pushing the
            // table wider than the page.
            return div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
                .into_any_element();
        }
        div().child(text).into_any_element()
    }
}

// ---------------------------------------------------------------------------
// Import preview panel

pub enum ImportEvent {
    Imported { message: String, is_error: bool },
    AccountsChanged,
    Cancelled,
}

pub(super) enum PlanState {
    NeedAccount,
    Loading,
    Ready(PlanSummary),
    Failed(String),
}

pub struct ImportPanel {
    pub(super) db: DbWorker,
    csv_root: PathBuf,
    pub(super) file: Arc<LoadedFile>,
    /// 3.61: the detected institution's display name ("American Express"),
    /// painted as an outline tag on line one of the preview — the picker's
    /// "Institution · Account" name, not the parser id. Empty only when the
    /// parser id resolved to nothing (the error case).
    pub(super) institution: SharedString,
    pub(super) accounts: Vec<Account>,
    pub(super) names: Names,
    account_select: Entity<SelectState<Names>>,
    pub(super) new_name: Entity<InputState>,
    pub(super) creating_new: bool,
    account_id: Option<i64>,
    pub(super) plan: PlanState,
    pub(super) override_overlap: bool,
    /// Near-match review (4.3): pairs the user marked "Same charge", keyed
    /// by `(source_line, existing transaction id)`. Absent means "Different
    /// charge" — the default, so an unreviewed row imports as new.
    pub(super) same_charges: HashSet<(usize, i64)>,
    busy: bool,
    /// 5.3 review fix: shared with the shell — set while an export or
    /// restore dialog or job is in flight; every write this panel makes
    /// (the commit, the new account) refuses while it is set.
    writes_blocked: Rc<Cell<bool>>,
    pub(super) error: Option<String>,
    /// 3.64: only the replaceable preview lives here — a newer plan
    /// supersedes the old one. Account load and the import commit run
    /// detached so no later action can cancel them mid-flight.
    plan_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

pub(super) const NEW_ACCOUNT: &str = "+ New account…";

/// 015 T2 AC3: a near-match review longer than this renders through the
/// shared virtualized [`DataList`](ui-conventions, *Lists*) instead of
/// building one element tree per pair.
const NEAR_MATCHES_VIRTUAL: usize = 50;
/// The virtualized review's viewport, in rows: longer reviews scroll
/// inside it, so a huge plan cannot push the history table off the page.
const NEAR_MATCH_LIST_ROWS: usize = 8;

impl EventEmitter<ImportEvent> for ImportPanel {}

impl ImportPanel {
    /// Opens with no account chosen and loads the account list itself, so
    /// it never depends on the main window having finished loading.
    pub fn new(
        db: DbWorker,
        csv_root: PathBuf,
        file: LoadedFile,
        writes_blocked: Rc<Cell<bool>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // file.parser_id comes from detection, so it always resolves; if it
        // ever didn't, the panel shows an error instead of panicking (3.90).
        let parser = flow::parser(file.parser_id);
        let error = parser
            .is_none()
            .then(|| format!("Unknown import format {:?}.", file.parser_id));
        let accounts = Vec::new();
        let names = Self::names_for(&accounts);
        // Never pre-select: the account is always confirmed by the user.
        let account_select = cx.new(|cx| SelectState::new(names.clone(), None, window, cx));
        let new_name =
            cx.new(|cx| InputState::new(window, cx).placeholder("Account name, e.g. Cobalt"));
        let sub = cx.subscribe_in(
            &account_select,
            window,
            |this, _, ev: &SelectEvent<Names>, _, cx| {
                let SelectEvent::Confirm(Some(choice)) = ev else {
                    return;
                };
                this.choose(choice.clone(), cx);
            },
        );
        // 3.64: the account list is the panel's own load — detached so a
        // later action can't cancel it.
        {
            let db = db.clone();
            cx.spawn_in(window, async move |this, cx| {
                let result = on_db(&db, |c| list_accounts(c)).await;
                let _ = this.update_in(cx, |this, window, cx| match result {
                    Ok(all) => this.set_accounts(all, None, window, cx),
                    Err(e) => this.error = Some(e),
                });
            })
            .detach();
        }
        Self {
            db,
            csv_root,
            institution: parser
                .map(|p| flow::institution_label(p.as_ref()).into())
                .unwrap_or_default(),
            file: Arc::new(file),
            accounts,
            names,
            account_select,
            new_name,
            creating_new: false,
            account_id: None,
            plan: PlanState::NeedAccount,
            override_overlap: false,
            same_charges: HashSet::new(),
            busy: false,
            writes_blocked,
            error,
            plan_task: None,
            _subs: vec![sub],
        }
    }

    /// Replace the eligible accounts, optionally selecting one by id.
    fn set_accounts(
        &mut self,
        all: Vec<Account>,
        select: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.accounts = match flow::parser(self.file.parser_id) {
            Some(p) => flow::eligible_accounts(&all, p.as_ref()),
            None => Vec::new(),
        };
        self.names = Self::names_for(&self.accounts);
        let ix = select.and_then(|id| self.accounts.iter().position(|a| a.id == id));
        let names = self.names.clone();
        self.account_select.update(cx, |s, cx| {
            s.set_items(names, window, cx);
            s.set_selected_index(ix.map(gpui_kit::component::IndexPath::new), window, cx);
        });
        cx.notify();
    }

    fn names_for(accounts: &[Account]) -> Names {
        accounts
            .iter()
            .map(|a| SharedString::from(a.display_name()))
            .chain(std::iter::once(NEW_ACCOUNT.into()))
            .collect()
    }

    pub(super) fn choose(&mut self, choice: SharedString, cx: &mut Context<Self>) {
        self.error = None;
        self.override_overlap = false;
        if choice == NEW_ACCOUNT {
            self.creating_new = true;
            self.account_id = None;
            self.plan = PlanState::NeedAccount;
        } else if let Some(ix) = self.names.iter().position(|n| *n == choice) {
            self.creating_new = false;
            self.account_id = Some(self.accounts[ix].id);
            self.replan(cx);
        }
        cx.notify();
    }

    fn replan(&mut self, cx: &mut Context<Self>) {
        let Some(account_id) = self.account_id else {
            return;
        };
        self.plan = PlanState::Loading;
        let (db, file) = (self.db.clone(), self.file.clone());
        // 3.64: the preview is the one piece of panel work that *should*
        // be replaced when the account changes — it keeps the panel's own
        // slot. The commit is not replaceable: see `import`.
        self.plan_task = Some(cx.spawn(async move |this, cx| {
            let result = on_db(&db, move |c| {
                let Some(parser) = flow::parser(file.parser_id) else {
                    return Err(format!("unknown import format {:?}", file.parser_id));
                };
                plan_import(c, account_id, parser.as_ref(), &file.raw, &file.file_name)
                    .map(|p| PlanSummary::from_plan(&p))
                    .map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.plan = match result {
                    Ok(summary) => PlanState::Ready(summary),
                    Err(e) => PlanState::Failed(e),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn create_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 5.3 review fix: no writes while an export/restore is in flight.
        if self.writes_blocked.get() {
            return;
        }
        let name = self.new_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.error = Some("Give the account a name.".into());
            cx.notify();
            return;
        }
        let Some(parser) = flow::parser(self.file.parser_id) else {
            self.error = Some(format!("Unknown import format {:?}.", self.file.parser_id));
            cx.notify();
            return;
        };
        let Some((institution, kind)) = flow::new_account_defaults(parser.as_ref()) else {
            self.error = Some(format!(
                "The {:?} format has no account type.",
                self.file.parser_id
            ));
            cx.notify();
            return;
        };
        let db = self.db.clone();
        self.busy = true;
        // 3.64: detached — the commit's result must always be applied.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db(&db, move |c| {
                let id = create_account(c, institution, &name, kind)?;
                let all = list_accounts(c)?;
                Ok::<_, financi_db::DbError>((id, all))
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok((id, all)) => {
                        this.set_accounts(all, Some(id), window, cx);
                        this.creating_new = false;
                        this.account_id = Some(id);
                        cx.emit(ImportEvent::AccountsChanged);
                        this.replan(cx);
                    }
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn import(&mut self, cx: &mut Context<Self>) {
        // 5.3 review fix: no writes while an export/restore is in flight —
        // the commit holds an `account_id` into the database the restore
        // may be replacing, and this panel is destroyed by the reset.
        if self.writes_blocked.get() {
            return;
        }
        let Some(account_id) = self.account_id else {
            return;
        };
        let (db, file) = (self.db.clone(), self.file.clone());
        let csv_root = self.csv_root.clone();
        let options = CommitOptions {
            allow_other_account_overlap: self.override_overlap,
            same_charges: self.same_charges.iter().copied().collect(),
        };
        self.busy = true;
        // 3.64: detached — the commit's result must always be applied,
        // whatever the user clicks while the DB is busy.
        cx.spawn(async move |this, cx| {
            let name = file.file_name.clone();
            let result = on_db(&db, move |c| {
                let Some(parser) = flow::parser(file.parser_id) else {
                    return Err(format!("unknown import format {:?}", file.parser_id));
                };
                let out = commit_import(
                    c,
                    account_id,
                    parser.as_ref(),
                    &file.raw,
                    &file.file_name,
                    &now_iso(),
                    options,
                )
                .map_err(|e| e.to_string())?;
                let csv_error = if out.import_id.is_some() {
                    let years: Vec<i32> = out.affected_years.iter().copied().collect();
                    financi_db::master_csv::rewrite_years(c, &csv_root, account_id, &years)
                        .err()
                        .map(|e| e.to_string())
                } else {
                    None
                };
                Ok::<_, String>((out, csv_error))
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok((out, csv_error)) => {
                        let mut message = format!("Imported {name}: {} new, ", out.inserted);
                        if out.replaced > 0 {
                            message.push_str(&format!("{} replaced, ", out.replaced));
                        }
                        message.push_str(&format!("{} already imported", out.already_present));
                        let mut is_error = false;
                        if let Some(e) = csv_error {
                            message.push_str(&format!(" (master CSV update failed: {e})"));
                            is_error = true;
                        }
                        cx.emit(ImportEvent::Imported { message, is_error });
                    }
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn can_import(&self) -> bool {
        match &self.plan {
            PlanState::Ready(s) => {
                !self.busy
                    && !self.writes_blocked.get()
                    && (s.overlap.is_none() || self.override_overlap)
            }
            _ => false,
        }
    }

    /// Choose "Same charge" / "Different charge" for one near-match pair
    /// (4.3). The default (absent) is Different: the row imports as new.
    pub(super) fn set_same_charge(
        &mut self,
        key: (usize, i64),
        same: bool,
        cx: &mut Context<Self>,
    ) {
        if same {
            self.same_charges.insert(key);
        } else {
            self.same_charges.remove(&key);
        }
        cx.notify();
    }

    /// One suspected pair (4.3): both sides on one compact line with the
    /// Same/Different choice. Shared by the inline review and the
    /// virtualized one (015 T2), so the two can never drift.
    fn near_match_row(m: &NearMatch, same: bool, cx: &Context<Self>) -> AnyElement {
        let key = (m.source_line, m.existing_id);
        let side = |label: &str, date: &str, cents: i64, desc: &str| {
            div().text_xs().min_w_0().child(format!(
                "{label} {} · {} · {}",
                date,
                flow::money(cents),
                financi_core::parse::merchant(desc)
            ))
        };
        h_flex()
            .gap_2()
            .items_center()
            .child(side(
                "new",
                &m.new_date,
                m.new_amount_cents,
                &m.new_description_raw,
            ))
            .child(side(
                "existing",
                &m.existing_date,
                m.existing_amount_cents,
                &m.existing_description_raw,
            ))
            .child(div().flex_1())
            .child(
                Button::new(SharedString::from(format!(
                    "near-same-{}-{}",
                    m.source_line, m.existing_id
                )))
                .label("Same charge")
                .when(same, |b| b.primary())
                .on_click(cx.listener(move |this, _, _, cx| this.set_same_charge(key, true, cx))),
            )
            .child(
                Button::new(SharedString::from(format!(
                    "near-different-{}-{}",
                    m.source_line, m.existing_id
                )))
                .label("Different charge")
                .when(!same, |b| b.primary())
                .on_click(cx.listener(move |this, _, _, cx| this.set_same_charge(key, false, cx))),
            )
            .into_any_element()
    }
}

impl Render for ImportPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (danger, muted, foreground) = (theme.danger, theme.muted_foreground, theme.foreground);

        // Second line of the preview: plan state in muted text with the key
        // number in the foreground (ui-conventions, *Pages*).
        let summary: AnyElement = match &self.plan {
            PlanState::NeedAccount => div()
                .text_sm()
                .text_color(muted)
                .child("Choose the account this file belongs to.")
                .into_any_element(),
            PlanState::Loading => div()
                .text_sm()
                .text_color(muted)
                .child("Checking for duplicates…")
                .into_any_element(),
            PlanState::Failed(e) => div()
                .text_sm()
                .text_color(danger)
                .child(e.clone())
                .into_any_element(),
            PlanState::Ready(s) => {
                let (key, rest) = s.preview_parts();
                h_flex()
                    .gap_1()
                    .text_sm()
                    .child(div().text_color(foreground).child(key))
                    .child(div().text_color(muted).child(rest))
                    .into_any_element()
            }
        };

        let overlap: AnyElement = match &self.plan {
            PlanState::Ready(s) if s.overlap.is_some() => {
                let (other, rows) = s.overlap.clone().unwrap();
                v_flex()
                    .gap_2()
                    .child(div().text_sm().text_color(danger).child(format!(
                        "{rows} row(s) in this file already exist in {other}. \
                         Check you picked the right account."
                    )))
                    .child(
                        checkbox("override-overlap")
                            .label("Import anyway")
                            .checked(self.override_overlap)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.override_overlap = *checked;
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        };

        // Near-match review (4.3): each suspected pair on one compact line
        // with a Same/Different choice; the default is Different, so an
        // unreviewed row imports as new. A review longer than
        // [`NEAR_MATCHES_VIRTUAL`] renders through the shared virtualized
        // list, so a huge re-export builds only the visible rows (015 T2).
        let near_matches: AnyElement = match &self.plan {
            PlanState::Ready(s) if !s.near_matches.is_empty() => {
                let list: AnyElement = if s.near_matches.len() > NEAR_MATCHES_VIRTUAL {
                    let rows = s.near_matches.clone();
                    let items: Vec<DataItem> = rows
                        .iter()
                        .enumerate()
                        .map(|(ix, m)| DataItem::Row {
                            id: ix,
                            selected: false,
                            selector: format!(
                                "imports:near-match:{}-{}",
                                m.source_line, m.existing_id
                            ),
                        })
                        .collect();
                    // Each line paints the single-cell form — the inline
                    // row's own `h_flex` spanning the row — so these two
                    // columns only name the review's shape, and their
                    // heading is hidden.
                    let columns = vec![
                        DataCol::new("New", Col::Flex, ColAlign::Left),
                        DataCol::new("Existing", Col::Fixed(0.), ColAlign::Left),
                    ];
                    div()
                        .w_full()
                        .min_h_0()
                        .max_h(px(NEAR_MATCH_LIST_ROWS as f32 * LIST_ROW_HEIGHT))
                        .overflow_hidden()
                        .debug_selector(|| "imports:near-list".to_string())
                        .child(
                            DataList::new(cx.entity(), columns, items)
                                .hide_heading()
                                .selector("imports:near-list")
                                .cells(move |this, item, _measuring, _window, cx| {
                                    let DataItem::Row { id, .. } = item else {
                                        return Vec::new();
                                    };
                                    let m = &rows[*id];
                                    let same =
                                        this.same_charges.contains(&(m.source_line, m.existing_id));
                                    vec![Self::near_match_row(m, same, cx).into()]
                                }),
                        )
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_1()
                        .children(s.near_matches.iter().map(|m| {
                            let same = self.same_charges.contains(&(m.source_line, m.existing_id));
                            Self::near_match_row(m, same, cx)
                        }))
                        .into_any_element()
                };
                v_flex()
                    .gap_1()
                    .child(div().text_sm().text_color(muted).child(
                        "Possible changed charges — pick Same charge to replace the existing row:",
                    ))
                    .child(list)
                    .into_any_element()
            }
            _ => div().into_any_element(),
        };

        // New-account field (3.16): a visible label above the input, not
        // just its placeholder.
        let new_account = self.creating_new.then(|| {
            h_flex()
                .gap_2()
                .items_end()
                .child(
                    v_flex()
                        .gap_1()
                        .child(field_label(muted, "New account name"))
                        .child(div().w(px(280.)).child(Input::new(&self.new_name))),
                )
                .child(
                    Button::new("create-account")
                        .label("Create account")
                        .disabled(self.busy)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.create_account(window, cx)),
                        ),
                )
        });

        let import_label = match &self.plan {
            PlanState::Ready(s) => {
                // Rows marked "Same charge" (4.3) replace instead of add.
                let replaced = s
                    .near_matches
                    .iter()
                    .filter(|m| self.same_charges.contains(&(m.source_line, m.existing_id)))
                    .count();
                format!("Import {} transactions", s.new_rows - replaced)
            }
            _ => "Import".into(),
        };

        // Two lines in a bordered panel: identity + actions, then the plan
        // (ui-conventions, *Pages*).
        let busy = self.busy;
        v_flex()
            .gap_2()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .min_w_0()
                            .debug_selector(|| "imports:file-name".to_string())
                            .child(self.file.file_name.clone()),
                    )
                    // 3.61: the institution in an outline `TypeTag`
                    // (ui-conventions, *Import preview*), replacing the
                    // muted "Detected format: …" that was easy to miss.
                    // 3.89: the shared `type_tag` component; the wrapper
                    // keeps the `imports:institution:` test selector.
                    .children((!self.institution.is_empty()).then(|| {
                        let institution = self.institution.clone();
                        let sel = institution.clone();
                        div()
                            .flex_shrink_0()
                            .debug_selector(move || format!("imports:institution:{sel}"))
                            .child(type_tag(institution))
                    }))
                    .child(div().flex_1())
                    .child(
                        Button::new("cancel-import")
                            .label("Cancel")
                            // 3.64: while a commit runs the panel is the
                            // record of it — Cancel is disabled until the
                            // result lands.
                            .disabled(busy)
                            .debug_selector(move || {
                                format!(
                                    "imports:cancel-state:{}",
                                    if busy { "disabled" } else { "enabled" }
                                )
                            })
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportEvent::Cancelled))),
                    )
                    .child(
                        Button::new("do-import")
                            .label(import_label)
                            .primary()
                            .disabled(!self.can_import())
                            // 3.64: loading while the commit runs.
                            .loading(busy)
                            .debug_selector(move || {
                                format!(
                                    "imports:import-state:{}",
                                    if busy { "loading" } else { "ready" }
                                )
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.import(cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().text_color(muted).child("Into"))
                    .child(
                        div().w(px(260.)).child(
                            Select::new(&self.account_select).placeholder("Choose an account"),
                        ),
                    )
                    .child(summary),
            )
            .child(overlap)
            .child(near_matches)
            .children(new_account)
            .children(
                self.error
                    .clone()
                    .map(|e| div().text_sm().text_color(danger).child(e)),
            )
    }
}

// ---------------------------------------------------------------------------
// Main window

// 3.82: `ClearCategorySelection` (3.5) is gone — Esc is now `Cancel` on the
// dashboard page's own key context (see `ui/page.rs` and `ui::init`).

// File actions (3.7): the native menu bar's File menu, the ⌘ shortcuts and
// the Imports page header buttons all dispatch these, so no action depends
// on the native menu (which may not appear on Linux).
actions!(
    financi,
    [
        ImportCsv,
        UndoLastImport,
        ExportData,
        RestoreBackup,
        QuitApp,
        LoadStarterRules,
        ExportTableCsv
    ]
);

// Imports history table widths (3.20). The old fixed columns summed to
// 1,110 px, wider than the page beside the sidebar at the minimum window
// size, which forced the table to scroll sideways. Now `Imported`,
// `Rows added` and `Dates` keep their widths, `Undo` is sized so the
// button — its icon and its widest label, whichever state it is in
// (3.32, 3.37) — shows in full, and `File` and `Account` share whatever
// width is left — they truncate with an ellipsis as the window narrows
// and grow with it, so the table fits the page from the minimum window
// size up.
pub(super) const HISTORY_TIME_W: f32 = 150.;
pub(super) const HISTORY_ROWS_W: f32 = 110.;
pub(super) const HISTORY_DATES_W: f32 = 220.;
/// Floor for one flexible column: below this a File or Account cell is
/// unreadable anyway. The app's minimum window never reaches it.
pub(super) const HISTORY_FLEX_MIN_W: f32 = 80.;
/// The in-row Undo button's label at rest (3.37: icon plus text, since
/// the icon alone read as unclear).
pub(super) const UNDO_LABEL: &str = "Undo";
/// The Undo button's widest label; the column must fit this without
/// clipping whatever the window size.
pub(super) const UNDO_LABEL_MAX: &str = "Click again to undo";
/// The Undo column's width: the measured pixel width of the widest of
/// the button's two labels (3.86: measured against the real text system
/// at the button's own 12 px size, not a character-count guess), plus
/// the button's icon and horizontal padding and the cell's — so both
/// states show in full (3.37), and no wider, since every extra pixel
/// comes off `File` and `Account`. The +1 px keeps sub-pixel rounding
/// between the measurement and the drawn button from clipping a glyph.
pub(super) fn history_undo_col_w(label_w: f32) -> f32 {
    (label_w + BUTTON_PAD_X + UNDO_ICON_W + CELL_PAD_X + 1.).ceil()
}

/// The history table's `File` and `Account` widths for `page_w` pixels
/// of *measured* table container (3.86: the container's own laid-out
/// width, no window arithmetic): everything the fixed columns leave
/// over, split evenly, never below `HISTORY_FLEX_MIN_W` each.
pub(super) fn history_flex_widths(page_w: f32, undo_col_w: f32) -> (f32, f32) {
    let fixed = HISTORY_TIME_W + HISTORY_ROWS_W + HISTORY_DATES_W + undo_col_w + TABLE_BORDER_X;
    let flex = (page_w - fixed).max(2. * HISTORY_FLEX_MIN_W);
    (flex / 2., flex / 2.)
}

/// The Imports page (3.74 state, 3.79 entity): the import panel, the
/// history table and the export/restore jobs. 5.3 review fix: `
/// writes_blocked` is a cell shared with the shell — while an export or
/// restore dialog or job is in flight every UI write dispatch is refused
/// (the archive must be a consistent snapshot, and a write queued behind
/// the restore may name rows the replaced database numbers differently).
pub(super) struct ImportsPage {
    db: DbWorker,
    csv_root: PathBuf,
    writes_blocked: Rc<Cell<bool>>,
    catalog: Entity<Catalog>,
    pub(super) focus: FocusHandle,
    visible: bool,
    dirty: bool,
    // -- State (3.74).
    /// The import panel, built once by [`ImportsPage::open_file`] and kept
    /// so its picked file survives page switches. 3.64: the panel's
    /// subscription lives beside it — replacing the panel drops the
    /// subscription with it, so opening many files can't accumulate
    /// subscriptions.
    pub(super) import: Option<(Entity<ImportPanel>, Subscription)>,
    /// The history table's rows, newest first.
    pub(super) import_history: Vec<ImportEntry>,
    pub(super) history_table: Entity<TableState<ImportHistoryTable>>,
    /// 3.86: the Undo column's width in px — the widest Undo label
    /// measured against the real text system at the button's own size
    /// (construction), shared by the column plan and the flex split.
    pub(super) undo_col_w: f32,
    /// 3.86: the history table container's measured width in px (0.
    /// until the first frame paints the `history:container` probe).
    pub(super) history_w: f32,
    /// The import whose Undo… button is armed ("Click again to undo").
    pub(super) confirm_undo_import: Option<i64>,
    /// 3.94: counts file opens, whose read and parse run on the
    /// background executor. A load's result applies only while its open
    /// is still the newest, so dropping two files quickly previews the
    /// second exactly once — never an out-of-order pair of panels.
    load_generation: u64,
    /// 5.3: an export or a restore in flight (including its open file
    /// dialog). Both refuse to start while either is set — the archive
    /// must be a consistent snapshot, taken while nothing else touches
    /// the files (3.64) — and the header buttons render busy.
    pub(super) exporting: bool,
    pub(super) restoring: bool,
    focus_pending: bool,
    /// The `Catalog` subscription (3.79); lives as long as the page.
    _catalog: Subscription,
}

impl EventEmitter<PageEvent> for ImportsPage {}

impl PageEntity for ImportsPage {
    /// The history follows imports and undos; a new account appears in
    /// the newest row's name.
    const DEPENDS: Domains = Domains::IMPORTS;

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
        let history = self.catalog.read(cx).snap.imports.clone();
        self.apply_history(history, cx);
    }
}

impl ImportsPage {
    pub(super) fn new(
        db: DbWorker,
        csv_root: PathBuf,
        writes_blocked: Rc<Cell<bool>>,
        catalog: &Entity<Catalog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // 3.76: weak, like the dashboard table's callbacks — a strong
        // handle from a child entity's callback into the page would form
        // a cycle that keeps every page alive.
        let on_undo = {
            let page = cx.weak_entity();
            Rc::new(move |id: i64, window: &mut Window, cx: &mut App| {
                let _ = page.update(cx, |this, cx| this.undo_import(id, window, cx));
            }) as Rc<dyn Fn(i64, &mut Window, &mut App)>
        };
        // 3.86: the Undo column's label measured against the real text
        // system at the xsmall button's own size (`text_xs` = 0.75 rem),
        // replacing the old character-count guess.
        let undo_col_w = history_undo_col_w(gpui_kit::base::plot::label::measure_text_width(
            &UNDO_LABEL_MAX.into(),
            window.rem_size() * 0.75,
            window,
        ));
        let history_table = cx.new(|cx| {
            TableState::new(
                ImportHistoryTable {
                    rows: Vec::new(),
                    cells: Vec::new(),
                    confirm_id: None,
                    // 3.86: start collapsed; the `history:container`
                    // bounds probe feeds the real width on the first frame.
                    flex_widths: history_flex_widths(0., undo_col_w),
                    undo_col_w,
                    on_undo,
                    #[cfg(test)]
                    cells_built: std::cell::Cell::new(0),
                },
                window,
                cx,
            )
        });
        let _catalog = watch_catalog(catalog, cx);
        Self {
            db,
            csv_root,
            writes_blocked,
            catalog: catalog.clone(),
            focus: cx.focus_handle(),
            // `Shell::new` marks the initial page visible right after
            // construction; every page starts hidden.
            visible: false,
            dirty: true,
            focus_pending: false,
            import: None,
            import_history: Vec::new(),
            history_table,
            undo_col_w,
            history_w: 0.,
            confirm_undo_import: None,
            load_generation: 0,
            exporting: false,
            restoring: false,
            _catalog,
        }
    }

    /// Mirror a history list into the state and the table (3.74); the
    /// armed confirmation survives only while its import is still in the
    /// list.
    fn apply_history(&mut self, history: Vec<ImportEntry>, cx: &mut App) {
        if !history
            .iter()
            .any(|e| Some(e.id) == self.confirm_undo_import)
        {
            self.confirm_undo_import = None;
        }
        self.import_history = history;
        let confirm = self.confirm_undo_import;
        let history = self.import_history.clone();
        self.history_table.update(cx, |t, cx| {
            let delegate = t.delegate_mut();
            delegate.set_rows(history);
            delegate.confirm_id = confirm;
            t.refresh(cx);
        });
    }

    /// 3.86: re-flex the history table's columns for the container's
    /// *measured* width (the `history:container` bounds probe reports it
    /// on every frame it changes). Notify-on-change only: an identical
    /// width must not re-render, or the probe would feed a paint loop.
    pub(super) fn set_history_width(&mut self, w: f32, cx: &mut Context<Self>) {
        if (self.history_w - w).abs() < 0.5 {
            return;
        }
        self.history_w = w;
        let flex = history_flex_widths(w, self.undo_col_w);
        self.history_table.update(cx, |t, cx| {
            t.delegate_mut().flex_widths = flex;
            // Re-read the delegate's columns with the new widths.
            t.refresh(cx);
        });
        cx.notify();
    }

    /// Feedback goes to the shell's toast stack (3.79: a page never owns
    /// window chrome).
    fn toast(&mut self, message: String, error: bool, cx: &mut Context<Self>) {
        cx.emit(PageEvent::Toast {
            message,
            error,
            undo: None,
        });
    }
}

impl ImportsPage {
    pub(super) fn open_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // 3.64: while a commit is in flight the panel is still the record
        // of it — opening another file would replace it and strand the
        // result. The request is ignored (the Import button is likewise
        // disabled; the drop and ⌘O paths share this guard).
        if self
            .import
            .as_ref()
            .is_some_and(|(panel, _)| panel.read(cx).busy)
        {
            return;
        }
        // 3.94: read and parse on the background executor — a large or
        // pathological file must not freeze the window — then hop back to
        // build the panel on the main thread, exactly as the DbWorker
        // call sites here do. Only the newest open applies: a second
        // drop while the first is still loading supersedes it, so two
        // quick drops can never land their panels out of order.
        self.load_generation += 1;
        let generation = self.load_generation;
        cx.spawn_in(window, async move |this, cx| {
            let file = cx
                .background_spawn(async move { flow::load_file(&path) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.load_generation != generation {
                    return; // a newer open (or test reset) owns the panel now
                }
                // 3.64 guard re-applied inside the hop (the db93a52
                // pattern in this file): while this load ran, the user may
                // have clicked Import on the panel open now, and that
                // commit's result is tied to that panel — replacing the
                // tuple here would drop it and strand the result with no
                // toast and no refresh. Ignore the load silently, exactly
                // as the synchronous guard in `open_file` does.
                if this.import.as_ref().is_some_and(|(p, _)| p.read(cx).busy) {
                    return;
                }
                match file {
                    Ok(file) => {
                        let db = this.db.clone();
                        let csv_root = this.csv_root.clone();
                        let writes_blocked = this.writes_blocked.clone();
                        let panel = cx.new(|cx| {
                            ImportPanel::new(db, csv_root, file, writes_blocked, window, cx)
                        });
                        // 3.64: the subscription lives beside the panel in the
                        // tuple, so replacing the panel is what ends it (below).
                        let sub = cx.subscribe_in(
                            &panel,
                            window,
                            |this, _, ev: &ImportEvent, _window, cx| {
                                // 3.57: the full reload follows the import
                                // only. Creating an account writes just
                                // the account — it reports `Accounts`, so
                                // only the pages that read accounts (the
                                // filter checkboxes, the sidebar counts)
                                // reload — and a cancel writes nothing at
                                // all, so it reloads nothing.
                                match ev {
                                    ImportEvent::Imported { message, is_error } => {
                                        cx.emit(PageEvent::Toast {
                                            message: message.clone(),
                                            error: *is_error,
                                            undo: None,
                                        });
                                        this.import = None;
                                        cx.emit(PageEvent::Refresh);
                                    }
                                    ImportEvent::AccountsChanged => {
                                        cx.emit(PageEvent::Changed(Domains::ACCOUNTS))
                                    }
                                    ImportEvent::Cancelled => this.import = None,
                                }
                                cx.notify();
                            },
                        );
                        // 3.64: the subscription lives in the tuple, and gpui
                        // cancels a `Subscription` when the handle *drops*
                        // (`Subscription::detach` is the opposite — it keeps the
                        // callback alive until the entities die). So replacing the
                        // tuple is what unsubscribes the old panel: the pair that
                        // `replace` hands back drops right here. Ten opens leave
                        // exactly one live subscription.
                        drop(this.import.replace((panel, sub)));
                        // Opening a file switches to the Imports page with the
                        // preview open (ui-conventions, *Pages*).
                        cx.emit(PageEvent::Go(Page::Imports));
                    }
                    Err(e) => cx.emit(PageEvent::Toast {
                        message: e.to_string(),
                        error: true,
                        undo: None,
                    }),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn pick_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        // 3.64: detached — the prompt's result must arrive whatever the
        // user did meanwhile (`open_file` itself refuses while busy).
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.open_file(path, window, cx));
            }
        })
        .detach();
    }

    /// Undo the most recent successful import (the File menu item and the
    /// Imports header button): the same path as the newest history row's
    /// Undo, two-click confirmation included; a no-op with no history.
    pub(super) fn undo_last_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 3.79: the menu item and ⌘ can fire while this page is hidden,
        // and a hidden page defers applying — catch the history up first.
        self.apply_if_dirty(cx);
        if let Some(entry) = self.import_history.first() {
            let id = entry.id;
            self.undo_import(id, window, cx);
        }
    }

    /// 5.3 review fix: while an export or restore dialog or job is in
    /// flight every UI write dispatch is refused — the archive must be a
    /// consistent snapshot, and a write queued behind the restore may
    /// name rows the replaced database numbers differently. The flag is
    /// a cell shared with every panel, since the import panel cannot
    /// see the shell; both repaint for their button states.
    fn set_writes_blocked(&mut self, blocked: bool, cx: &mut Context<Self>) {
        self.writes_blocked.set(blocked);
        if let Some((panel, _)) = self.import.as_ref() {
            panel.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    /// Export… (⌘E, 5.3): ask where to put the zip, then write it on the
    /// DB worker's writer thread, so it serialises behind any queued
    /// import instead of racing it. The save dialog defaults to
    /// `~/Desktop/financi-export-<today>.zip`; cancelling changes nothing.
    /// `exporting` (with `restoring`) blocks re-entry: the archive is a
    /// consistent snapshot only while nothing else touches the files.
    pub(super) fn export_data(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.exporting || self.restoring {
            return;
        }
        self.exporting = true;
        self.set_writes_blocked(true, cx);
        let (dir, name) = export_default_path();
        let response = cx.prompt_for_new_path(&dir, Some(&name));
        let db = self.db.clone();
        let root = self.csv_root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let chosen = match response.await {
                Ok(Ok(Some(dest))) => Some(dest),
                _ => None,
            };
            let result = match chosen {
                Some(dest) => {
                    let label = dest
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| dest.display().to_string());
                    let app_version = crate::version::version_label();
                    let result = on_db(&db, move |conn| {
                        export::export(conn, &root, &dest, &app_version)
                    })
                    .await;
                    Some((label, result))
                }
                None => None,
            };
            let _ = this.update_in(cx, |this, _window, cx| {
                this.exporting = false;
                this.set_writes_blocked(false, cx);
                match result {
                    Some((label, Ok(()))) => {
                        this.toast(format!("Exported to {label}"), false, cx);
                    }
                    Some((_, Err(err))) => {
                        this.toast(format!("Export failed: {err}"), true, cx);
                    }
                    // Cancelled prompt: nothing happened, nothing to say.
                    None => {}
                }
            });
        })
        .detach();
    }

    /// Restore… (5.3): pick an export zip, then verify it and swap the
    /// whole database and CSV tree on the DB worker's writer thread —
    /// [`export::restore_job`] checks every file before a single one
    /// moves, and a queued import waits behind it. On success every
    /// page's transient state is dropped (the ids it holds may name
    /// different rows now — [`Shell::reset_pages_after_restore`]) and the
    /// window reloads; on failure the live data is untouched and the
    /// error toast stays until closed.
    pub(super) fn restore_backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.exporting || self.restoring {
            return;
        }
        self.restoring = true;
        self.set_writes_blocked(true, cx);
        let response = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Restore".into()),
        });
        let db = self.db.clone();
        let root = self.csv_root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let chosen = match response.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let result = match chosen {
                Some(zip) => {
                    let label = zip
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| zip.display().to_string());
                    let result = export::restore_job(&db, &root, &zip).await;
                    Some((label, result))
                }
                None => None,
            };
            let _ = this.update_in(cx, |this, _window, cx| {
                this.restoring = false;
                this.set_writes_blocked(false, cx);
                match result {
                    Some((label, Ok(_manifest))) => {
                        cx.emit(PageEvent::ResetPages);
                        this.toast(format!("Restored from {label}"), false, cx);
                    }
                    Some((_, Err(err))) => {
                        // The live tree is untouched by a refused restore,
                        // but reload so the pages show exactly what survived.
                        this.toast(format!("Restore failed: {err}"), true, cx);
                        cx.emit(PageEvent::Refresh);
                    }
                    None => {}
                }
            });
        })
        .detach();
    }

    /// Drop this page's transient state after a restore replaced the
    /// whole database behind the UI (5.3): an armed Undo or a half-filled
    /// import panel would commit the old database's ids and categories
    /// into the restored one. `Shell`'s `reset_pages_after_restore` calls
    /// this on every page entity, then reloads.
    pub(super) fn reset_after_restore(&mut self, cx: &mut Context<Self>) {
        self.confirm_undo_import = None;
        self.import = None;
        cx.notify();
    }

    /// Undo an import from the history: the first click arms the button,
    /// the second runs the undo (ui-conventions, *Interaction*).
    pub(super) fn undo_import(
        &mut self,
        import_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 5.3 review fix: no writes while an export/restore is in flight —
        // the armed id names a row of the database being replaced.
        if self.writes_blocked.get() {
            return;
        }
        if self.confirm_undo_import != Some(import_id) {
            self.confirm_undo_import = Some(import_id);
            self.history_table.update(cx, |t, _| {
                t.delegate_mut().confirm_id = Some(import_id);
            });
            cx.notify();
            return;
        }
        self.confirm_undo_import = None;
        let Some(account_id) = self
            .import_history
            .iter()
            .find(|e| e.id == import_id)
            .map(|e| e.account_id)
        else {
            cx.notify();
            return;
        };
        let db = self.db.clone();
        let csv_root = self.csv_root.clone();
        // 3.64: detached — the undo's result must always be applied.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db(&db, move |c| {
                // 3.70: name the import the user clicked; if the history
                // went stale the DB refuses instead of undoing another file.
                let undone = undo_last_import(c, account_id, import_id)?;
                let csv_error = match &undone {
                    Some(u) => {
                        let years: Vec<i32> = u.affected_years.iter().copied().collect();
                        financi_db::master_csv::rewrite_years(c, &csv_root, account_id, &years)
                            .err()
                            .map(|e| e.to_string())
                    }
                    None => None,
                };
                Ok::<_, financi_db::DbError>((undone, csv_error))
            })
            .await;
            let _ =
                this.update_in(cx, |this, _window, cx| {
                    match result {
                    Ok((Some(u), None)) => this.toast(
                        format!("Undid import of {}: removed {} rows", u.file_name, u.removed),
                        false,
                        cx,
                    ),
                    // The undo landed but the master CSV did not: the
                    // message is the same, flagged as an error.
                    Ok((Some(u), Some(e))) => this.toast(
                        format!(
                            "Undid import of {}: removed {} rows (master CSV update failed: {e})",
                            u.file_name, u.removed
                        ),
                        true,
                        cx,
                    ),
                    Ok((None, _)) => {
                        this.toast("This account has no imports to undo.".into(), false, cx);
                    }
                    Err(e) => this.toast(e, true, cx),
                }
                    cx.emit(PageEvent::Refresh);
                });
        })
        .detach();
        cx.notify();
    }
}

impl Render for ImportsPage {
    /// The Imports page (3.62), on the shared design system (3.89): the
    /// header's file actions, the import panel while a file is open, and
    /// the history table. 3.79: the page's own key context, so Escape is
    /// *this* page's [`Cancel`] (`ui::init` binds it per context); the
    /// root takes focus when the page is shown.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 3.79: focusing the root when the page is shown waits for the end
        // of the frame so its element exists first (same pattern as the
        // Rules list, `rules_focus_pending`).
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        // The page exposes every file action (3.7): the native menu may be
        // absent (Linux), so Import, Undo, Export and Restore live here.
        // 3.32: each button carries its Lucide icon left of the label, and
        // no ellipsis — the action runs straight away, any confirmation is
        // the button's own armed state, not a hidden dialog.
        let latest_undo_id = self.import_history.first().map(|e| e.id);
        let undo_label =
            if self.confirm_undo_import.is_some() && self.confirm_undo_import == latest_undo_id {
                "Click again to undo"
            } else {
                "Undo"
            };
        // 3.89: the shared page header; every button keeps its own
        // `imports:header:` test selector.
        let actions = vec![
            Button::new("pick-file")
                .label("Import CSV")
                .icon(IconName::FileUp)
                .primary()
                .debug_selector(|| {
                    format!("imports:header:{}:{}", "Import CSV", "icons/file-up.svg")
                })
                .on_click(cx.listener(|this, _, window, cx| this.pick_file(window, cx)))
                .into_any_element(),
            Button::new("undo-last-import")
                .label(undo_label)
                .icon(IconName::Undo2)
                .disabled(latest_undo_id.is_none())
                .debug_selector(move || {
                    format!("imports:header:{}:{}", undo_label, "icons/undo-2.svg")
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.undo_last_import(window, cx);
                }))
                .into_any_element(),
            Button::new("export-data")
                .label("Export")
                .icon(IconName::Download)
                // 3.64: busy while an export or restore runs.
                .loading(self.exporting)
                .disabled(self.exporting || self.restoring)
                .debug_selector(|| format!("imports:header:{}:{}", "Export", "icons/download.svg"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.export_data(window, cx);
                }))
                .into_any_element(),
            Button::new("restore-backup")
                .label("Restore")
                .icon(IconName::ArchiveRestore)
                .loading(self.restoring)
                .disabled(self.exporting || self.restoring)
                .debug_selector(|| {
                    format!(
                        "imports:header:{}:{}",
                        "Restore", "icons/archive-restore.svg"
                    )
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.restore_backup(window, cx);
                }))
                .into_any_element(),
        ];
        v_flex()
            // 3.79: the page's own key context, so Escape is *this* page's
            // Cancel (`ui::init` binds it per context); the root takes
            // focus when the page is shown.
            .track_focus(&self.focus)
            .key_context("Imports")
            .on_action(cx.listener(|this, _: &Cancel, _, cx| {
                // Close the armed Undo confirmation (3.79, *Interaction*:
                // Escape closes transient UI); with nothing armed Escape
                // means nothing here and propagates.
                if this.confirm_undo_import.take().is_some() {
                    this.history_table
                        .update(cx, |t, _| t.delegate_mut().confirm_id = None);
                    cx.notify();
                } else {
                    cx.propagate();
                }
            }))
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(page_header(
                cx,
                "Imports",
                format!("{} imports", self.import_history.len()),
                actions,
            ))
            .children(self.import.as_ref().map(|(p, _)| p.clone()))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .debug_selector(|| "history:container".into())
                    // 3.86: the column plan comes from this container's
                    // own measured width, reported by the probe (no
                    // window-width arithmetic).
                    .child(bounds_probe(cx.entity().downgrade(), |this, w, cx| {
                        this.set_history_width(w, cx)
                    }))
                    .child(DataTable::new(&self.history_table).stripe(false)),
            )
            .into_any_element()
    }
}
