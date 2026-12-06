//! The dashboard dock's saved layout (3.101, 020): store what the user
//! made of the rows, restore it at launch, and put the default back on
//! demand.
//!
//! The arrangement lives in the `settings` table under
//! [`DASHBOARD_LAYOUT`] as the JSON [`encode_layout`] produces:
//! `{version: LAYOUT_VERSION, rows: [{height, panels, sizes}]}` — one
//! entry per row, `height` its measured height (`null` while the rows
//! still flex to the viewport), `panels` its groups left to right (a
//! lone panel is its name; a tab group is a `{tabs: [names], active}`
//! object), and `sizes` the row's split slot widths (`null` when the
//! row is a single group). `decode_layout` turns that back into the
//! gpui-base tree `DockArea::load` takes; the row heights ride in as
//! the stack's slot sizes, which the deferred `apply_row_resize` fold
//! adopts into `dock_row_heights`. The page owns the timing: the
//! dock's `DockEvent::LayoutChanged` subscription calls
//! [`DashboardState::schedule_layout_save`] (a 500 ms debounce, the
//! 3.56 search pattern — one task field, latest wins), and the dock's
//! first paint calls [`DashboardState::start_layout_restore`], which
//! reads the stored JSON through the worker and loads it before the
//! page ever blocks on it.
//!
//! A stored layout is *usable* only if it parses, carries a readable
//! version, and names exactly the four panels — gpui-base's `load`
//! turns an unknown name into an invisible placeholder, so a layout
//! from a future build (or hand-edited) is rejected whole and the
//! default two rows shown instead, once, on stderr. Version 1 — the
//! pre-020 2×2 tree dump — is the exception that converts: its
//! vertical split already *is* the row stack, so the tree is kept and
//! only its row sizes are zeroed, flexing the rows again.
//!
//! Saves resolve every height from `dock_row_heights` (the scroller's
//! truth), so what lands in the database is what is on screen; a
//! restore's own `load` and the start-up `set_center(default)` emit
//! `LayoutChanged` too, which is why saves stay gated until the
//! restore read has resolved.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::dock::{
    DockArea, DockAreaState, DockPlacement, PaneNode, PaneRef, PanelBuildContext, PanelInfo,
    PanelState, PanelView, register_panel,
};

use super::dock::default_layout;
use super::panels::DashboardPanels;
use super::*;

/// The layout schema version written into every stored layout: the row
/// format (020). Bump it when the panel set or the row model changes
/// shape: stored layouts carrying an unreadable version fall back to
/// the default (3.101). Version 1 — the pre-020 2×2 tree — is decoded
/// by conversion, not rejection. Version 3 adds the Forecast panel
/// (026): stored four-panel layouts fall back to the default.
pub(in crate::ui) const LAYOUT_VERSION: usize = 3;

/// The five panels a usable stored layout must name exactly once — the
/// [`Panel::panel_name`](gpui_kit::base::dock::Panel::panel_name)s of
/// [`DashboardPanels`]. Must stay sorted.
const PANEL_NAMES: [&str; 5] = ["chart", "forecast", "stacked", "summary", "table"];

/// The names gpui-base gives its container nodes in a dump; anything
/// else in the tree is a panel leaf. (The crate's own constants are
/// `pub(crate)`, so this mirrors them — see its `state_convert`.)
const CONTAINER_NAMES: [&str; 2] = ["StackPanel", "TabPanel"];

/// How long after the last `LayoutChanged` the save runs: a divider
/// drag emits an event per settle; one write should follow the drag.
pub(in crate::ui) const LAYOUT_SAVE_DELAY: Duration = Duration::from_millis(500);

/// Serialize the live dock into the stored row format. `row_heights`
/// is the page's `dock_row_heights` — the scroller's truth, empty while
/// the rows still flex — so a save always writes what is on screen.
/// Serialization can only fail on a non-UTF-8 panel name, in which
/// case there is nothing worth storing.
pub(in crate::ui) fn encode_layout(
    dock: &DockArea,
    row_heights: &[Pixels],
    cx: &App,
) -> Option<String> {
    let tree = dock.layout(DockPlacement::Center)?;
    let root = tree.root();
    let rows = match root.kind() {
        PaneRef::Split {
            axis: Axis::Vertical,
            children,
            ..
        } => children
            .iter()
            .enumerate()
            .map(|(ix, row)| encode_row(row, row_heights.get(ix).copied(), dock, cx))
            .collect::<Vec<_>>(),
        // A dock the row stack collapsed (every panel in one group):
        // a single flex row.
        _ => vec![encode_row(root, row_heights.first().copied(), dock, cx)],
    };
    serde_json::to_string(&serde_json::json!({ "version": LAYOUT_VERSION, "rows": rows })).ok()
}

