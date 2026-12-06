//! The Dashboard page: filters, chart, summary, the transactions table
//! and its row menu (3.62).
//!
//! The page lives in these sub-modules (H3, a pure split along the seams
//! the 3.82 extraction left): [`state`] (the shared state entity: fields,
//! construction, lifecycle, 3.97), [`entity`] (the thin view entity that
//! renders it and owns the panels), [`load`] (the filter state and the
//! one keyed load), [`actions`] (the
//! filter controls and row actions), [`render`] (the `Render` impl),
//! [`table`] (the table delegate and row menu) and [`view`] (the chart and
//! summary view types). The `use` below keeps every `dashboard::` path
//! resolving as before; the panel entities and their render methods live
//! in [`panels`] (3.97) and the filter popovers in the sibling
//! [`crate::ui::dashboard_filters`].

use self::panels::stacked::MonthStack;
use super::*;

mod actions;
pub(in crate::ui) mod dock;
pub(in crate::ui) mod dock_layout;
mod entity;
mod load;
pub(super) mod panels;
mod render;
mod state;
mod table;
mod view;

// The `allow` covers the paths the UI tests reach through `ui` (the row
// menu, the job body, the layout constants): the bin build never names
// them, but every `dashboard::` path stays resolvable (H3).
pub(super) use self::entity::DashboardPage;
#[allow(unused_imports)] // `DashboardFilter` alone is test-used (via
// `ui::…`); `DashboardData` and `load_dashboard` are named inside `load`
// only and re-exported just to keep their `dashboard::` paths resolving
pub(super) use self::load::{DashboardData, DashboardFilter, load_dashboard};
#[allow(unused_imports)] // used by the panels and the page
pub(super) use self::state::{DashboardChanges, DashboardEvent, DashboardState};
pub(super) use self::table::{LoadMoreFn, RowEditorFn, ShowRuleFn, UnpairFn};
#[allow(unused_imports)] // used by tests via `ui::…`
pub use self::table::{
    RowEditorKind, RowMenuItem, RowShowRule, TxTable, row_menu_items, row_show_rule,
};
#[allow(unused_imports)] // used by tests via `ui::…`
pub(super) use self::view::{
    ChartRow, DashboardBody, LegendSelection, SummaryDelta, SummaryRowKind, SummaryRowView,
    TX_FIXED_W, tx_flex_widths,
};

// 017 T4: the test clock pin, in its own group so the import sort above
// never moves it (the UI tests reach it through `ui::dashboard::pin_today`).
#[cfg(all(debug_assertions, test))]
#[allow(unused_imports)]
pub(super) use self::state::pin_today;
