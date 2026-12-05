//! 3.78: the shared data model. A write reloads exactly the sections its
//! domains touch — asserted through the query-count hook (`query_log`),
//! which every catalog reload names as it runs its queries — and a page
//! switch reloads nothing at all.

use super::dashboard::dash;
use super::*;
use crate::ui::dashboard::DashboardChanges;

/// The names recorded since the last `clear`. The query log exists only
/// in debug builds (3.77), so its callers here are gated the same way.
#[cfg(debug_assertions)]
fn logged(cx: &App, shell: &Entity<Shell>) -> Vec<String> {
    shell.read(cx).db.query_log().names()
}

/// A real rule edit — Edit on the fixture rule, a new pattern, Save —
/// reloads the rules and their use counts, the dashboard's rows, chart
/// and summary, the category counts and the queue (a re-run of the rules
/// can move unlocked rows), but never the Imports history or the open
/// transfer reviews: no rule edit touches either.
#[cfg(debug_assertions)]
#[gpui::test]
fn a_rule_edit_reloads_only_the_sections_it_touches(cx: &mut TestAppContext) {
    let (handle, shell, rule, _first, _second) = open_rule_fixture(cx);
    start_rule_edit(cx, handle, &shell, rule);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.rules_page.update(cx, |p, cx| {
                p.rule_edit_pattern.update(cx, |i, cx| {
                    i.set_value("COFFEE EDITED", window, cx);
                })
            });
        });
    });
    // Forget the launch load and the editor's opening preview; count
    // only what the save itself reloads.
    shell.update(cx, |s, _| s.db.query_log().clear());
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.rules_page
                .update(cx, |p, cx| p.save_rule_edit(window, cx))
        });
    });
    wait_idle(cx, &shell);
    // 3.82: the dashboard was hidden behind the editor while the save
    // reloaded its domains; its one load is deferred to the visit, so
    // show it and let that query land before reading the log.
    shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx));
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    for expected in [
        "list_rules",
        "list_transactions_page",
        "dashboard",
        "sidebar_counts",
        "uncategorized_by_merchant",
        "list_categories",
        "transaction_counts",
    ] {
        assert!(
            names.contains(&expected.to_string()),
            "a rule edit must reload {expected}; ran {names:?}"
        );
    }
    for forbidden in [
        "list_imports",
        "list_transfer_reviews",
        "list_accounts",
        // 3.55: the save carries the use counts its re-apply counted, so
        // the reload must not scan for them again.
        "rule_use_stats",
        // 3.56: the dashboard's one load replaced the separate chart and
        // summary queries at the top level.
        "spend_by_category",
        "monthly_summary",
    ] {
        assert!(
            !names.contains(&forbidden.to_string()),
            "a rule edit must not reload {forbidden}; ran {names:?}"
        );
    }
}

/// The full reload — what launch and the import / undo / restore flows
/// run — still loads every section: the ten catalog queries, including
/// the history and the reviews the partial reloads leave alone, plus the
/// dashboard's own load alongside (3.56).
#[cfg(debug_assertions)]
#[gpui::test]
fn a_full_reload_loads_every_section(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        seed_rule_fixture(c);
    });
    wait_idle(cx, &shell);
    shell.update(cx, |s, _| s.db.query_log().clear());
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| s.refresh(window, cx));
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    for expected in [
        "list_accounts",
        "list_categories",
        "transaction_counts",
        "list_rules",
        "rule_use_stats",
        "sidebar_counts",
        "uncategorized_by_merchant",
        "list_transfer_reviews",
        "list_imports",
        "list_flags",
        "list_transactions_page",
        "dashboard",
    ] {
        assert!(
            names.contains(&expected.to_string()),
            "the full reload must run {expected}; ran {names:?}"
        );
    }
}

