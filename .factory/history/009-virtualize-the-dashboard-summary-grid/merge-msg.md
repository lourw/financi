Build only the visible rows and month columns of the dashboard
Summary grid (plus overscan) instead of the full grid, so a 20-year
range stays inside the 16 ms frame budget while pinned labels, shared
horizontal scroll, scrollbars and click-to-select behave as before.

A #[cfg(test)] per-frame cell counter proves windowing (240 months
build a window, not rows x 240 cells); an ignored release perf test
wheels the 20-year grid and a debug-frame test guards a 1-year
scroll at x10 budgets.
