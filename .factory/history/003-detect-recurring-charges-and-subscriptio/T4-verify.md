Verdict: PASS

## AC check
- AC5: ✅ `rows_and_total_match` asserts the list paints, both series rows render by id, cadence labels (Monthly/Yearly), and the exact header-summary selector `recurring:summary:2 subscriptions · -$302.50 a year` plus model-level Σ yearly_cost_cents == -30250 (AC4 math). `tags_show` asserts price-up/stopped tags on the right series and their absence on the flat monthly. All five DataList columns exist (recurring.rs:303-307).
- AC6: ✅ `ignore_hides_and_survives_rerun`: hover-revealed Ignore click removes the row from the page's list in the click's frame (optimistic, would fail on reload-only removal), DB status is `ignored` after re-running `detect_recurring`, `list_recurring` excludes it, and it stays hidden across `refresh` while the other series is untouched. Confirm button implemented (recurring.rs:396, set_status handles both verbs) but see nit.
- AC7: ✅ `click_lists_charges`: no charges panel before click; click lists each of the 4 member charges by id under the list; second click closes (focused == None).

## Runs
- `factory test crates/financi/src/ui/tests/recurring.rs` PASS (37s) — script runs the whole financi package suite, so the selector-pattern walk, page-switch test and catalog widening were exercised on this commit too.
- `factory test crates/financi/src/ui/tests/catalog.rs` PASS; `factory test crates/financi-db/src/recurring.rs` PASS; `factory test crates/financi-db/src/seed.rs` PASS (whole lib, includes `seed_detects_the_two_subscriptions`, seed.rs:846).
- `factory gate --item 3 --task 4` → GATE: PASS (format/lint/test reported cached; both changed packages' suites were run live above, unchanged packages carry over). `cargo fmt --all` not runnable in this verifier's shell; the gate's format check covers it.

## Findings
- [nit] `crates/financi/src/ui/tests/recurring.rs:258`: AC6 names "Ignore / Confirm" but only Ignore is exercised; the Confirm write path (`set_status(.., "confirm")`, recurring.rs:396) shares the tested code but has no direct test. Scenario: a regression flipping the confirm verb/status would pass the suite. Fix: extend the AC6 test with one Confirm click asserting status `confirmed` and the row still listed.
- [nit] `crates/financi/src/ui/recurring.rs:305-306`: "Last charge"/"Next expected" cells render but no test asserts them by selector (only Merchant/Cadence/yearly total are pinned). Fix: one `paints` assertion per column on a known row.

No debug code, no weakened tests (the 4 UI tests + seed test all present and behavioral), catalog loader uses the `DashboardState::today()` seam (catalog.rs:824), ignored-only exclusion is SQL-side (`WHERE ?1 OR status <> 'ignored'`, financi-db/recurring.rs:212), docs/ui-conventions.md updated in the commit.