/// One row: its groups and slot widths, plus the saved height. A row
/// is normally a horizontal split of tab groups; a content-edge drop
/// can nest another split inside, and its leaves flatten into the
/// row — the stored model is rows, not 2-D nests.
fn encode_row(
    node: &PaneNode,
    height: Option<Pixels>,
    area: &DockArea,
    cx: &App,
) -> serde_json::Value {
    let split = matches!(node.kind(), PaneRef::Split { .. });
    let mut panels = Vec::new();
    let mut widths = Vec::new();
    encode_groups(node, None, area, cx, &mut panels, &mut widths);
    serde_json::json!({
        "height": height.map(f32::from),
        "panels": panels,
        // A row of one group has no split of its own.
        "sizes": if split { serde_json::Value::Array(widths) } else { serde_json::Value::Null },
    })
}

/// The group entries `node` expands to, with each group's split slot
/// width alongside (a nested split contributes its own inner widths,
/// so `panels` and `widths` stay parallel).
fn encode_groups(
    node: &PaneNode,
    slot: Option<f32>,
    area: &DockArea,
    cx: &App,
    panels: &mut Vec<serde_json::Value>,
    widths: &mut Vec<serde_json::Value>,
) {
    match node.kind() {
        PaneRef::Tabs {
            panels: members,
            active_ix,
        } => {
            let names = members
                .iter()
                .filter_map(|p| area.panel(*p).map(|v| v.panel_name(cx).to_string()))
                .collect::<Vec<_>>();
            if names.len() == 1 {
                panels.push(serde_json::json!(names[0]));
            } else {
                panels.push(serde_json::json!({ "tabs": names, "active": active_ix }));
            }
            widths.push(slot.map_or(serde_json::Value::Null, |s| s.into()));
        }
        PaneRef::Split {
            children, sizes, ..
        } => {
            for (ix, child) in children.iter().enumerate() {
                let inner = sizes.get(ix).copied().flatten().map(f32::from);
                encode_groups(child, inner, area, cx, panels, widths);
            }
        }
    }
}

/// Parse a stored layout, rejecting everything the dock should not try
/// to load: bad JSON, an unreadable version, or a layout whose panels
/// are not exactly the four current panels (unknown, missing or
/// duplicated names — a layout a Reset or a future build cannot be
/// trusted with). Version 1 is not rejected: the old 2×2 tree converts
/// into rows — flexed, so the scroller starts from the viewport.
pub(in crate::ui) fn decode_layout(json: &str) -> Option<DockAreaState> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = value.get("version").and_then(serde_json::Value::as_u64)?;
    let center = if version == LAYOUT_VERSION as u64 {
        decode_rows(&value)?
    } else if version == 1 {
        decode_version_one(&value)?
    } else {
        return None;
    };
    let mut names: Vec<&str> = Vec::new();
    collect_leaf_names(&center, &mut names);
    names.sort_unstable();
    (names == PANEL_NAMES).then_some(DockAreaState {
        version: Some(LAYOUT_VERSION),
        center,
        left_dock: None,
        right_dock: None,
        bottom_dock: None,
    })
}

