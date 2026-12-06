## Goal
Finish the in-progress Forecast dashboard panel (AC2, AC4). The implementation is COMPLETE but uncommitted in this worktree. This is a continuation: the only known gate failure is one formatting hunk. Do not restart, rewrite, or restructure anything.

## State as of rescope (verified by running `factory gate`)
Complete, uncommitted work in the worktree:
- `crates/financi/src/ui/dashboard/panels/forecast.rs` (313 lines) — the `ForecastPanel` entity with chart + upcoming-bills list and debug selectors.
- `crates/financi/src/ui/tests/dashboard/forecast.rs` (142 lines) — `forecast_panel_shows_three_months`, `upcoming_bills_listed`; `mod forecast;` added in `ui/tests/dashboard/mod.rs`.
- Fifth-panel registration: `forecast` in `PANEL_NAMES` + `LAYOUT_VERSION` 3 (`dock_layout.rs:61`), `register_dock_panels` closure (`dock_layout.rs:315-320`), `DashboardPanels` field + construction (`panels/mod.rs:13-41`), `panel_title` → "Forecast" (`dock.rs:92`), bottom row in `default_layout` (`dock.rs:98-116`).
- Data path: `load.rs` loads `financi_db::forecast::forecast(conn, FORECAST_MONTHS, DashboardState::today())` through the DbWorker; `state.rs` exposes `forecast` on `DashboardState`.
- Existing tests updated to the five-panel default: `ui/tests/dashboard/{dock,dock_layout,layout,chart,search}.rs`, `ui/tests/mod.rs` (PAGE_NAMESPACES), `ui/tests/perf.rs`.
- `docs/ui-conventions.md` paragraphs for the panel (~:371, :448) — AC4 done.

Gate at rescope: **format FAIL** (single rustfmt hunk: the assert-message string in `crates/financi/src/ui/tests/dashboard/layout.rs` ~:760-767, `"at {w}×{h}: the forecast row is not full width..."`), **lint PASS**, **full test suite PASS**.

## Do
1. `factory fmt` — fixes the only known failure. Do not hand-wrap strings.
2. `factory gate` once, full.
3. If anything fails, fix minimally and diff-wise only. The queue-page test flaked once mid-round in the previous attempt (passed before and after); if a test that was green above fails once, re-run that test once to distinguish a flake before treating it as real. Do not "improve" the panel while you are here.
4. Leave the worktree gate-green; the full set (panel + tests + docs) lands together.

## Verify
- `factory gate` PASS.
- `factory test crates/financi/src/ui/tests/dashboard/forecast.rs` — both named tests pass.

## Constraints
- Touch nothing beyond minimal fixes needed for green. No new widgets, no menu items (View menu keeps only *Reset dashboard layout*).
- Keep element ids in the `page:thing:id` / `stacked:*`-style selector pattern already used in the panel.

## Assumptions
- DECIDED (carried from the original packet): forecast joins the default layout as its own bottom row; stored v1/v2 layouts fall back to the default on `decode_layout` — no conversion code.