/// 3.78 review fix, reproduced — and 3.56 keeps the invariant: the full
/// reload runs on the writer queue and the keyed dashboard load on the
/// reader queue, with no ordering between the two (worker.rs). A full
/// reload dispatched first can land *after* the user's newer filter
/// change — and must keep the screen showing the user's rows: since 3.56
/// the full reload carries no rows at all, so the rows the keyed load
/// left are the rows that stay. The in-memory test databases (one FIFO
/// queue) can never invert, so this drives the inversion over a file DB —
/// real reader thread — with the writer held by `block_worker` to delay
/// the full reload's landing.
#[gpui::test]
fn a_full_reload_superseded_mid_flight_keeps_the_newer_rows(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_on_file(cx, |conn| {
        let acct = create_account(conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'seed.csv', '2026-11-08', X'00', 'utf-8', 0, 'lf', 0, 3)",
            [acct],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        for line in 0..3 {
            seed_txn(
                conn,
                import,
                acct,
                line,
                "2026-11-05",
                -1_000,
                "COFFEE STAND",
            );
        }
    });
    wait_idle(cx, &shell);
    cx.update(|cx| assert_eq!(dash(cx, &shell).read(cx).row_count, 3));
    // Hold the writer thread, then start the full reload: it waits behind
    // the blocker, its filters snapshotted at dispatch (no search yet).
    let blocker = block_worker(cx, &shell);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| s.refresh(window, cx));
    });
    // The user searches while the writer is held: the keyed reload runs on
    // the idle reader and the table shows the user's (empty) result.
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.apply_search("no such merchant", window, cx));
    });
    wait_until(cx, "the search's reload lands", |cx| {
        dash(cx, &shell).read(cx).row_count == 0
    });
    // Release the writer: the full reload runs now and lands late with the
    // three rows its stale filter returned.
    drop(blocker);
    wait_idle(cx, &shell);
    cx.update(|cx| {
        assert_eq!(
            dash(cx, &shell).read(cx).row_count,
            0,
            "a superseded full reload resurrected rows the user's search removed"
        );
    });
}

/// Switching pages reads only what is already loaded: not one query
/// leaves the shell (3.78's page-switch invariant).
#[cfg(debug_assertions)]
#[gpui::test]
fn switching_pages_issues_no_queries(cx: &mut TestAppContext) {
    let (_handle, shell) = open_shell(cx, |c| {
        seed_rule_fixture(c);
    });
    wait_idle(cx, &shell);
    shell.update(cx, |s, _| s.db.query_log().clear());
    cx.update(|cx| {
        shell.update(cx, |s, cx| {
            s.go_page(Page::Categories, cx);
            s.go_page(Page::Imports, cx);
            s.go_page(Page::Dashboard, cx);
        });
    });
    cx.run_until_parked();
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert!(names.is_empty(), "a page switch issued queries: {names:?}");
}

/// 3.85: the derived caches (compiled rules, palette indices, rule
/// labels) rebuild when a reload lands the sections they derive from and
/// never on a repaint: a repaint rebuilds nothing, a categories reload
/// leaves the rules caches alone, and a rules reload leaves the colours
/// alone.
#[gpui::test]
fn caches_rebuild_only_when_their_inputs_change(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |_conn| {});
    wait_idle(cx, &shell);
    let counts = |cx: &mut TestAppContext| -> (usize, usize, usize) {
        cx.update(|cx| shell.read(cx).catalog.read(cx).cache_rebuilds.get())
    };
    let (r0, c0, l0) = counts(cx);
    assert!(
        r0 >= 1 && c0 >= 1 && l0 >= 1,
        "the launch load built every cache ({r0}, {c0}, {l0})"
    );
    // An unrelated change report and a real repaint rebuild nothing: the
    // caches live in `merge`, not in a render path. MEASURED repaints
    // every dashboard panel and invalidates no cache.
    with_window(cx, handle, |_window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.changed(DashboardChanges::MEASURED, cx));
    });
    draw_frame(cx, handle);
    assert_eq!(counts(cx), (r0, c0, l0), "a repaint rebuilt something");
    // A categories reload rebuilds the colours and the labels, never the
    // compiled rules.
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.changed(
                crate::ui::catalog::Domains::single(crate::ui::catalog::Domain::Categories),
                window,
                cx,
            )
        });
    });
    wait_idle(cx, &shell);
    let (r1, c1, l1) = counts(cx);
    assert_eq!(r1, r0, "a categories reload recompiled the rules");
    assert!(
        c1 > c0 && l1 > l0,
        "the categories reload rebuilt colours and labels ({c0}->{c1}, {l0}->{l1})"
    );
    // A rules reload rebuilds the compiled rules and the labels, never
    // the colours.
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.changed(
                crate::ui::catalog::Domains::single(crate::ui::catalog::Domain::Rules),
                window,
                cx,
            )
        });
    });
    wait_idle(cx, &shell);
    let (r2, c2, l2) = counts(cx);
    assert!(
        r2 > r1 && l2 > l1,
        "the rules reload rebuilt rules and labels ({r1}->{r2}, {l1}->{l2})"
    );
    assert_eq!(c2, c1, "a rules reload rebuilt the palette map");
}

/// v1.2 flags T3 (AC5): `Domains::ALL` — what import, undo import and
/// restore report — must cover the new `Flags` domain, or flags an import
/// just created would stay invisible to the shared state until some later
/// unrelated write happened to dirty it.
#[test]
fn the_full_reload_covers_the_flags_domain() {
    use crate::ui::catalog::{Domain, Domains};
    assert!(
        Domains::ALL.contains(Domain::Flags),
        "Domains::ALL must include the Flags domain"
    );
}
