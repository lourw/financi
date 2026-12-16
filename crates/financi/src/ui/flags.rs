//! The Flags page (v1.2 AC6/AC7): open flags in one [`DataList`] grouped
//! by kind, with optimistic *Dismiss* / *Looks right* row actions and a
//! *Show dismissed* toggle, plus the collapsible AC9 *Flag rules*
//! section editing the detection settings. The page renders from the
//! `Catalog` snapshot (`snap.flags`, every status), so the toggle costs no
//! query and the sidebar pill reads the same snapshot the page does.

use std::collections::HashSet;

use financi_db::FlagRow;
use financi_db::flag_rules::{
    self, FlagRule, NewFlagRule, create_flag_rule, delete_flag_rule, set_flag_rule_enabled,
};
use financi_db::flags::{
    BUILTIN_KINDS, DEFAULT_FEE_KEYWORDS, DEFAULT_LARGE_MULTIPLE, FEE_KEYWORDS_KEY,
    LARGE_MULTIPLE_KEY, builtin_flag_enabled, rescan_flag_rule, set_builtin_flag_enabled,
};

use super::*;
use crate::ui::page::{Cancel, PageEntity, PageEvent, watch_catalog};
use crate::ui::widgets::*;

/// The kind groups in list order (AC6): `(kind, header title)`. The
/// group's index is its stable [`DataItem::Group`] id.
const KINDS: [(&str, &str); 3] = [
    ("large", "Unusually large"),
    ("new_merchant", "New merchant"),
    ("fx_fee", "FX and fees"),
];

/// What the *Flag rules* section's opening read returns: the two
/// threshold drafts, the built-in kinds' on/off state (036) and the
/// custom rules (037).
type SectionLoad = (Option<String>, Option<String>, [bool; 3], Vec<FlagRule>);

/// The Flags page: one collapsible group per kind over the flags that
/// status filter keeps (open always, dismissed behind the toggle,
/// confirmed never). Dismiss / Looks right remove the row in the click's
/// frame (the 3.84 optimistic pattern) and write through `on_db` — flag
/// writes are not undo-journaled (022), so the toasts pass `undo: None`.
pub(super) struct FlagsPage {
    db: DbWorker,
    /// The shared data model (3.78); `apply` reads the flag list off its
    /// snapshot, never a query of its own.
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
    /// The flag rows, every status, newest first — minus optimistic
    /// removals awaiting their write.
    pub(super) flags: Vec<FlagRow>,
    /// AC7: *Show dismissed*. Survives `apply`; it only filters.
    show_dismissed: bool,
    /// Kind groups whose rows are hidden (the list's chevrons).
    collapsed: HashSet<i64>,
    /// Keeps the list's scroll position across re-renders.
    scroll: VirtualListScrollHandle,
    /// AC9: the *Flag rules* section, collapsed until opened.
    thresholds_open: bool,
    /// Whether the stored settings have seeded the draft inputs (the
    /// read rides the section's first opening, not launch).
    thresholds_loaded: bool,
    /// Draft "Large multiple"; seeded from settings, saved back on demand.
    pub(super) threshold_multiple: Entity<InputState>,
    /// Draft "Fee keywords" (comma list), same round-trip.
    pub(super) threshold_keywords: Entity<InputState>,
    /// 036 AC2: draft on/off state of the three built-in kinds, in
    /// [`KINDS`] order; seeded with the settings read, saved on demand.
    pub(super) builtin_on: [bool; 3],
    /// 037 AC1: the custom rules under the built-ins — loaded when the
    /// section opens and refetched on every rule write — and the rule the
    /// two-click **Delete** is armed for (first click).
    pub(super) rules: Vec<FlagRule>,
    armed_delete: Option<i64>,
    /// 037 AC2: the *New flag* form — **New flag** opens it, **Add flag**
    /// creates the rule and rescans history. The draft inputs, the
    /// optional sub-category pick (the shared picker; no selection means
    /// "Any category") and the inline error line.
    new_rule_open: bool,
    pub(super) new_rule_name: Entity<InputState>,
    pub(super) new_rule_amount: Entity<InputState>,
    pub(super) new_rule_merchant: Entity<InputState>,
    pub(super) new_rule_category: Entity<SelectState<SubChoices>>,
    new_rule_error: Option<String>,
}