/// The stored rows, rebuilt as the dock tree: a vertical `StackPanel`
/// of rows — its slot sizes the saved heights, `null` (or absent)
/// flexing the row — and each row a horizontal `StackPanel` of tab
/// groups, or the group alone. `0.0` is gpui-base's own sentinel for
/// an unmeasured slot.
fn decode_rows(value: &serde_json::Value) -> Option<PanelState> {
    let rows = value.get("rows")?.as_array()?;
    if rows.is_empty() {
        return None;
    }
    let mut heights = Vec::with_capacity(rows.len());
    let mut children = Vec::with_capacity(rows.len());
    for row in rows {
        let groups = row.get("panels")?.as_array()?;
        if groups.is_empty() {
            return None;
        }
        heights.push(px(size(row, "height")));
        let groups = groups
            .iter()
            .map(decode_group)
            .collect::<Option<Vec<_>>>()?;
        let widths = row.get("sizes").and_then(serde_json::Value::as_array);
        children.push(if groups.len() == 1 {
            groups.into_iter().next().expect("one group")
        } else {
            let n = groups.len();
            PanelState {
                panel_name: "StackPanel".into(),
                children: groups,
                info: PanelInfo::stack(
                    (0..n)
                        .map(|ix| {
                            px(widths
                                .and_then(|w| w.get(ix))
                                .and_then(serde_json::Value::as_f64)
                                .map(|v| v as f32)
                                .unwrap_or(0.))
                        })
                        .collect(),
                    Axis::Horizontal,
                ),
            }
        });
    }
    Some(PanelState {
        panel_name: "StackPanel".into(),
        children,
        info: PanelInfo::stack(heights, Axis::Vertical),
    })
}

/// One stored group: a bare panel name, or `{tabs: [names], active}`.
fn decode_group(group: &serde_json::Value) -> Option<PanelState> {
    let (names, active) = match group {
        serde_json::Value::String(name) => (vec![name.clone()], 0usize),
        _ => {
            let names = group
                .get("tabs")?
                .as_array()?
                .iter()
                .map(|n| n.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()?;
            let active = group
                .get("active")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as usize;
            (names, active)
        }
    };
    if names.is_empty() {
        return None;
    }
    Some(PanelState {
        panel_name: "TabPanel".into(),
        children: names.iter().map(|n| PanelState::new(n.as_str())).collect(),
        info: PanelInfo::tabs(active.min(names.len() - 1)),
    })
}

/// Version 1: the 2×2 tree dump 3.101 stored. Its vertical split
/// already is the row stack, so the tree is kept — the arrangement
/// converts — and only its row sizes are flexed (the fixed pixels were
/// measured in a pre-scroller viewport).
fn decode_version_one(value: &serde_json::Value) -> Option<PanelState> {
    let mut state: DockAreaState = serde_json::from_value(value.clone()).ok()?;
    if let PanelInfo::Stack { sizes, axis: 1 } = &mut state.center.info {
        *sizes = vec![px(0.); sizes.len()];
    }
    Some(state.center)
}

/// A stored pixel size: `null` (and any non-number) is flex, `0.0`.
fn size(row: &serde_json::Value, key: &str) -> f32 {
    row.get(key)
        .and_then(serde_json::Value::as_f64)
        .map(|v| v as f32)
        .unwrap_or(0.)
}

/// The panel-leaf names below `node`, skipping container nodes.
pub(in crate::ui) fn collect_leaf_names<'a>(node: &'a PanelState, into: &mut Vec<&'a str>) {
    if !CONTAINER_NAMES.contains(&node.panel_name.as_str()) {
        into.push(&node.panel_name);
        return;
    }
    for child in &node.children {
        collect_leaf_names(child, into);
    }
}

/// Register the five dashboard panels so `DockArea::load` can rebuild
/// the tree from a dump. Each builder hands back the page's *own* panel
/// entities — a restored dashboard shows the live state, not clones —
/// so the closures capture the handles the dock was built with. The
/// registry is global and re-registration overwrites, which makes this
/// safe to call on every dock creation (there is one per app).
pub(in crate::ui::dashboard) fn register_dock_panels(panels: &DashboardPanels, cx: &mut App) {
    let chart = panels.chart.clone();
    register_panel(
        cx,
        "chart",
        move |_: PanelBuildContext, _: &mut Window, _: &mut App| {
            Arc::new(chart.clone()) as Arc<dyn PanelView>
        },
    );
    let forecast = panels.forecast.clone();
    register_panel(
        cx,
        "forecast",
        move |_: PanelBuildContext, _: &mut Window, _: &mut App| {
            Arc::new(forecast.clone()) as Arc<dyn PanelView>
        },
    );
    let stacked = panels.stacked.clone();
    register_panel(
        cx,
        "stacked",
        move |_: PanelBuildContext, _: &mut Window, _: &mut App| {
            Arc::new(stacked.clone()) as Arc<dyn PanelView>
        },
    );
    let summary = panels.summary.clone();
    register_panel(
        cx,
        "summary",
        move |_: PanelBuildContext, _: &mut Window, _: &mut App| {
            Arc::new(summary.clone()) as Arc<dyn PanelView>
        },
    );
    let table = panels.table.clone();
    register_panel(
        cx,
        "table",
        move |_: PanelBuildContext, _: &mut Window, _: &mut App| {
            Arc::new(table.clone()) as Arc<dyn PanelView>
        },
    );
}

