//! 3.55: UI frame budgets at the scale fixture.
//!
//! The `perf_*` tests run against the same seeds as `financi-db`'s perf
//! suite and are `#[ignore]`d so they only run on demand, in a release
//! build:
//!
//! ```sh
//! cargo test --release -p financi --bin financi --features financi-db/dev-seed -- ui::tests::perf --ignored --nocapture
//! ```
//!
//! Methodology matches `financi-db/tests/perf_scale.rs`: one untimed
//! warm-up (page cache, allocator, first paint), then timed passes; the
//! **median** is asserted, min/median/max all print.
//!
//! Budgets: a frame never exceeds 16 ms while interacting (table, rules
//! list, scrolling the summary grid at a 20-year range), opening
//! the Categories/Rules pages paints within a frame, the main-thread
//! apply of a refresh result stays under ~100 µs per loaded row (the
//! page is 200 rows), and a dashboard filter change lands within 100 ms.
//!
//! `debug_frame_budgets` runs in the normal suite on the one-year seed
//! with the budgets ×10, so a regression fails CI.

use std::time::{Duration, Instant};

use super::*;
use crate::ui::DashboardData;
use crate::ui::widgets::{Col, ColAlign, DataCol, DataItem, DataList, DataListCache, ListCell};
use gpui_kit::component::VirtualListScrollHandle;

/// Open the shell over a scale seed (same shape as the DB perf suite).
fn open_shell_scaled(
    cx: &mut TestAppContext,
    cfg: financi_db::seed::ScaleConfig,
) -> (AnyWindowHandle, Entity<Shell>) {
    let mut conn = open_in_memory().unwrap();
    let end = chrono::NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
    let started = Instant::now();
    let s = financi_db::seed::seed_scaled(&mut conn, end, cfg).unwrap();
    eprintln!(
        "seeded {} rules / {} categories / {} transactions in {:?}",
        s.rules,
        s.categories,
        s.transactions,
        started.elapsed()
    );
    open_shell_with_conn(cx, conn, temp_db_path())
}

/// Same reporting as the DB perf suite: median asserted, spread printed.
fn report(name: &str, ts: &[Duration], budget: Duration) {
    let mut ts = ts.to_vec();
    ts.sort();
    let (min, median, max) = (ts[0], ts[ts.len() / 2], ts[ts.len() - 1]);
    println!("{name}: min {min:?} median {median:?} max {max:?} (budget {budget:?})");
    assert!(
        median < budget,
        "{name}: median {median:?} over the {budget:?} budget (min {min:?}, max {max:?})"
    );
}

/// Time `n` paint passes of the settled window.
fn frame_times(cx: &mut TestAppContext, handle: AnyWindowHandle, n: usize) -> Vec<Duration> {
    (0..n)
        .map(|_| {
            let started = Instant::now();
            draw_frame(cx, handle);
            started.elapsed()
        })
        .collect()
}

/// The 16 ms frame budget (and its debug ×10 sibling).
const FRAME: Duration = Duration::from_millis(16);

/// The main-thread half of a refresh: turning a loaded page into view
/// state and cached cells. The apply rebuilds the whole loaded page
/// deliberately (a page is a UI update, not a layout), so the budget is
/// *no growth per row* — 100 µs a row, 200 rows. The queries themselves
/// are budgeted in `financi-db`'s suite (250 ms for the whole set).
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_apply_refresh_result(cx: &mut TestAppContext) {
    let (_handle, shell) = open_shell_scaled(cx, financi_db::seed::LARGE);
    wait_idle(cx, &shell);
    let dash = cx.update(|cx| dash(cx, &shell));
    let mut times = Vec::new();
    for _ in 0..5 {
        // Snapshot the data outside the timed span: the apply consumes
        // it, and the clone is not what is being measured.
        let data = cx.update(|cx| {
            let d = dash.read(cx);
            DashboardData {
                rows: d.table.read(cx).delegate().rows.clone(),
                total: d.row_count,
                chart: d.chart_rows.clone(),
                summary: d.summary.clone(),
                prior: d.prior_summary.clone(),
                tags: None,
                forecast: d.forecast.clone(),
                view_filter: d.view_filter.clone(),
                settings: None,
            }
        });
        let started = Instant::now();
        cx.update(|cx| {
            dash.update(cx, |d, cx| d.apply_dashboard_rows(data, cx));
        });
        times.push(started.elapsed());
    }
    report(
        "apply refresh result (200-row page)",
        &times,
        Duration::from_micros(100) * 200,
    );
}

