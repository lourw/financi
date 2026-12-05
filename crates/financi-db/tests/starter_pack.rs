//! Starter rules pack (004 AC1/AC2): plan maps the curated data onto the
//! database, apply writes it once, idempotently, and never touches locked
//! rows; the demo fixture ends up mostly categorized.

use financi_core::{AccountKind, CategoryKind, RawFile, read_raw_file};
use financi_db::categories::{create_child, create_parent};
use financi_db::import::{CommitOptions, commit_import};
use financi_db::overrides::set_category;
use financi_db::starter_pack::{apply_starter_pack, plan_starter_pack};
use financi_db::{add_rule, create_account, open_in_memory, rusqlite::Connection};
use financi_parsers::amex::Amex;

const HEADER: &str = "Date,Date Processed,Description,Amount";

fn csv(rows: &[&str]) -> RawFile {
    let text = std::iter::once(HEADER)
        .chain(rows.iter().copied())
        .collect::<Vec<_>>()
        .join("\n");
    read_raw_file(text.as_bytes()).unwrap()
}

fn setup() -> (Connection, i64) {
    let conn = open_in_memory().unwrap();
    let account = create_account(&conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    (conn, account)
}

fn import(conn: &mut Connection, account: i64, rows: &[&str]) {
    commit_import(
        conn,
        account,
        &Amex,
        &csv(rows),
        "activity.csv",
        "2026-11-07T12:00:00",
        CommitOptions::default(),
    )
    .unwrap();
}

fn import_demo(conn: &mut Connection, account: i64) {
    let path = format!(
        "{}/../../fixtures/demo/amex-sep-nov.csv",
        env!("CARGO_MANIFEST_DIR")
    );
    let file = read_raw_file(&std::fs::read(path).unwrap()).unwrap();
    commit_import(
        conn,
        account,
        &Amex,
        &file,
        "amex-sep-nov.csv",
        "2026-11-07T12:00:00",
        CommitOptions::default(),
    )
    .unwrap();
}

fn count_rules(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM category_rules", [], |r| r.get(0))
        .unwrap()
}

fn count_categories(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
        .unwrap()
}

fn cat_id(conn: &Connection, parent: &str, child: &str) -> i64 {
    conn.query_row(
        "SELECT c.id FROM categories c \
           JOIN categories p ON p.id = c.parent_id \
          WHERE p.name = ?1 AND c.name = ?2",
        (parent, child),
        |r| r.get(0),
    )
    .unwrap()
}

fn txn_id(conn: &Connection, description: &str) -> i64 {
    conn.query_row(
        "SELECT id FROM transactions WHERE description_raw = ?1 LIMIT 1",
        [description],
        |r| r.get(0),
    )
    .unwrap()
}

fn row_category(conn: &Connection, id: i64) -> (Option<i64>, i64) {
    conn.query_row(
        "SELECT category_id, category_locked FROM transactions WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

#[test]
fn pack_data_is_well_shaped() {
    let conn = open_in_memory().unwrap();
    let plan = plan_starter_pack(&conn).unwrap();
    assert!(
        plan.rules.len() >= 140,
        "pack has {} rules",
        plan.rules.len()
    );
    let parents: std::collections::HashSet<&str> =
        plan.rules.iter().map(|r| r.parent.as_str()).collect();
    assert!(parents.len() >= 14, "pack has {} parents", parents.len());
    assert!(
        plan.rules.iter().all(|r| !r.pattern.trim().is_empty()),
        "no empty patterns"
    );
}

#[test]
fn plan_maps_pack_onto_existing_categories() {
    let (mut conn, account) = setup();
    let groceries = create_parent(&conn, "Groceries", CategoryKind::Expense).unwrap();
    let supermarkets = create_child(&conn, groceries, "Supermarkets").unwrap();
    let restaurants = create_parent(&conn, "Restaurants", CategoryKind::Expense).unwrap();
    let coffee = create_child(&conn, restaurants, "Coffee").unwrap();
    import(
        &mut conn,
        account,
        &[
            "06 Nov 2026,06 Nov 2026,LOBLAW #101 VANCOUVER,-42.50",
            "07 Nov 2026,07 Nov 2026,TIM HORTONS #2211,-5.75",
            "08 Nov 2026,08 Nov 2026,ZZZ QWX CORP 9999,-10.00",
        ],
    );

    let plan = plan_starter_pack(&conn).unwrap();
    let loblaw = plan
        .rules
        .iter()
        .find(|r| r.pattern == "LOBLAW")
        .expect("pack has a LOBLAW rule");
    assert_eq!(loblaw.category_id, Some(supermarkets));
    let tim = plan
        .rules
        .iter()
        .find(|r| r.pattern == "TIM HORTON")
        .expect("pack has a TIM HORTON rule");
    assert_eq!(tim.category_id, Some(coffee));

    // Mapped categories are not listed as new; unmapped ones are.
    assert!(
        !plan
            .new_categories
            .iter()
            .any(|(p, c)| p == "Groceries" && c == "Supermarkets"),
        "an existing child is not listed as new: {:?}",
        plan.new_categories
    );
    assert!(
        !plan
            .new_categories
            .iter()
            .any(|(p, c)| p == "Restaurants" && c == "Coffee"),
        "an existing child is not listed as new: {:?}",
        plan.new_categories
    );
    assert!(
        plan.new_categories.iter().any(|(p, _)| p == "Gas & Fuel"),
        "unmapped parents are listed: {:?}",
        plan.new_categories
    );

    // Only the two matching uncategorized rows would be categorized.
    assert_eq!(plan.would_categorize, 2);
}

#[test]
fn plan_skips_patterns_that_already_exist() {
    let (mut conn, account) = setup();
    let groceries = create_parent(&conn, "Groceries", CategoryKind::Expense).unwrap();
    let supermarkets = create_child(&conn, groceries, "Supermarkets").unwrap();
    add_rule(&conn, "loblaw", false, supermarkets).unwrap();
    import(
        &mut conn,
        account,
        &["06 Nov 2026,06 Nov 2026,LOBLAW #101 VANCOUVER,-42.50"],
    );

    let plan = plan_starter_pack(&conn).unwrap();
    assert!(
        !plan
            .rules
            .iter()
            .any(|r| r.pattern.eq_ignore_ascii_case("loblaw")),
        "an existing pattern (any case) is skipped"
    );
    assert_eq!(plan.would_categorize, 0, "the row is already categorized");
}

#[test]
fn apply_creates_categories_and_twice_adds_nothing() {
    let (mut conn, account) = setup();
    import(
        &mut conn,
        account,
        &[
            "06 Nov 2026,06 Nov 2026,LOBLAW #101 VANCOUVER,-42.50",
            "07 Nov 2026,07 Nov 2026,TIM HORTONS #2211,-5.75",
            "08 Nov 2026,08 Nov 2026,NO FRILLS BURNABY,-30.00",
        ],
    );

    let plan = plan_starter_pack(&conn).unwrap();
    apply_starter_pack(&conn, &plan, true).unwrap();

    assert_eq!(count_rules(&conn), plan.rules.len() as i64);
    let supermarkets = cat_id(&conn, "Groceries", "Supermarkets");
    let (category, _) = row_category(&conn, txn_id(&conn, "LOBLAW #101 VANCOUVER"));
    assert_eq!(category, Some(supermarkets));
    let uncategorized: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transactions WHERE category_id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(uncategorized, 0, "every row found a category");

    // A second plan finds nothing left to do, and applying it adds nothing.
    let plan2 = plan_starter_pack(&conn).unwrap();
    assert!(plan2.rules.is_empty(), "second plan is empty");
    assert_eq!(plan2.would_categorize, 0);
    apply_starter_pack(&conn, &plan2, true).unwrap();
    assert_eq!(count_rules(&conn), plan.rules.len() as i64);

    // Even re-applying the stale first plan adds nothing.
    apply_starter_pack(&conn, &plan, true).unwrap();
    assert_eq!(count_rules(&conn), plan.rules.len() as i64);
}

#[test]
fn apply_without_create_missing_skips_rules_for_missing_categories() {
    let (mut conn, account) = setup();
    import(
        &mut conn,
        account,
        &["06 Nov 2026,06 Nov 2026,LOBLAW #101 VANCOUVER,-42.50"],
    );
    let categories_before = count_categories(&conn);

    let plan = plan_starter_pack(&conn).unwrap();
    assert!(!plan.new_categories.is_empty());
    apply_starter_pack(&conn, &plan, false).unwrap();

    assert_eq!(count_rules(&conn), 0, "no target, no rule");
    assert_eq!(count_categories(&conn), categories_before);
    let (category, _) = row_category(&conn, txn_id(&conn, "LOBLAW #101 VANCOUVER"));
    assert_eq!(category, None);
}

#[test]
fn apply_never_touches_locked_rows() {
    let (mut conn, account) = setup();
    let restaurants = create_parent(&conn, "Restaurants", CategoryKind::Expense).unwrap();
    let coffee = create_child(&conn, restaurants, "Coffee").unwrap();
    import(
        &mut conn,
        account,
        &[
            "06 Nov 2026,06 Nov 2026,LOBLAW #101 VANCOUVER,-42.50",
            "07 Nov 2026,07 Nov 2026,NO FRILLS BURNABY,-30.00",
        ],
    );
    let locked = txn_id(&conn, "LOBLAW #101 VANCOUVER");
    set_category(&conn, locked, coffee).unwrap();

    let plan = plan_starter_pack(&conn).unwrap();
    apply_starter_pack(&conn, &plan, true).unwrap();

    assert_eq!(row_category(&conn, locked), (Some(coffee), 1));
    // The unlocked sibling still follows the rules.
    let sibling = txn_id(&conn, "NO FRILLS BURNABY");
    let supermarkets = cat_id(&conn, "Groceries", "Supermarkets");
    assert_eq!(row_category(&conn, sibling).0, Some(supermarkets));
}

#[test]
fn demo_import_with_pack_categorizes_most_rows() {
    let (mut conn, account) = setup();
    import_demo(&mut conn, account);

    let plan = plan_starter_pack(&conn).unwrap();
    apply_starter_pack(&conn, &plan, true).unwrap();

    let (categorized, total): (i64, i64) = conn
        .query_row(
            "SELECT SUM(category_id IS NOT NULL), COUNT(*) FROM transactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(total > 20, "demo fixture imported {total} rows");
    assert!(
        categorized * 10 >= total * 6,
        "categorized {categorized}/{total}, want >= 60%"
    );
}
