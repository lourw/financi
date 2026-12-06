Status: done
Gate: PASS (format, lint, test)

Continuation task: the panel, its data path, tests and docs were already
in the worktree uncommitted. I verified the whole set against AC2/AC4,
fixed the only gate failure (rustfmt), and re-ran the full gate.

## Changed
- `crates/financi/src/ui/tests/dashboard/layout.rs`: rustfmt's `.abs()`
  indentation in the forecast-full-width assert (the gate's one failure).
- `crates/financi/src/ui/dashboard/panels/forecast.rs`: three rustfmt
  hunks (joined `format!`, joined `.when(...)`, wrapped the
  `upcoming.iter().enumerate()` chain). Behaviour untouched.
- `crates/financi/src/ui/dashboard/dock.rs`: one rustfmt hunk joining the
  forecast `.child(...)` call.
- Inherited from the interrupted attempt and kept (verified, not
  rewritten): the new `ForecastPanel` (chart columns + *Bills in the next
  30 days* list), the fifth-panel registration (`PANEL_NAMES`,
  `LAYOUT_VERSION` 3, `register_dock_panels`, `DashboardPanels`,
  `panel_title` → "Forecast", full-width bottom row in `default_layout`),
  the data path (`load.rs` calls `financi_db::forecast::forecast(conn,
  FORECAST_MONTHS, DashboardState::today())` on every trip including the
  nothing-checked early return; `state.rs` carries `forecast`), the
  five-panel updates to the existing dock/layout/chart/search/perf tests,
  and the `docs/ui-conventions.md` paragraphs (AC4).

## Tests
- `forecast_panel_shows_three_months` in
  `crates/financi/src/ui/tests/dashboard/forecast.rs`: the panel is in the
  default dock and paints `forecast:chart` plus
  `forecast:bar|income|net:{0,1,2}`; months are 2026-11/12/2027-01 from
  the pinned today, and income, variable median and net are exact
  (320 000 / −4 200 / 320 000 − 145 000 − 4 200).
- `upcoming_bills_listed` in the same file: `forecast:bills` paints, the
  rent due 2026-11-24 is `forecast:bill:0`, and the 60-day INTERNET
  series (next 2026-12-30) is *not* listed — the 30-day window is real.
- `factory test crates/financi/src/ui/tests/dashboard/forecast.rs`: both
  named tests pass.
- `factory gate --item 26 --task 2`: PASS format, lint, test; the test log
  shows every workspace binary green (the `financi` lib binary: 473
  passed, 0 failed, 14 ignored; nothing failed anywhere).

## Follow-ups
- The packet's step 1, `factory fmt`, is not a command in this factory
  build (`factory --help` lists no fmt; `factory help agent` has only
  brief/gate/test/write). I applied rustfmt's exact output from the gate's
  format log and confirmed with `factory gate format`. The packet (or the
  skill) should name a real command.
- The third default row pushes the donut under its floor at 1200×720, so
  four `chart.rs` tests now measure at 1200×900. That is not a convention
  conflict — the 1200×720 line in `docs/ui-conventions.md` covers the
  filter/header row — but every future panel will squeeze the out-of-box
  view further. A per-row minimum height or a collapsible row is a design
  call, left out of scope here.
- AC2's "income line" is rendered as a `success` rounded marker (wider
  than the bar, floating above the stack by the income surplus) rather
  than a continuous polyline across months; the convention text says so
  explicitly. Flagging it as an interpretation, not new work.
- Cosmetic, inherited: the bills bar sets `.size_full()` then `.h(bills_h)`
  in `forecast.rs`; harmless, not touched.