impl DashboardState {
    /// Read the stored layout through the worker and apply it once it
    /// lands (3.101). Called from the dock's first paint; the page
    /// never blocks — the default 2×2 is on screen until (or unless)
    /// the read resolves. A layout that is unusable, and any failed
    /// read, leave the default in place; the gate for the saves lifts
    /// either way, so the user's next edit is what gets written.
    pub(in crate::ui::dashboard) fn start_layout_restore(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layout_restore_gen += 1;
        let restore_gen = self.layout_restore_gen;
        let db = self.db.clone();
        // Detached: the read must run to the end (it lifts the save
        // gate), and the generation check drops it if it is stale.
        cx.spawn_in(window, async move |this, cx| {
            let stored = db
                .call_read(|conn| settings::dashboard_layout(conn))
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten();
            let _ = this.update_in(cx, move |this, window, cx| {
                // A Reset while this read was in flight wins: this read
                // describes the pre-reset world, so drop it (the gate
                // still lifts, on the reset's own terms).
                if this.layout_restore_gen == restore_gen {
                    this.apply_stored_layout(stored.as_deref(), window, cx);
                }
            });
        })
        .detach();
    }

    /// Put the stored layout on screen, or keep the default and say why
    /// once (stderr; the app has no log sink). Then lift the save gate.
    fn apply_stored_layout(
        &mut self,
        stored: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(json) = stored {
            match decode_layout(json) {
                Some(state) => {
                    if let Some(dock) = &self.dock {
                        dock.update(cx, |dock, cx| {
                            let _ = dock.load(state, window, cx);
                        });
                    }
                }
                None => {
                    eprintln!("financi: stored dashboard layout is unusable, using the default");
                }
            }
        }
        self.layout_ready = true;
    }

    /// The dock's `LayoutChanged` subscription calls this. One task
    /// field, replaced per event: a burst of events (a drag) leaves a
    /// single save 500 ms after the last one, and the save dumps the
    /// tree *then*, so what lands in the database is what is on screen.
    /// Gated until the start-up restore has resolved (see
    /// [`Self::start_layout_restore`]).
    pub(in crate::ui::dashboard) fn schedule_layout_save(&mut self, cx: &mut Context<Self>) {
        if !self.layout_ready {
            return;
        }
        let db = self.db.clone();
        self.layout_save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LAYOUT_SAVE_DELAY).await;
            let json = this
                .read_with(cx, |this, cx| {
                    // 5.3: refuse writes while an export/restore owns the
                    // database; the layout is not worth racing one.
                    if this.writes_blocked.get() {
                        return None;
                    }
                    let dock = this.dock.as_ref()?.read(cx);
                    encode_layout(dock, &this.dock_row_heights, cx)
                })
                .ok()
                .flatten();
            let Some(json) = json else { return };
            // The writer thread (writes never go to the reader), FIFO:
            // an older queued save can never land after a newer one.
            let _ = on_db(&db, move |conn| settings::set_dashboard_layout(conn, &json)).await;
        }));
    }

    /// Reset the dashboard layout (3.101): put the default 2×2 back on
    /// screen and save it, so the reset survives a restart. Reached
    /// from the filter row's icon button and *View ▸ Reset dashboard
    /// layout*. `set_center` emits `LayoutChanged`, which schedules the
    /// save; lifting the gate first is what makes that save happen even
    /// if the click lands before the start-up restore resolved (the
    /// generation bump drops that restore instead of letting it paint
    /// over the reset).
    pub(in crate::ui) fn reset_dock_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(dock), Some(panels)) = (self.dock.clone(), self.dock_panels.clone()) else {
            return; // no dock yet — the default is already what shows.
        };
        self.layout_restore_gen += 1;
        self.layout_ready = true;
        // 3.102: the row heights go back to the flex halves too — the
        // scroller's content height follows.
        self.dock_row_heights.clear();
        dock.update(cx, |dock, cx| {
            dock.set_center(default_layout(&panels), window, cx);
        });
    }
}