/// Opening the Categories page (80 categories) and the Rules page
/// (1 000 rules) at scale: once loaded, a repaint of each sits inside a
/// frame — both lists are virtualized, so a frame draws the visible
/// rows only.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_open_pages_at_scale(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::LARGE);
    wait_idle(cx, &shell);
    for (page, name) in [
        (Page::Categories, "categories (80 cats)"),
        (Page::Rules, "rules (1 000 rules)"),
    ] {
        cx.update(|cx| shell.update(cx, |s, cx| s.go_page(page, cx)));
        wait_idle(cx, &shell);
        settle(cx, handle);
        let times = frame_times(cx, handle, 10);
        report(&format!("frame painting the {name} page"), &times, FRAME);
    }
}

/// A dashboard filter change at scale lands within 100 ms: one page +
/// COUNT + the aggregations, not the whole range (3.55 paging).
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_filter_change_lands_fast(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::LARGE);
    wait_idle(cx, &shell);
    settle(cx, handle);
    let dash = cx.update(|cx| dash(cx, &shell));
    let mut times = Vec::new();
    for term in ["cafe", "kiosk", "market"] {
        // `apply_search` dispatches synchronously (the generation is up
        // before this line returns), so `wait_idle` waits for exactly
        // this change's load.
        let started = Instant::now();
        with_window(cx, handle, |window, cx| {
            dash.update(cx, |d, cx| d.apply_search(term, window, cx));
        });
        wait_idle(cx, &shell);
        times.push(started.elapsed());
    }
    report(
        "dashboard filter change lands",
        &times,
        Duration::from_millis(100),
    );
}

