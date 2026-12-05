//! 3.57: every page reloads only what it depends on. One test per write
//! row of the table on [`crate::ui::catalog::Domain`] — driven through the
//! query-count hook, so each asserts exactly the queries the write may
//! run and none it may not — plus the two scheduling halves: a hidden
//! dirty page reloads once when next shown, and the page switch itself
//! never queries (the switch test lives in `catalog.rs`). The rule-edit
//! row is already covered there (`a_rule_edit_reloads_only_the_sections_it_touches`).
//!
//! Every test here reads the query log, which exists only in debug builds
//! (3.77), so the module compiles only there too. `cargo test --release`
//! (the 3.55 perf runs) then builds without it.
#![cfg(debug_assertions)]

use super::dashboard::dash;
use super::queue::{queue_categorize, queue_len, queue_pick, seed_queue_thousands};
use super::transfers::seed_transfer_tie;
use super::*;
use crate::ui::page::PageEntity;

/// The names the query-count hook recorded since the last `clear`.
fn logged(cx: &App, shell: &Entity<Shell>) -> Vec<String> {
    shell.read(cx).db.query_log().names()
}

/// The shared catalog sections every Transactions write reloads: the
/// category tree and its counts, the rules and their use counts, the
/// sidebar totals and the queue (a row moving can change all of them).
const SHARED_TX: [&str; 6] = [
    "list_categories",
    "transaction_counts",
    "list_rules",
    "rule_use_stats",
    "sidebar_counts",
    "uncategorized_by_merchant",
];

fn assert_logged(names: &[String], expected: &[&str], forbidden: &[&str]) {
    for e in expected {
        assert!(
            names.contains(&e.to_string()),
            "the write must reload {e}; ran {names:?}"
        );
    }
    for f in forbidden {
        assert!(
            !names.contains(&f.to_string()),
            "the write must not reload {f}; ran {names:?}"
        );
    }
}

/// The *set category* row: the dashboard stays visible, so its rows,
/// chart and summary reload alongside the shared sections Transactions
/// touches — but the Imports history and the open transfer reviews never
/// read a categorization.
#[gpui::test]
fn setting_a_row_category_reloads_only_transactions(cx: &mut TestAppContext) {
    let (handle, shell, _rule, _first, second) = open_rule_fixture(cx);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    wait_idle(cx, &shell);
    assert_eq!(cx.update(|cx| dash(cx, &shell).read(cx).row_count), 3);
    shell.update(cx, |s, _| s.db.query_log().clear());
    let txn = cx.update(|cx| table_rows(&shell, cx)[0].id);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.dashboard
                .update(cx, |d, cx| d.change_row_category(txn, second, window, cx))
        });
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    let mut expected: Vec<&str> = SHARED_TX.to_vec();
    expected.extend([
        "count_transactions_filtered",
        "list_transactions_page",
        "dashboard",
    ]);
    assert_logged(
        &names,
        &expected,
        &["list_accounts", "list_imports", "list_transfer_reviews"],
    );
}

/// The *category add / rename / move / delete* row: a new parent touches
/// Categories, Rules and Transactions — the same shared sections plus the
/// visible dashboard's own load — and nothing else.
#[gpui::test]
fn a_category_write_reloads_categories_rules_and_transactions(cx: &mut TestAppContext) {
    let (handle, shell, _rule, _first, _second) = open_rule_fixture(cx);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    wait_idle(cx, &shell);
    shell.update(cx, |s, _| s.db.query_log().clear());
    add_parent(cx, handle, &shell, "Groceries");
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    let mut expected: Vec<&str> = SHARED_TX.to_vec();
    expected.extend([
        "count_transactions_filtered",
        "list_transactions_page",
        "dashboard",
    ]);
    assert_logged(
        &names,
        &expected,
        &["list_accounts", "list_imports", "list_transfer_reviews"],
    );
}