impl EventEmitter<PageEvent> for FlagsPage {}

impl PageEntity for FlagsPage {
    /// The list follows flag detection (which rides imports and the full
    /// reload) and the flag status writes.
    const DEPENDS: Domains = Domains::FLAGS;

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
        self.flags = self.catalog.read(cx).snap.flags.clone();
    }
}

impl FlagsPage {
    pub(super) fn new(
        db: DbWorker,
        writes_blocked: Rc<Cell<bool>>,
        catalog: &Entity<Catalog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _catalog = watch_catalog(catalog, cx);
        let threshold_multiple = cx.new(|cx| InputState::new(window, cx).placeholder("3"));
        let threshold_keywords = cx.new(|cx| InputState::new(window, cx));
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
            flags: Vec::new(),
            show_dismissed: false,
            collapsed: HashSet::new(),
            scroll: VirtualListScrollHandle::new(),
            thresholds_open: false,
            thresholds_loaded: false,
            threshold_multiple,
            threshold_keywords,
            builtin_on: [true; 3],
            rules: Vec::new(),
            armed_delete: None,
            new_rule_open: false,
            new_rule_name: cx.new(|cx| InputState::new(window, cx).placeholder("Name")),
            new_rule_amount: cx.new(|cx| InputState::new(window, cx).placeholder("500")),
            new_rule_merchant: cx.new(|cx| InputState::new(window, cx).placeholder("amzn")),
            // The shared grouped sub-category items land on every form
            // opening; empty until then (the Rules page's new-picker shape).
            new_rule_category: cx.new(|cx| {
                SelectState::new(SubChoices::new(Rc::new(vec![])), None, window, cx)
                    .searchable(true)
            }),
            new_rule_error: None,
        }
    }

    /// The write behind both row actions: set a flag's status.
    /// Optimistic (3.84, like the queue's categorize) — the row leaves
    /// the page's own list in the click's frame and, if the write fails,
    /// returns at its index. Flag writes are not undo-journaled (022),
    /// so this is `on_db`, never `on_db_undoable`.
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
        let (verb, ok_toast) = if status == "dismissed" {
            ("dismiss", "Dismissed.")
        } else {
            ("confirm", "Confirmed.")
        };
        // The paint: remember where the row was so a failure can put it
        // back (unless a reload has meanwhile brought it back).
        let at = self.flags.iter().position(|f| f.id == id);
        let undo = at.map(|index| (index, self.flags.remove(index)));
        let db = self.db.clone();
        // 3.64: detached — a later action must not cancel this write's
        // continuation and swallow its refresh.
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db(&db, move |c| set_flag_status(c, id, status)).await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok(()) => this.toast(ok_toast, false, cx),
                    Err(e) => {
                        if let Some((index, row)) = undo
                            && !this.flags.iter().any(|f| f.id == id)
                        {
                            let at = index.min(this.flags.len());
                            this.flags.insert(at, row);
                        }
                        this.toast(&format!("Could not {verb}: {e}"), true, cx);
                    }
                }
                // The pill counts open flags off the snapshot, so every
                // outcome reloads the flags section.
                cx.emit(PageEvent::Changed(Domains::FLAGS));
                cx.notify();
            });
        })
        .detach();
    }

    /// Feedback goes to the shell's toast stack (a page never owns
    /// window chrome); flag writes have no Undo, so `undo: None`.
    fn toast(&mut self, message: &str, error: bool, cx: &mut Context<Self>) {
        cx.emit(PageEvent::Toast {
            message: message.to_string(),
            error,
            undo: None,
        });
    }

    /// Show or hide one kind group's rows — the group header's chevron
    /// calls this through the [`DataList`] toggle.
    fn toggle_group(&mut self, id: i64, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.collapsed.remove(&id) {
            self.collapsed.insert(id);
        }
        cx.notify();
    }

    /// Open or close the AC9 section; the first opening seeds the drafts
    /// from `settings` (detection reads those rows per run, so this page
    /// is their only editor) — launch itself stays free of the read.
    fn toggle_thresholds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.thresholds_open = !self.thresholds_open;
        if self.thresholds_open && !self.thresholds_loaded {
            let (m_state, k_state, db) = (
                self.threshold_multiple.clone(),
                self.threshold_keywords.clone(),
                self.db.clone(),
            );
            cx.spawn_in(window, async move |this, cx| {
                let loaded = on_db(&db, |c| -> financi_db::Result<SectionLoad> {
                    let mut builtin = [true; 3];
                    for (i, kind) in BUILTIN_KINDS.iter().enumerate() {
                        builtin[i] = builtin_flag_enabled(c, kind)?;
                    }
                    Ok((
                        settings::get(c, LARGE_MULTIPLE_KEY)?,
                        settings::get(c, FEE_KEYWORDS_KEY)?,
                        builtin,
                        flag_rules::list_flag_rules(c)?,
                    ))
                })
                .await;
                // A failed read leaves `loaded` false, so reopening retries.
                let Ok((multiple, keywords, builtin, rules)) = loaded else {
                    return;
                };
                let _ = this.update_in(cx, |this, window, cx| {
                    this.thresholds_loaded = true;
                    this.builtin_on = builtin;
                    this.rules = rules;
                    let m = multiple.unwrap_or_else(|| DEFAULT_LARGE_MULTIPLE.to_string());
                    let k = keywords.unwrap_or_else(|| DEFAULT_FEE_KEYWORDS.to_string());
                    m_state.update(cx, |i, cx| i.set_value(&m, window, cx));
                    k_state.update(cx, |i, cx| i.set_value(&k, window, cx));
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// AC9: the section's **Save** — write both thresholds to `settings`,
    /// where the *next* detection run (an import commit) reads them.
    /// Nothing is re-detected here: flags already recorded stand whatever
    /// the thresholds say now.
    fn save_thresholds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let multiple = self.threshold_multiple.read(cx).value().trim().to_string();
        let keywords = self.threshold_keywords.read(cx).value().trim().to_string();
        let Ok(multiple) = multiple.parse::<f64>() else {
            self.toast("Enter a multiple greater than 0.", true, cx);
            return;
        };
        if !(multiple > 0.0 && multiple.is_finite()) {
            self.toast("Enter a multiple greater than 0.", true, cx);
            return;
        }
        let builtin = self.builtin_on;
        let db = self.db.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = on_db(&db, move |c| -> financi_db::Result<()> {
                settings::set(c, LARGE_MULTIPLE_KEY, &multiple.to_string())?;
                settings::set(c, FEE_KEYWORDS_KEY, &keywords)?;
                for (kind, on) in BUILTIN_KINDS.iter().zip(builtin) {
                    set_builtin_flag_enabled(c, kind, on)?;
                }
                Ok(())
            })
            .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match result {
                    Ok(()) => this.toast("Thresholds saved.", false, cx),
                    Err(e) => this.toast(&format!("Could not save thresholds: {e}"), true, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 037 AC1: the custom-rule writes are write-through (no Save): the
    /// switch's `set_flag_rule_enabled` (`Some`) or the two-click **Delete**'s
    /// `delete_flag_rule` (`None`) — its flags cascade with it, so deleting
    /// also emits `Changed(FLAGS)` for the list and the sidebar pill. The
    /// same job refetches the list so the section shows what the DB holds.
    fn write_rule(
        &mut self,
        id: i64,
        on: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.writes_blocked.get() {
            return;
        }
        let db = self.db.clone();
        cx.spawn_in(window, async move |this, cx| {
            let wrote = on_db(&db, move |c| -> financi_db::Result<Vec<FlagRule>> {
                match on {
                    Some(on) => set_flag_rule_enabled(c, id, on)?,
                    None => delete_flag_rule(c, id)?,
                }
                flag_rules::list_flag_rules(c)
            })
            .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                match wrote {
                    Ok(rules) => {
                        this.rules = rules;
                        if on.is_none() {
                            cx.emit(PageEvent::Changed(Domains::FLAGS));
                        }
                    }
                    Err(e) => this.toast(&format!("Could not update flag rule: {e}"), true, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 037 AC1: the two-click **Delete** (the categories page's
    /// confirm-label pattern): the first click arms, the second writes.
    fn delete_rule(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self.armed_delete != Some(id) {
            self.armed_delete = Some(id);
            cx.notify();
            return;
        }
        self.armed_delete = None;
        self.write_rule(id, None, window, cx);
    }

    /// 037 AC2: **New flag** opens the inline form, feeding the shared
    /// picker the catalog's current grouped items (the page holds no live
    /// picker, so this is where the `Rc` lands — fresh every opening).
    fn open_new_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_rule_open = true;
        self.new_rule_error = None;
        let items = self.catalog.read(cx).cat_choices();
        self.new_rule_category
            .update(cx, |s, cx| s.set_items(SubChoices::new(items), window, cx));
        cx.notify();
    }

    /// 037 AC2: **Add flag** — the amount is dollars parsed by the bank-
    /// CSV money parser (`"500"`, `"500.5"`, `"$1,200"` → cents); an
    /// unparsable or non-positive value shows the error and keeps the
    /// form. Otherwise one job creates the rule, rescans history with it
    /// and refetches the list; success closes the form, clears the drafts,
    /// toasts the created count and reloads the flags list and pill.
    fn add_new_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.writes_blocked.get() {
            return;
        }
        let name = self.new_rule_name.read(cx).value().trim().to_string();
        let amount = self.new_rule_amount.read(cx).value().trim().to_string();
        let merchant = self.new_rule_merchant.read(cx).value().trim().to_string();
        let category_id = self.new_rule_category.read(cx).selected_value().copied();
        let Some(min_amount_cents) = financi_core::parse::cents(&amount).filter(|c| *c > 0) else {
            self.new_rule_error = Some("Enter an amount above 0".into());
            cx.notify();
            return;
        };
        let rule = NewFlagRule {
            name,
            min_amount_cents,
            category_id,
            merchant_pattern: (!merchant.is_empty()).then_some(merchant),
            account_id: None,
        };
        let db = self.db.clone();
        cx.spawn_in(window, async move |this, cx| {
            let added = on_db(
                &db,
                move |c| -> financi_db::Result<(Vec<FlagRule>, usize)> {
                    let id = create_flag_rule(c, &rule)?;
                    let flagged = rescan_flag_rule(c, id)?;
                    Ok((flag_rules::list_flag_rules(c)?, flagged))
                },
            )
            .await;
            let _ = this.update_in(cx, |this, window, cx| match added {
                Ok((rules, n)) => {
                    this.rules = rules;
                    this.new_rule_open = false;
                    this.new_rule_error = None;
                    for field in [
                        &this.new_rule_name,
                        &this.new_rule_amount,
                        &this.new_rule_merchant,
                    ] {
                        field.update(cx, |i, cx| i.set_value("", window, cx));
                    }
                    this.new_rule_category
                        .update(cx, |s, cx| s.set_selected_index(None, window, cx));
                    this.toast(&format!("Flagged {n} transactions"), false, cx);
                    cx.emit(PageEvent::Changed(Domains::FLAGS));
                }
                // A duplicate name (or blank name) reads under the form;
                // the inputs stay for the retry.
                Err(e) => this.new_rule_error = Some(e.to_string()),
            });
        })
        .detach();
    }

    /// 037 AC1: a rule summary's category part — the name looked up in
    /// the catalog snapshot's tree; `None` omits the part.
    fn category_name(nodes: &[CategoryNode], id: i64) -> Option<String> {
        nodes.iter().find_map(|n| {
            if n.id == id {
                Some(n.name.clone())
            } else {
                Self::category_name(&n.children, id)
            }
        })
    }

    /// The collapsible *Flag rules* section (036 AC2): a chevron row over
    /// one row per built-in kind — a [`Switch`], the name, a muted one-liner,
    /// and the threshold input on the kinds that have one ("Large multiple"
    /// 120 px on *Unusually large*, "Fee keywords" flexing on *FX and
    /// fees*) — then right-aligned **Save**.
    fn thresholds_section(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let head = div()
            .id("flags-thresholds-head")
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .cursor_pointer()
            .debug_selector(|| "flags:thresholds".to_string())
            .child(Icon::new(if self.thresholds_open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            }))
            .child("Flag rules")
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_thresholds(window, cx);
            }));
        let page = cx.entity();
        // One built-in rule row: switch (in a probe div — the queue's
        // regex-switch pattern), name, muted description, optional input.
        let rule_row = |i: usize,
                        kind: &'static str,
                        title: &'static str,
                        desc: &'static str,
                        input: Option<AnyElement>| {
            h_flex()
                .w_full()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .debug_selector(move || format!("flags:builtin:{kind}"))
                        .child(
                            Switch::new(format!("flags-builtin-{kind}"))
                                .checked(self.builtin_on[i])
                                .on_click({
                                    let page = page.clone();
                                    move |on: &bool, _window, cx| {
                                        let on = *on;
                                        page.update(cx, |this, cx| {
                                            this.builtin_on[i] = on;
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                )
                .child(div().text_sm().child(title))
                .child(div().text_xs().text_color(muted).child(desc))
                .when_some(input, |r, el| r.child(el))
        };
        let multiple = v_flex()
            .w(px(120.))
            .gap_1()
            .child(field_label(muted, "Large multiple"))
            .child(
                div()
                    .debug_selector(|| "flags:thresholds-multiple".to_string())
                    .child(Input::new(&self.threshold_multiple)),
            )
            .into_any_element();
        let keywords = v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(field_label(muted, "Fee keywords"))
            .child(
                div()
                    .w_full()
                    .debug_selector(|| "flags:thresholds-keywords".to_string())
                    .child(Input::new(&self.threshold_keywords)),
            )
            .into_any_element();
        let save = div().w_full().flex().justify_end().child(
            Button::new("flags-thresholds-save")
                .label("Save")
                .primary()
                .flex_shrink_0()
                .debug_selector(|| "flags:thresholds-save".to_string())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.save_thresholds(window, cx);
                })),
        );
        // 037 AC1: the custom rules under the built-ins — a write-at-once
        // switch, the name, a muted condition summary (parts only when
        // set) and a two-click Delete (the categories page's wording).
        let tree = self.catalog.read(cx).snap.tree.clone();
        let custom: Vec<(i64, String, String, bool, bool)> = self
            .rules
            .iter()
            .map(|r| {
                let mut parts = vec![format!("Over {}", flow::money(r.min_amount_cents))];
                if let Some(n) = r
                    .category_id
                    .and_then(|cid| Self::category_name(&tree, cid))
                {
                    parts.push(n);
                }
                if let Some(p) = &r.merchant_pattern {
                    parts.push(format!("merchant contains \"{p}\""));
                }
                let armed = self.armed_delete == Some(r.id);
                (r.id, r.name.clone(), parts.join(" · "), r.enabled, armed)
            })
            .collect();
        let custom_rows = custom.into_iter().map(|(id, name, summary, on, armed)| {
            h_flex()
                .w_full()
                .items_center()
                .gap_3()
                .debug_selector(move || format!("flags:rule:{id}"))
                .child(
                    div()
                        .debug_selector(move || format!("flags:rule-switch:{id}"))
                        .child(
                            Switch::new(format!("flags-rule-switch-{id}"))
                                .checked(on)
                                .on_click({
                                    let page = page.clone();
                                    move |on: &bool, window: &mut Window, cx| {
                                        let on = *on;
                                        page.update(cx, |this, cx| {
                                            this.write_rule(id, Some(on), window, cx);
                                        });
                                    }
                                }),
                        ),
                )
                .child(div().text_sm().child(name))
                .child(div().text_xs().text_color(muted).child(summary))
                .child(
                    Button::new(format!("flags-rule-delete-{id}"))
                        .label(if armed {
                            "Click again to delete"
                        } else {
                            "Delete"
                        })
                        .ghost()
                        .xsmall()
                        .flex_shrink_0()
                        .debug_selector(move || format!("flags:rule-delete:{id}"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.delete_rule(id, window, cx);
                        })),
                )
        });
        // 037 AC2: **New flag** opens the inline create form (name, "Amount
        // over" in dollars, the shared sub-category picker with an "Any
        // category…" placeholder, "Merchant contains"); a failed add reads
        // its error line under the form.
        let new_button = div().w_full().flex().child(
            Button::new("flags-new-rule")
                .label("New flag")
                .xsmall()
                .debug_selector(|| "flags:new-rule".to_string())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_new_rule(window, cx);
                })),
        );
        let new_form = inline_form(cx)
            .debug_selector(|| "flags:new-rule-form".to_string())
            .child(
                v_flex()
                    .w(px(180.))
                    .gap_1()
                    .child(field_label(muted, "Name"))
                    .child(
                        div()
                            .w_full()
                            .debug_selector(|| "flags:new-rule-name".to_string())
                            .child(Input::new(&self.new_rule_name)),
                    ),
            )
            .child(
                v_flex()
                    .w(px(110.))
                    .gap_1()
                    .child(field_label(muted, "Amount over"))
                    .child(
                        div()
                            .w_full()
                            .debug_selector(|| "flags:new-rule-amount".to_string())
                            .child(Input::new(&self.new_rule_amount)),
                    ),
            )
            .child(
                v_flex()
                    .w(px(160.))
                    .gap_1()
                    .child(field_label(muted, "Category"))
                    .child(
                        div()
                            .w_full()
                            .debug_selector(|| "flags:new-rule-category".to_string())
                            .child(
                                Select::new(&self.new_rule_category)
                                    .menu_width(self.catalog.read(cx).cat_menu_width())
                                    .placeholder("Any category…"),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(field_label(muted, "Merchant contains"))
                    .child(
                        div()
                            .w_full()
                            .debug_selector(|| "flags:new-rule-merchant".to_string())
                            .child(Input::new(&self.new_rule_merchant)),
                    ),
            )
            .child(
                Button::new("flags-new-rule-cancel")
                    .label("Cancel")
                    .debug_selector(|| "flags:new-rule-cancel".to_string())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.new_rule_open = false;
                        this.new_rule_error = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("flags-new-rule-add")
                    .label("Add flag")
                    .primary()
                    .flex_shrink_0()
                    .debug_selector(|| "flags:new-rule-add".to_string())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_new_rule(window, cx);
                    })),
            );
        let new_error = self.new_rule_error.clone().map(|e| {
            div()
                .text_sm()
                .text_color(cx.theme().danger)
                .debug_selector(|| "flags:new-rule-error".to_string())
                .child(e)
        });
        v_flex()
            .w_full()
            .gap_2()
            .child(head)
            .when(self.thresholds_open, |s| {
                s.child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .child(rule_row(
                            0,
                            "large",
                            "Unusually large",
                            "Charges well above the usual",
                            Some(multiple),
                        ))
                        .child(rule_row(
                            1,
                            "new_merchant",
                            "New merchant",
                            "A merchant's first charge",
                            None,
                        ))
                        .child(rule_row(
                            2,
                            "fx_fee",
                            "FX and fees",
                            "Foreign use and fee keywords",
                            Some(keywords),
                        ))
                        .children(custom_rows)
                        .child(new_button)
                        .when(self.new_rule_open, |s| s.child(new_form))
                        .children(new_error)
                        .child(save),
                )
            })
            .into_any_element()
    }

    /// The flags the list shows: open always, dismissed only with the
    /// toggle, confirmed never (AC7 — a local filter, no query).
    fn visible_rows(&self) -> Vec<FlagRow> {
        self.flags
            .iter()
            .filter(|f| f.status == "open" || (self.show_dismissed && f.status == "dismissed"))
            .cloned()
            .collect()
    }

    /// The one `DataList`: a header per non-empty kind, in `KINDS`
    /// order, then one per custom rule name (036 AC1), over each
    /// group's rows — Date, Merchant, Amount, and the detection
    /// detail muted as Reason.
    fn flags_list(&mut self, rows: Vec<FlagRow>, cx: &mut Context<Self>) -> AnyElement {
        // One flat row list for the cells and actions to index, and the
        // list's lines: a group header per non-empty kind followed by
        // its rows unless the group is collapsed.
        let mut shown: Vec<FlagRow> = Vec::new();
        let mut items: Vec<DataItem> = Vec::new();
        for (gi, (kind, title)) in KINDS.iter().enumerate() {
            let group: Vec<&FlagRow> = rows.iter().filter(|f| f.kind == *kind).collect();
            if group.is_empty() {
                continue;
            }
            let collapsed = self.collapsed.contains(&(gi as i64));
            items.push(DataItem::Group {
                id: gi as i64,
                collapsed,
                name: (*title).into(),
                count: Some(flow::count(group.len() as i64).into()),
                selector: format!("flags:group:{kind}"),
            });
            if !collapsed {
                for f in group {
                    shown.push(f.clone());
                    items.push(DataItem::Row {
                        id: shown.len() - 1,
                        selected: false,
                        selector: format!("flags:row:{}", f.id),
                    });
                }
            }
        }
        // Custom flags (036 AC1): one group per rule name after the
        // built-ins, rules ordered by name (case-insensitive).
        let mut rule_names: Vec<&str> = rows
            .iter()
            .filter(|f| f.kind == "custom")
            .filter_map(|f| f.rule_name.as_deref())
            .collect();
        rule_names.sort_by_key(|n| n.to_lowercase());
        rule_names.dedup();
        for (i, name) in rule_names.iter().enumerate() {
            let group: Vec<&FlagRow> = rows
                .iter()
                .filter(|f| f.kind == "custom" && f.rule_name.as_deref() == Some(name))
                .collect();
            let id = (KINDS.len() + i) as i64;
            let collapsed = self.collapsed.contains(&id);
            items.push(DataItem::Group {
                id,
                collapsed,
                name: (*name).into(),
                count: Some(flow::count(group.len() as i64).into()),
                selector: format!("flags:group:rule:{name}"),
            });
            if collapsed {
                continue;
            }
            for f in group {
                shown.push(f.clone());
                items.push(DataItem::Row {
                    id: shown.len() - 1,
                    selected: false,
                    selector: format!("flags:row:{}", f.id),
                });
            }
        }
        let muted = cx.theme().muted_foreground;
        let columns = vec![
            DataCol::new("Date", Col::Fixed(110.), ColAlign::Left),
            DataCol::new("Merchant", Col::Flex, ColAlign::Left),
            DataCol::new("Amount", Col::Fixed(120.), ColAlign::Right),
            DataCol::new("Reason", Col::Flex, ColAlign::Left),
        ];
        let shown = Rc::new(shown);
        let list = DataList::new(cx.entity(), columns, items)
            .cells({
                let shown = shown.clone();
                move |_, item, _measuring, _, _| match item {
                    DataItem::Row { id, .. } => {
                        let f = &shown[*id];
                        vec![
                            div().child(f.posted_date.clone()).into_any_element().into(),
                            // Merchant and Reason are text cells: the
                            // list ellipsizes them and attaches the
                            // full-text tooltip (3.89 review).
                            ListCell::text(f.merchant.clone().unwrap_or_default()),
                            div()
                                .child(flow::money(f.amount_cents))
                                .into_any_element()
                                .into(),
                            div()
                                .text_color(muted)
                                .child(f.detail.clone().unwrap_or_default())
                                .into_any_element()
                                .into(),
                        ]
                    }
                    DataItem::Group { .. } => Vec::new(),
                }
            })
            .scroll(self.scroll.clone())
            .heading_selectors("flags")
            .selector("flags:list")
            .toggle(|this, id, window, cx| this.toggle_group(id, window, cx))
            .actions(170., move |_, item, _, cx| match item {
                DataItem::Row { id, .. } => {
                    let id = shown[*id].id;
                    vec![
                        Button::new(SharedString::from(format!("flags-dismiss-{id}")))
                            .label("Dismiss")
                            .ghost()
                            .xsmall()
                            .debug_selector(move || format!("flags:dismiss:{id}"))
                            .tooltip("Dismiss this flag")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_status(id, "dismissed", window, cx);
                            }))
                            .into_any_element(),
                        Button::new(SharedString::from(format!("flags-confirm-{id}")))
                            .label("Looks right")
                            .ghost()
                            .xsmall()
                            .debug_selector(move || format!("flags:confirm:{id}"))
                            .tooltip("Keep the flag out of the review list")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_status(id, "confirmed", window, cx);
                            }))
                            .into_any_element(),
                    ]
                }
                DataItem::Group { .. } => Vec::new(),
            });
        panel(cx, false).child(list).into_any_element()
    }
}

