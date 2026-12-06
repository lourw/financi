//! The dashboard's panel entities (3.97): each panel of the page is its
//! own entity so it can subscribe to just the [`DashboardChanges`] it
//! paints from, keep its own measured-bounds probes and debug selectors
//! (`panel:chart`, `panel:stacked`, `panel:summary`, `panel:table`), and
//! — the point of the split — mount as a `PanelView` in the 3.100 dock.
//! The render methods stay on [`DashboardState`]: the panel entities own
//! a handle and a subscription, nothing else, so there is no entity
//! cycle (the page owns the panels; the panels own the state).

use super::*;

pub(in crate::ui) mod chart;
pub(in crate::ui) mod forecast;
pub(in crate::ui) mod stacked;
pub(in crate::ui) mod summary;
mod table;

pub(super) use self::{
    chart::ChartPanel, forecast::ForecastPanel, stacked::StackedPanel, summary::SummaryPanel,
    table::TablePanel,
};

/// The page's five panel entities (3.97, Forecast added in 026), built
/// once beside the state and mounted by
/// [`DashboardState::render_dashboard`]. `Clone` holds only `Entity`
/// handles (3.101: the state stashes a clone for the layout reset, the
/// dock holds the rest).
#[derive(Clone)]
pub(super) struct DashboardPanels {
    pub(super) chart: Entity<ChartPanel>,
    pub(super) forecast: Entity<ForecastPanel>,
    pub(super) stacked: Entity<StackedPanel>,
    pub(super) summary: Entity<SummaryPanel>,
    pub(super) table: Entity<TablePanel>,
}

impl DashboardPanels {
    pub(super) fn new(state: &Entity<DashboardState>, cx: &mut App) -> Self {
        Self {
            chart: cx.new(|cx| ChartPanel::new(state.clone(), cx)),
            forecast: cx.new(|cx| ForecastPanel::new(state.clone(), cx)),
            stacked: cx.new(|cx| StackedPanel::new(state.clone(), cx)),
            summary: cx.new(|cx| SummaryPanel::new(state.clone(), cx)),
            table: cx.new(|cx| TablePanel::new(state.clone(), cx)),
        }
    }
}