/// The *pair / unpair / transfer review* row: on the Transfers page a
/// pairing reloads the reviews and the shared Transactions sections, but
/// never the accounts, the Imports history — and not the dashboard, which
/// is hidden behind the page and defers its one load to the visit.
#[gpui::test]
fn pairing_a_transfer_reloads_reviews_and_transactions_only(cx: &mut TestAppContext) {
    let mut ids = (0i64, 0i64, 0i64);
    let (handle, shell) = open_shell(cx, |c| ids = seed_transfer_tie(c));
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "the tie review", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 1
    });
    wait_idle(cx, &shell);
    shell.update(cx, |s, _| s.db.query_log().clear());
    let (debit, credit_a, _credit_b) = ids;
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.transfers
                .update(cx, |p, cx| p.pair_transfer(debit, credit_a, window, cx))
        });
    });
    wait_until(cx, "the review closes", |cx| {
        shell
            .read(cx)
            .transfers
            .read(cx)
            .transfer_reviews
            .is_empty()
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    let mut expected: Vec<&str> = vec!["list_transfer_reviews"];
    expected.extend(SHARED_TX);
    assert_logged(
        &names,
        &expected,
        &[
            "list_accounts",
            "list_imports",
            // The hidden dashboard defers its load to the visit.
            "dashboard",
            "count_transactions_filtered",
            "list_transactions_page",
        ],
    );
    cx.update(|cx| assert!(dash(cx, &shell).read(cx).dirty()));
}

/// The *new account (import panel)* row: creating the account writes only
/// an account, so only the account list and the sidebar counts reload —
/// the categories, rules, queue, reviews and history all stay put. The
/// panel open already switched to the Imports page (ui-conventions,
/// *Pages*), so the dashboard watches hidden and defers its own load to
/// the visit, dirty with the news.
#[gpui::test]
fn a_new_account_reloads_accounts_and_the_sidebar_only(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |_| {});
    wait_idle(cx, &shell);
    open_and_choose(cx, handle, &shell, "amex-sep-oct.csv", NEW_ACCOUNT);
    with_window(cx, handle, |window, cx| {
        let p = panel(&shell, cx);
        p.update(cx, |p, cx| {
            p.new_name.update(cx, |input, cx| {
                input.set_value("Amex Gold", window, cx);
            });
        });
    });
    wait_idle(cx, &shell);
    shell.update(cx, |s, _| s.db.query_log().clear());
    with_window(cx, handle, |window, cx| {
        let p = panel(&shell, cx);
        p.update(cx, |p, cx| p.create_account(window, cx));
    });
    wait_until(cx, "plan ready after naming", |cx| plan_ready(&shell, cx));
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert_logged(
        &names,
        &["list_accounts", "sidebar_counts"],
        &[
            "list_categories",
            "transaction_counts",
            "list_rules",
            "rule_use_stats",
            "uncategorized_by_merchant",
            "list_imports",
            "list_transfer_reviews",
            // The hidden dashboard defers its load to the visit.
            "dashboard",
            "count_transactions_filtered",
            "list_transactions_page",
        ],
    );
    cx.update(|cx| assert!(dash(cx, &shell).read(cx).dirty()));
}

/// The *import, undo import, restore* row: undoing the import is a full
/// reload — every catalog section runs. The dashboard is hidden behind
/// the Imports page, so its one load is the only thing deferred, and it
/// lands as a single query pair when the page is next shown.
#[gpui::test]
fn undoing_an_import_reloads_everything(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |_| {});
    import_demo_file(cx, handle, &shell, "amex-sep-oct.csv", "Amex Gold");
    wait_idle(cx, &shell);
    wait_until(cx, "the import in the history", |cx| {
        !shell.read(cx).imports.read(cx).import_history.is_empty()
    });
    // The import lands on the Imports page; the dashboard watches hidden.
    cx.update(|cx| assert!(!dash(cx, &shell).read(cx).visible()));
    let id = cx.update(|cx| shell.read(cx).imports.read(cx).import_history[0].id);
    shell.update(cx, |s, _| s.db.query_log().clear());
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.imports.update(cx, |p, cx| p.undo_import(id, window, cx))
        });
    });
    // Arm, then the second click really undoes.
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.imports.update(cx, |p, cx| p.undo_import(id, window, cx))
        });
    });
    wait_until(cx, "the history empties", |cx| {
        shell.read(cx).imports.read(cx).import_history.is_empty()
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert_logged(
        &names,
        &[
            "list_accounts",
            "list_categories",
            "transaction_counts",
            "list_rules",
            "rule_use_stats",
            "sidebar_counts",
            "uncategorized_by_merchant",
            "list_transfer_reviews",
            "list_imports",
        ],
        &[
            "dashboard",
            "count_transactions_filtered",
            "list_transactions_page",
        ],
    );
    // Shown again, the dirty hidden dashboard reloads — once.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert_eq!(
        names.iter().filter(|n| n.as_str() == "dashboard").count(),
        1,
        "the visit must run the dashboard's one load exactly once; ran {names:?}"
    );
    assert_eq!(
        names
            .iter()
            .filter(|n| n.as_str() == "list_transactions_page")
            .count(),
        1,
        "the visit must reload the rows exactly once; ran {names:?}"
    );
}