/// Hover, scroll and typing never blow a frame on the one-year seed
/// (10 000 rows — one page shows the top, paging keeps the delegate at
/// 200 rows no matter how deep the range).
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_frames_while_interacting(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::YEAR);
    wait_idle(cx, &shell);
    settle(cx, handle);
    let dash = cx.update(|cx| dash(cx, &shell));
    let mut times = Vec::new();
    // Wheel the table down and back: the virtual list recycles rows.
    for _ in 0..8 {
        let at = {
            let mut window = VisualTestContext::from_window(handle, cx);
            window
                .debug_bounds("panel:table")
                .map(viewport_centre)
                .unwrap_or_else(|| point(px(600.), px(700.)))
        };
        wheel(cx, handle, at, 0., -300.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling the table", &times, FRAME);
    // Hover across rows: a hovered row repaints, the frame does not.
    let mut times = Vec::new();
    for step in 0..8u32 {
        {
            let mut window = VisualTestContext::from_window(handle, cx);
            window.simulate_mouse_move(
                point(px(600.), px(500.) + px(24.) * step as f32),
                None,
                Modifiers::default(),
            );
        }
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while hovering rows", &times, FRAME);
    // Typing in the search box: keystroke handling and the debounced
    // dispatch, measured per frame.
    let mut times = Vec::new();
    for ch in "coffee".chars() {
        with_window(cx, handle, |window, cx| {
            dash.update(cx, |d, cx| {
                d.search_input.update(cx, |input, cx| {
                    input.set_value(format!("query {ch}"), window, cx)
                });
                let _ = window;
            });
        });
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while typing the search", &times, FRAME);
}

/// Paging at LARGE scale: wheeling the table through at least three
/// pages (600+ rows loaded) never blows a frame — including the frames
/// where a page lands and the virtual list grows (perf AC3).
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_table_pages_at_scale(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::LARGE);
    wait_idle(cx, &shell);
    settle(cx, handle);
    let dash = cx.update(|cx| dash(cx, &shell));
    let at = {
        let mut window = VisualTestContext::from_window(handle, cx);
        window
            .debug_bounds("panel:table")
            .map(viewport_centre)
            .unwrap_or_else(|| point(px(600.), px(700.)))
    };
    let mut times = Vec::new();
    // Wheel towards the bottom and pump: the frame right after the
    // pump is the frame a page lands and paints. Stop once three
    // pages are on screen.
    for _ in 0..80 {
        wheel(cx, handle, at, 0., -1_000.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
        cx.run_until_parked();
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
        if cx.update(|cx| dash.read(cx).loaded_rows) >= 600 {
            break;
        }
    }
    let loaded = cx.update(|cx| dash.read(cx).loaded_rows);
    assert!(
        loaded >= 600,
        "paged through {loaded} rows, not three 200-row pages",
        loaded = loaded
    );
    report("frame while paging the table at LARGE", &times, FRAME);
}

/// The Rules page with 1 000 rules: scrolling the list never blows a
/// frame (the list is virtual; a frame draws the visible rules).
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_rules_page_scrolls_at_1000(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::LARGE);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_idle(cx, &shell);
    settle(cx, handle);
    let mut times = Vec::new();
    for _ in 0..12 {
        // The rules list fills the page; aim at its middle.
        wheel(cx, handle, point(px(700.), px(700.)), 0., -400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling 1 000 rules", &times, FRAME);
}

/// 013: the Categories page at 500 categories and 1 000 rules — wheeling
/// the tree and the selected parent's rule list never blows a frame. The
/// lists are virtual (a frame builds the visible rows only) and the rule
/// rows take no `Shell` write lock, so a scroll frame costs what a
/// repaint costs.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_categories_scroll_at_scale(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::MANY_CATEGORIES);
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Categories, cx)));
    wait_idle(cx, &shell);
    settle(cx, handle);
    // The tree: 500 rows in the left column; wheel down and paint.
    let mut times = Vec::new();
    for _ in 0..12 {
        let at = cx.update(|cx| {
            viewport_centre(shell.read(cx).categories_view.read(cx).tree_scroll.bounds())
        });
        wheel(cx, handle, at, 0., -400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling 500 categories", &times, FRAME);
    // The rule list: the first parent's children carry a sixth of the
    // 1 000 rules (the seed spreads them round-robin), enough to scroll.
    let parent = cx.update(|cx| shell.read(cx).categories[0].id);
    with_window(cx, handle, |window, cx| {
        shell.update(cx, |s, cx| s.select_category(parent, window, cx));
    });
    wait_idle(cx, &shell);
    settle(cx, handle);
    let mut times = Vec::new();
    for _ in 0..12 {
        let at = cx.update(|cx| {
            viewport_centre(shell.read(cx).categories_view.read(cx).rule_scroll.bounds())
        });
        wheel(cx, handle, at, 0., -400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling a category's rules", &times, FRAME);
}

/// 008 AC4: a host view for the shared-list scroll budget. Four text
/// columns plus the actions column is the pages' shape; items and sizes
/// are built once through [`DataListCache`] and fingerprinted by row
/// count, so hovering and wheeling reuse both `Rc`s and the timed span
/// measures only what the list itself costs per frame — the visible
/// rows, never the 100 000-line tables.
struct PerfListHost {
    columns: Vec<DataCol>,
    rows: usize,
    cache: DataListCache,
    scroll: VirtualListScrollHandle,
}

impl PerfListHost {
    fn new(rows: usize) -> Self {
        Self {
            columns: vec![
                DataCol::new("Date", Col::Fixed(110.), ColAlign::Left),
                DataCol::new("Description", Col::Flex, ColAlign::Left),
                DataCol::new("Amount", Col::Fixed(120.), ColAlign::Right),
                DataCol::new("Account", Col::Fixed(140.), ColAlign::Left),
            ],
            rows,
            cache: DataListCache::new(),
            scroll: VirtualListScrollHandle::new(),
        }
    }
}

impl Render for PerfListHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (items, sizes) = self.cache.get_or_build(self.rows as u64, || {
            (0..self.rows)
                .map(|i| DataItem::Row {
                    id: i,
                    selected: false,
                    selector: format!("perf:row:{i}"),
                })
                .collect()
        });
        let list = DataList::new(cx.entity(), self.columns.clone(), items)
            .sizes(sizes)
            .scroll(self.scroll.clone())
            .cells(|_view, item, _measuring, _window, _cx| match item {
                DataItem::Row { id, .. } => (0..4)
                    .map(|c| ListCell::text(format!("r{id}c{c}")))
                    .collect(),
                DataItem::Group { .. } => Vec::new(),
            })
            .actions(90., |_view, item, _window, _cx| {
                let name = match item {
                    DataItem::Row { id, .. } => format!("perf:{id}:act"),
                    DataItem::Group { .. } => "perf:group:act".into(),
                };
                vec![
                    div()
                        .child("A")
                        .debug_selector(move || name.clone())
                        .into_any_element(),
                ]
            })
            .selector("perf:list");
        v_flex().size_full().child(list)
    }
}

/// Open a [`PerfListHost`] window (over an empty shell, so gpui-kit is
/// initialized) and settle it.
fn open_perf_list(cx: &mut TestAppContext, rows: usize) -> AnyWindowHandle {
    let (_handle, _shell) = open_shell(cx, |_| {});
    let handle = cx.add_window(|_, _| PerfListHost::new(rows));
    let handle: AnyWindowHandle = handle.into();
    settle(cx, handle);
    handle
}

/// Wheel the host's list `n` times, timing the frame each wheel draws.
fn wheel_list(cx: &mut TestAppContext, handle: AnyWindowHandle, n: usize) -> Vec<Duration> {
    (0..n)
        .map(|_| {
            wheel(cx, handle, point(px(700.), px(700.)), 0., -400.);
            let started = Instant::now();
            draw_frame(cx, handle);
            started.elapsed()
        })
        .collect()
}

/// The shared list at 100 000 rows (008 AC4): a frame while wheeling
/// draws only the visible rows and never rebuilds the items or the size
/// table, so it stays inside the frame budget.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_datalist_scrolls_100k(cx: &mut TestAppContext) {
    let handle = open_perf_list(cx, 100_000);
    let times = wheel_list(cx, handle, 12);
    report("frame while wheeling 100 000 list rows", &times, FRAME);
}

/// 014 AC1: the To-categorize row's category picker at 600 sub-categories
/// in 60 parents (`seed_600_picker_world`): opening the menu, typing a
/// 3-letter filter and wheeling the open menu each stay under `FRAME`
/// median. T1's shared `Rc` list and cached menu width are what keep the
/// per-frame work to the visible rows.
#[gpui::test]
#[ignore = "scale perf (014): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_category_picker_600(cx: &mut TestAppContext) {
    use super::category_picker::{
        close_picker_menu, open_picker_menu, open_picker_queue_on, seed_600_picker_world,
        type_into_menu,
    };

    let (handle, _shell) = open_picker_queue_on(cx, seed_600_picker_world);
    // Warm-up (first open pays the allocator and popover init), then the
    // timed passes: each re-opens the picker the user's own way, from a
    // closed menu.
    open_picker_menu(cx, handle);
    let mut times = Vec::new();
    for _ in 0..5 {
        close_picker_menu(cx, handle);
        let started = Instant::now();
        open_picker_menu(cx, handle);
        times.push(started.elapsed());
    }
    report("opening the 600-item picker", &times, FRAME);
    // Typing a 3-letter filter, one keystroke at a time — each pays the
    // keystroke, the shared-list filter and the menu rebuild. "sub" is
    // every row's name prefix, so each keystroke filters the full 600
    // rows and the menu stays full (an unmatched query would empty it,
    // measuring a rebuild to nothing and leaving the wheel phase no row
    // to aim at).
    let mut times = Vec::new();
    for ch in ["s", "u", "b"] {
        let started = Instant::now();
        type_into_menu(cx, handle, ch);
        times.push(started.elapsed());
    }
    report("typing a filter in the 600-item picker", &times, FRAME);
    // Scrolling the open menu: the list is virtual, so a frame draws the
    // visible rows of the filtered menu. Aim once, at the first row's
    // centre — the rows scroll under the pointer, the popup does not.
    let at = viewport_centre(bounds(cx, handle, "cat:sub-choice:Cat 000 › Sub 000-00"));
    let mut times = Vec::new();
    for _ in 0..8 {
        wheel(cx, handle, at, 0., -240.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("wheeling the 600-item picker menu", &times, FRAME);
}

/// The matches panel at 10 000+ matches: the LARGE shape (1 000 rules /
/// 100 000 rows) plus one inserted catch-all regex rule — every scale
/// descriptor carries a `#NNN` token, so focusing it opens the panel on
/// every row. A frame there draws the rule rows above, the panel header
/// and the visible matches; wheeling the panel never blows a frame.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_rule_matches_scroll_at_scale(cx: &mut TestAppContext) {
    let mut conn = open_in_memory().unwrap();
    let end = chrono::NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
    let started = Instant::now();
    let s = financi_db::seed::seed_scaled(&mut conn, end, financi_db::seed::LARGE).unwrap();
    // The catch-all rule, inserted directly (the matches query reads the
    // pattern live, so no categorisation re-run is needed): matches every
    // descriptor, so the panel opens at `s.transactions` rows — well
    // above the 10 000 the budget is set for.
    conn.execute(
        "INSERT INTO category_rules (pattern, is_regex, category_id)
         VALUES ('#\\d+', 1,
                 (SELECT MIN(id) FROM categories
                   WHERE parent_id IS NOT NULL AND is_system = 0))",
        [],
    )
    .unwrap();
    let rule_id = conn.last_insert_rowid();
    eprintln!(
        "seeded {} rules / {} transactions + catch-all rule {rule_id} in {:?}",
        s.rules,
        s.transactions,
        started.elapsed()
    );
    let (handle, shell) = open_shell_with_conn(cx, conn, temp_db_path());
    wait_idle(cx, &shell);
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Rules, cx)));
    wait_idle(cx, &shell);
    // Focus the catch-all rule (the row click's path) and wait for the
    // matches to land.
    cx.update(|cx| {
        shell.update(cx, |s, cx| {
            s.rules_page
                .update(cx, |p, cx| p.toggle_rule_focus(rule_id, cx))
        });
    });
    wait_until(cx, "10 000+ matches loaded", |cx| {
        let p = shell.read(cx).rules_page.read(cx);
        !p.rule_matches_loading && p.rule_matches.len() >= 10_000
    });
    settle(cx, handle);
    // The matches panel is the lower split of the page; aim its centre.
    let at = viewport_centre(bounds(cx, handle, "rules:matches-area"));
    let mut times = Vec::new();
    for _ in 0..12 {
        wheel(cx, handle, at, 0., -400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling 10 000+ matches", &times, FRAME);
}

/// The Summary grid over a 20-year All-time range: ~80 category rows ×
/// ~240 month columns. 009 windowed the grid both ways; a settled frame
/// builds only the visible window and must still hold the budget — this
/// is the test that says what it actually costs.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_summary_twenty_years(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(
        cx,
        financi_db::seed::ScaleConfig {
            rules: 300,
            categories: 80,
            transactions: 100_000,
            years: 20,
        },
    );
    wait_idle(cx, &shell);
    let dash = cx.update(|cx| dash(cx, &shell));
    with_window(cx, handle, |window, cx| {
        dash.update(cx, |d, cx| {
            d.change_date_preset(DatePreset::AllTime, window, cx)
        });
    });
    wait_idle(cx, &shell);
    settle(cx, handle);
    cx.update(|cx| {
        let d = dash.read(cx);
        assert!(
            d.summary.months.len() >= 239,
            "a 20-year seed must span ~240 months, spans {}",
            d.summary.months.len()
        );
    });
    let times = frame_times(cx, handle, 10);
    report("frame painting 240-month summary", &times, FRAME);
}