impl Render for FlagsPage {
    /// The Flags page (AC6/AC7/AC9): header with the open count and the
    /// *Show dismissed* toggle, one panel holding the grouped list, the
    /// empty state, and the *Flag rules* section under them. No
    /// banner (ui-conventions, *Pages*, D8); the sidebar pill carries the
    /// count too.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Focusing the root when the page is shown waits for the end of
        // the frame so its element exists first.
        if self.focus_pending {
            self.focus_pending = false;
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let muted = cx.theme().muted_foreground;
        // The pill's number: open flags, whatever the toggle shows.
        let open = self.flags.iter().filter(|f| f.status == "open").count();
        let rows = self.visible_rows();
        let body: AnyElement = if rows.is_empty() {
            panel(cx, false)
                .child(
                    div()
                        .debug_selector(|| "flags:empty".to_string())
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(muted)
                        .child("No flags yet."),
                )
                .into_any_element()
        } else {
            self.flags_list(rows, cx)
        };
        let page = cx.entity();
        // The Switch carries no selector, so a probe div holds it (the
        // queue's regex-switch pattern).
        let toggle = div()
            .debug_selector(|| "flags:show-dismissed".to_string())
            .child(
                Switch::new("flags-show-dismissed")
                    .label("Show dismissed")
                    .checked(self.show_dismissed)
                    .on_click(move |on: &bool, _window, cx| {
                        let on = *on;
                        page.update(cx, |this, cx| {
                            this.show_dismissed = on;
                            cx.notify();
                        });
                    }),
            );
        // The page's own key context, so Escape is *this* page's Cancel
        // (`ui::init` binds it per context); the root takes focus when
        // the page is shown.
        v_flex()
            .track_focus(&self.focus)
            .key_context("Flags")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| {
                // Nothing armed and no transient UI on this page; the
                // binding exists so the page owns Escape.
                cx.propagate();
            }))
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(page_header(
                cx,
                "Flags",
                format!("{} to review", flow::count(open as i64)),
                vec![toggle.into_any_element()],
            ))
            .child(body)
            .child(self.thresholds_section(cx))
            .into_any_element()
    }
}