/// The view settings are the write that never travels through a report
/// (3.56): a search change reloads only the dashboard's rows, chart and
/// summary — not one shared section.
#[gpui::test]
fn a_view_setting_reloads_the_dashboard_rows_only(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |c| {
        seed_rule_fixture(c);
    });
    wait_idle(cx, &shell);
    wait_until(cx, "the fixture rows", |cx| {
        dash(cx, &shell).read(cx).row_count == 3
    });
    shell.update(cx, |s, _| s.db.query_log().clear());
    with_window(cx, handle, |window, cx| {
        dash(cx, &shell).update(cx, |d, cx| d.apply_search("LOCKED", window, cx));
    });
    wait_until(cx, "one row left", |cx| {
        dash(cx, &shell).read(cx).row_count == 1
    });
    let names = cx.update(|cx| logged(cx, &shell));
    assert_logged(
        &names,
        &[
            "count_transactions_filtered",
            "list_transactions_page",
            "dashboard",
        ],
        &[
            "list_accounts",
            "list_categories",
            "transaction_counts",
            "list_rules",
            "rule_use_stats",
            "sidebar_counts",
            "uncategorized_by_merchant",
            "list_imports",
            "list_transfer_reviews",
        ],
    );
}

/// A write that lands while the dashboard is hidden makes it dirty and
/// queries nothing of its; showing the page runs its one load exactly
/// once — no second reload rides along.
#[gpui::test]
fn a_dirty_hidden_dashboard_reloads_once_when_shown(cx: &mut TestAppContext) {
    let (handle, shell, _rule, _first, _second) = open_rule_fixture(cx);
    // The fixture ends on Categories; the dashboard watches from hiding.
    cx.update(|cx| assert!(!dash(cx, &shell).read(cx).visible()));
    shell.update(cx, |s, _| s.db.query_log().clear());
    add_parent(cx, handle, &shell, "Groceries");
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert!(
        !names.contains(&"dashboard".to_string())
            && !names.contains(&"list_transactions_page".to_string()),
        "a hidden dashboard must not query; ran {names:?}"
    );
    cx.update(|cx| assert!(dash(cx, &shell).read(cx).dirty()));
    shell.update(cx, |s, _| s.db.query_log().clear());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Dashboard, cx)));
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert_eq!(
        names.iter().filter(|n| n.as_str() == "dashboard").count(),
        1,
        "the visit must reload the dashboard exactly once; ran {names:?}"
    );
    assert_eq!(
        names
            .iter()
            .filter(|n| n.as_str() == "list_transactions_page")
            .count(),
        1,
        "the visit must reload the rows exactly once; ran {names:?}"
    );
    cx.update(|cx| assert!(!dash(cx, &shell).read(cx).dirty()));
}