/// 011 T2: the To-categorize page with a 5 000-merchant queue and 300
/// categories: wheeling the list never rebuilds the items or the size
/// table (they ride on the groups generation), so a frame holds the
/// budget — before the cache the O(N) item rebuild per frame blew it.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_queue_scrolls_at_scale(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        super::queue::seed_queue_thousands(conn, 5_000);
        // The picker menu's world: 30 parents × 10 children (the
        // category_picker seed loop's shape).
        for c in 0..30 {
            let parent = financi_db::categories::create_parent(
                conn,
                &format!("Cat {c:03}"),
                CategoryKind::Expense,
            )
            .unwrap();
            for n in 0..10 {
                financi_db::categories::create_child(conn, parent, &format!("Sub {c:03}-{n:02}"))
                    .unwrap();
            }
        }
    });
    wait_until(cx, "5000 queue groups", |cx| {
        shell.read(cx).catalog.read(cx).snap.queue.len() == 5_000
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::ToCategorize, cx)));
    wait_until(cx, "queue applied", |cx| {
        shell.read(cx).queue_view.read(cx).groups.len() == 5_000
    });
    settle(cx, handle);
    let mut times = Vec::new();
    for _ in 0..12 {
        // The queue list fills the page; aim at its middle.
        wheel(cx, handle, point(px(700.), px(700.)), 0., -400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling a 5 000-merchant queue", &times, FRAME);
}

/// 015 T1 AC4: the Transfers page with 2 000 open reviews — wheeling the
/// review list never rebuilds the items, the size table, the candidate
/// list or the amounts map (they ride on the reviews generation and share
/// `Rc`s), so a frame holds the budget; before the cache every frame
/// rebuilt all four and deep-cloned the reviews.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_transfers_scrolls_at_scale(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, |conn| {
        super::transfers::seed_transfer_ties(conn, 2_000);
    });
    wait_until(cx, "2000 reviews", |cx| {
        shell.read(cx).catalog.read(cx).snap.reviews.len() == 2_000
    });
    cx.update(|cx| shell.update(cx, |s, cx| s.go_page(Page::Transfers, cx)));
    wait_until(cx, "reviews applied", |cx| {
        shell.read(cx).transfers.read(cx).transfer_reviews.len() == 2_000
    });
    settle(cx, handle);
    let mut times = Vec::new();
    for _ in 0..12 {
        // The reviews list fills the page; aim at its middle.
        wheel(cx, handle, point(px(700.), px(700.)), 0., -400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while wheeling 2 000 transfer reviews", &times, FRAME);
}

/// 009 AC3: scrolling the windowed Summary grid at the 20-year range.
/// Eight wheels down the panel's own scroller and eight across the month
/// strip (directions alternate so no wheel parks at an end and measures
/// a no-op); every frame re-places the row/column window and must hold
/// the 16 ms budget.
#[gpui::test]
#[ignore = "scale perf (3.55): cargo test --release -p financi --bin financi -- ui::tests::perf --ignored"]
fn perf_summary_scrolls_twenty_years(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(
        cx,
        financi_db::seed::ScaleConfig {
            rules: 300,
            categories: 80,
            transactions: 100_000,
            years: 20,
        },
    );
    wait_idle(cx, &shell);
    let dash = cx.update(|cx| dash(cx, &shell));
    with_window(cx, handle, |window, cx| {
        dash.update(cx, |d, cx| {
            d.change_date_preset(DatePreset::AllTime, window, cx)
        });
    });
    wait_idle(cx, &shell);
    settle(cx, handle);
    let months = cx.update(|cx| dash.read(cx).summary.months.len());
    assert!(
        months >= 239,
        "a 20-year seed must span ~240 months, spans {months}"
    );

    // Aim with the real bounds: vertical wheels ride the panel's
    // scroller, horizontal ones the month zone between the pinned
    // columns (3.100/3.30's hit-testing).
    let panel = viewport_centre(bounds(cx, handle, "panel:summary"));
    let zone = viewport_centre(bounds(cx, handle, "summary:months-0"));
    let mut times = Vec::new();
    for i in 0..8 {
        let sign = if i % 2 == 0 { -1. } else { 1. };
        wheel(cx, handle, panel, 0., sign * 400.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    for i in 0..8 {
        // A positive delta walks towards the strip's left end (3.30).
        let sign = if i % 2 == 0 { 1. } else { -1. };
        wheel(cx, handle, zone, sign * 3_000., 0.);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("frame while scrolling 20-year summary", &times, FRAME);
}

/// The debug CI net (×10 budgets) on the one-year seed: the same paths
/// the release budgets measure, so a regression fails a normal `cargo
/// test`. The 10 000-row seed loads one page, paints the pages, lands
/// a filter change and scrolls the summary within ten times the
/// shipped budgets; the 10 000-row shared list (008 AC4) guards the
/// list's own scroll cost.
#[gpui::test]
fn debug_frame_budgets(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell_scaled(cx, financi_db::seed::YEAR);
    wait_idle(cx, &shell);
    settle(cx, handle);
    let dash = cx.update(|cx| dash(cx, &shell));
    let mut times = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("debug frame, dashboard", &times, FRAME * 10);

    // 009 AC3: scrolling the Summary on the one-year seed, one wheel
    // per direction on each axis (panel scroller, then month strip).
    // Before the filter change below: a search that matches nothing
    // empties the grid and the month zone stops painting.
    let panel = viewport_centre(bounds(cx, handle, "panel:summary"));
    let zone = viewport_centre(bounds(cx, handle, "summary:months-0"));
    let mut times = Vec::new();
    for (dx, dy) in [(0., -400.), (0., 400.), (3_000., 0.), (-3_000., 0.)] {
        wheel(cx, handle, if dx != 0. { zone } else { panel }, dx, dy);
        let started = Instant::now();
        draw_frame(cx, handle);
        times.push(started.elapsed());
    }
    report("debug frame, summary scroll", &times, FRAME * 10);

    let started = Instant::now();
    with_window(cx, handle, |window, cx| {
        dash.update(cx, |d, cx| d.apply_search("cafe", window, cx));
    });
    wait_idle(cx, &shell);
    report(
        "debug filter change lands",
        &[started.elapsed()],
        Duration::from_millis(1_000),
    );

    for page in [Page::Categories, Page::Rules] {
        cx.update(|cx| shell.update(cx, |s, cx| s.go_page(page, cx)));
        wait_idle(cx, &shell);
        settle(cx, handle);
        let mut times = Vec::new();
        for _ in 0..3 {
            let started = Instant::now();
            draw_frame(cx, handle);
            times.push(started.elapsed());
        }
        report(&format!("debug frame, {page:?} page"), &times, FRAME * 10);
    }

    // 008 AC4: the shared list at 10 000 rows, wheels included.
    let list_handle = open_perf_list(cx, 10_000);
    let times = wheel_list(cx, list_handle, 3);
    report(
        "debug frame while wheeling 10 000 list rows",
        &times,
        FRAME * 10,
    );
}
