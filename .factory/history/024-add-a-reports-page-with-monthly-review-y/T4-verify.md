Verdict: PASS

## AC check
- AC5: ✅ `summary_delta_column_compares_last_year` (tests/dashboard/summary.rs:698) drives the real path — Options popover checkbox click on/off — against seeded 2026 + 2025 data and asserts per-row Δ cents, amount string and `+100%` pct (Food 1050, Transport/Uncat 0, Income 221000, Spend 1050, Net 219950, all independently recomputable from the seed), plus header paints only while on and `prior_summary` clears on toggle-off. Prior fetch reuses `view_filter.clone()` + same `narrow` (load.rs:223-233), so accounts/transfers/search/toggles carry over. `prior_year` uses `checked_sub_months` (leap-safe). Prior-map keys mirror the view's keys exactly (income/spend/net by position — `monthly_summary` always appends those three, views.rs:660-676 — else category id / `uncat`), so lookups can't mismatch. Danger colour is `cents > 0` on spend rows only, correct given summary totals are positive-spend (views.rs test: food.total == 4000).
- AC6: ✅ Δ column documented in docs/ui-conventions.md (Options list + the 110 px pinned column block, ~:347/:422); the Reports page itself is documented at :606 (earlier task of item 24).

Constraints: pinned Δ cell built outside the month window like `total_cell`, header cell after Total, scrollbar inset widened by `DELTA_W + 8.` only when shown; prior fetch only when on (one extra query in the same trip); empty-accounts early return is Δ-aware (`prior: None`, no fetch). Focused tests pass (`factory test crates/financi/src/ui/tests/dashboard/summary.rs`, 41s).

## Findings
- [nit] `crates/financi/src/ui/dashboard/load.rs:248-253`: doc comment claims "the fallback never fires in practice", but the AllTime preset's `from` is 0001-01-01, where `checked_sub_months` returns `None` and the fallback does fire. Behaviour is benign (open range stays open; `to` → 9998-12-31 holds no data), but the visible result is that with "All time" + vs last year every row reads Δ $0.00 / +0% — "no change", which is misleading rather than "not applicable". Scenario: AllTime preset, toggle on → all-zero Δ column. Fix: fix the comment, and consider suppressing the Δ column (or the option) for AllTime.
- [nit] `crates/financi/src/ui/tests/dashboard/summary.rs:717`: "no prior-year fetch" off-state is only asserted via `prior_summary.is_none()` (true by construction when off); the `query_log` hook used by reloads.rs could assert `monthly_summary_prior_year` never appears while off.
- [nit] Packet budget ~140 changed lines; commit is +369/−13 (≈216 excluding the 152-line test). Content stays inside the packet — no scope creep, just an under-estimate.

No blocking issues: values, key matching, colour rule, pinning and load plumbing all check out against the surrounding code.