/// The same deferral on a snapshot page: the To-categorize list applies
/// the catalog instead of querying it, so a pairing that lands while the
/// page is hidden leaves it dirty with stale rows, and showing it applies
/// the current snapshot — without running one query.
#[gpui::test]
fn a_dirty_hidden_page_applies_the_snapshot_when_shown(cx: &mut TestAppContext) {
    let mut ids = (0i64, 0i64, 0i64);
    let (handle, shell) = open_shell(cx, |c| ids = seed_transfer_tie(c));
    wait_idle(cx, &shell);
    // Visit first: the page applies, so it leaves this visit clean.
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "the queue populates", |cx| {
        !shell.read(cx).queue_view.read(cx).groups.is_empty()
    });
    cx.update(|cx| assert!(!shell.read(cx).queue_view.read(cx).dirty()));
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "the tie review", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 1
    });
    wait_idle(cx, &shell);
    let (debit, credit_a, _credit_b) = ids;
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| {
            s.transfers
                .update(cx, |p, cx| p.pair_transfer(debit, credit_a, window, cx))
        });
    });
    wait_until(cx, "the review closes", |cx| {
        shell.read(cx).catalog.read(cx).snap.reviews.is_empty()
    });
    wait_idle(cx, &shell);
    // Hidden and dirty: the page did not apply while it was away.
    cx.update(|cx| {
        let s = shell.read(cx);
        let q = s.queue_view.read(cx);
        assert!(q.dirty());
    });
    shell.update(cx, |s, _| s.db.query_log().clear());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert!(
        names.is_empty(),
        "applying the snapshot must issue no query; ran {names:?}"
    );
    cx.update(|cx| {
        let s = shell.read(cx);
        let q = s.queue_view.read(cx);
        assert!(!q.dirty(), "the visit must consume the dirty flag");
        assert_eq!(
            q.groups,
            s.catalog.read(cx).snap.queue,
            "the visit must show the current snapshot"
        );
    });
}

/// 017 AC4: a queue Categorize reloads its queue groups and takes the rule
/// use counts off the write — one query, nothing else. The other pages are
/// only dirtied: their sections reload lazily, run by the first page that
/// reads them after the categorize.
#[gpui::test]
fn categorize_reloads_only_the_queue_and_counts(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 3));
    wait_until(cx, "3 queue groups", |cx| queue_len(&shell, cx) == 3);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 3
    });
    wait_idle(cx, &shell);
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    let merchant = cx.update(|cx| {
        shell.read(cx).queue_view.read(cx).groups[0]
            .merchant
            .clone()
    });
    queue_pick(cx, handle, &shell, &merchant, child);
    assert_eq!(cx.update(|cx| shell.read(cx).uncategorized_visible), 6);

    // Count only the categorize's own write and reload.
    shell.update(cx, |s, _| s.db.query_log().clear());
    queue_categorize(cx, handle, &shell, merchant.clone());
    let gone = merchant.clone();
    let shell_snap = shell.clone();
    wait_until(cx, "the group left the queue snapshot", move |cx| {
        shell_snap
            .read(cx)
            .catalog
            .read(cx)
            .snap
            .queue
            .iter()
            .all(|g| g.merchant != gone)
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert_eq!(
        names,
        [
            "uncategorized_by_merchant".to_string(),
            // 019 T2: the suggestions ride the queue section, so the
            // reload's query pair refreshes together (AC5).
            "suggest_categories".to_string(),
        ],
        "the categorize reloads its queue section (groups and suggestions) \
         and nothing else"
    );
    // The rule-use counts rode the write: they are in the snapshot, and no
    // query ran for them (the exact log above is the proof).
    cx.update(|cx| {
        let snap = &shell.read(cx).catalog.read(cx).snap;
        assert_eq!(snap.uses.len(), 1, "one rule, one count: {:?}", snap.uses);
        assert_eq!(
            snap.uses.values().next(),
            Some(&2),
            "the group's two rows count for the new rule"
        );
        assert_eq!(snap.rule_totals.len(), 1);
    });
    // The other pages were only dirtied: the sidebar pill still shows the
    // pre-categorize count until a page runs the deferred catch-up.
    assert_eq!(cx.update(|cx| shell.read(cx).uncategorized_visible), 6);

    // Showing the Rules page runs the deferred reload — once.
    shell.update(cx, |s, _| s.db.query_log().clear());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    let pattern = merchant.clone();
    let shell_rules = shell.clone();
    wait_until(cx, "the Rules page shows the new rule", move |cx| {
        shell_rules
            .read(cx)
            .rules
            .iter()
            .any(|r| r.pattern == pattern)
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| logged(cx, &shell));
    assert_logged(
        &names,
        &[
            "list_categories",
            "transaction_counts",
            "list_rules",
            "rule_use_stats",
            "sidebar_counts",
        ],
        &[
            // The queue reloaded with the write; the visit does not repeat it.
            "uncategorized_by_merchant",
            "list_accounts",
            "list_imports",
            "list_transfer_reviews",
            "dashboard",
            "count_transactions_filtered",
            "list_transactions_page",
        ],
    );
    cx.update(|cx| {
        let s = shell.read(cx);
        assert_eq!(
            s.uncategorized_visible, 4,
            "the catch-up moved the sidebar pill"
        );
        assert!(
            !s.rules_page.read(cx).dirty(),
            "the visit consumed the dirty flag"
        );
        let id = s
            .rules
            .iter()
            .find(|r| r.pattern == merchant)
            .map(|r| r.id)
            .unwrap();
        assert_eq!(
            s.catalog.read(cx).snap.uses.get(&id).copied(),
            Some(2),
            "the new rule keeps its written count through the catch-up"
        );
    });
}

/// 017 AC4's burst: five Categorize clicks in a row. Each click's toast
/// lands with its own write, and each click's reload is its one queue
/// query — nothing else runs between the clicks (no reload storm), every
/// write's counts ride along, and the deferred catch-up is still a single
/// reload on the next page shown.
#[gpui::test]
fn five_consecutive_categorizes_reload_only_the_queue_each(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| seed_queue_thousands(conn, 5));
    wait_until(cx, "5 queue groups", |cx| queue_len(&shell, cx) == 5);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 5
    });
    wait_idle(cx, &shell);
    let child = cx.update(|cx| find_child(&shell, cx, "Groceries").unwrap());
    let merchants: Vec<String> = cx.update(|cx| {
        shell
            .read(cx)
            .queue_view
            .read(cx)
            .groups
            .iter()
            .map(|g| g.merchant.clone())
            .collect()
    });

    shell.update(cx, |s, _| s.db.query_log().clear());
    for merchant in &merchants {
        queue_pick(cx, handle, &shell, merchant, child);
        queue_categorize(cx, handle, &shell, merchant.clone());
        // The toast lands with this click's write, before the next click:
        // each click is acknowledged by its own DB completion.
        let want = format!("Categorized {merchant}");
        let shell_toast = shell.clone();
        wait_until(cx, "the click's toast", move |cx| {
            last_toast(&shell_toast, cx) == Some((want.clone(), false))
        });
        // The keyed queue reload for this click landed: the group left the
        // snapshot (the query is logged before the merge).
        let gone = merchant.clone();
        let shell_snap = shell.clone();
        wait_until(cx, "the group left the queue snapshot", move |cx| {
            shell_snap
                .read(cx)
                .catalog
                .read(cx)
                .snap
                .queue
                .iter()
                .all(|g| g.merchant != gone)
        });
    }
    wait_idle(cx, &shell);
    let names = cx.update(|cx| shell.read(cx).db.query_log().names());
    assert_eq!(
        names,
        // 019 T2: the queue section is two queries now (groups +
        // suggestions); five clicks still mean exactly five section loads.
        (0..5)
            .flat_map(|_| {
                [
                    "uncategorized_by_merchant".to_string(),
                    "suggest_categories".to_string(),
                ]
            })
            .collect::<Vec<_>>(),
        "five clicks, five queue-section reloads, nothing else — no reload storm"
    );
    cx.update(|cx| {
        let snap = &shell.read(cx).catalog.read(cx).snap;
        assert_eq!(
            snap.uses.values().sum::<usize>(),
            10,
            "all five writes' counts rode the writes: {:?}",
            snap.uses
        );
    });

    // The deferred half is still owed once, not five times: the next page
    // shown runs the catch-up — a single pass, and it never repeats the
    // queue query the writes already ran.
    shell.update(cx, |s, _| s.db.query_log().clear());
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_until(cx, "all five rules show", |cx| {
        shell.read(cx).rules.len() == 5
    });
    wait_idle(cx, &shell);
    let names = cx.update(|cx| shell.read(cx).db.query_log().names());
    assert_eq!(
        names
            .iter()
            .filter(|n| n.as_str() == "rule_use_stats")
            .count(),
        1,
        "the deferred sections reload once: {names:?}"
    );
    assert!(
        !names.contains(&"uncategorized_by_merchant".to_string()),
        "the catch-up must not repeat the queue reload: {names:?}"
    );
    cx.update(|cx| {
        assert_eq!(
            shell.read(cx).uncategorized_visible,
            0,
            "the catch-up moved the sidebar pill to empty"
        );
    });
}
