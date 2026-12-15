//! Custom rule detection (035 AC1): every enabled rule creates one
//! `custom` flag per matching import row — amount over the minimum, in
//! the rule's category or a subcategory, merchant pattern (or raw
//! description) case-insensitively, rule's account. Disabled rules
//! create nothing.

use rusqlite::Connection;

use financi_core::CategoryKind;

use crate::DbError;
use crate::categories::{create_child, create_parent};
use crate::flag_rules::{NewFlagRule, create_flag_rule, set_flag_rule_enabled};
use crate::settings;

use super::detect_flags;
use super::tests::{add_import, add_txn, setup};
use super::{
    BUILTIN_KINDS, builtin_flag_enabled, list_flags, rescan_flag_rule, set_builtin_flag_enabled,
    set_flag_status,
};

/// Number of flags of `kind` attached to a transaction.
fn kind_count(conn: &Connection, txn: i64, kind: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM flags WHERE transaction_id = ?1 AND kind = ?2",
        (txn, kind),
        |r| r.get(0),
    )
    .unwrap()
}

/// `(detail, rule_id)` of the transaction's `custom` flag, if any.
fn custom_flag(conn: &Connection, txn: i64) -> Option<(Option<String>, Option<i64>)> {
    conn.query_row(
        "SELECT detail, rule_id FROM flags WHERE transaction_id = ?1 AND kind = 'custom'",
        [txn],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .ok()
}

fn count_custom(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM flags WHERE kind = 'custom'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

fn rule(conn: &Connection, min: i64, category: Option<i64>, pattern: Option<&str>) -> i64 {
    create_flag_rule(
        conn,
        &NewFlagRule {
            name: format!("rule-{min}-{}", pattern.unwrap_or("any")),
            min_amount_cents: min,
            category_id: category,
            merchant_pattern: pattern.map(String::from),
            account_id: None,
        },
    )
    .unwrap()
}

fn categorize(conn: &Connection, txn: i64, category: i64) {
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        (category, txn),
    )
    .unwrap();
}

#[test]
fn custom_rule_flags_matching_import_rows() {
    let (conn, account) = setup();
    let import = add_import(&conn, account, "f.csv");
    let dining = create_parent(&conn, "Dining", CategoryKind::Expense).unwrap();
    let coffee = create_child(&conn, dining, "Coffee").unwrap();
    let groceries = create_parent(&conn, "Groceries", CategoryKind::Expense).unwrap();
    let rule = rule(&conn, 50_000, Some(dining), None);

    let over = add_txn(&conn, account, import, "Cafe X", "CAFE X", -60_000);
    categorize(&conn, over, dining);
    let sub = add_txn(&conn, account, import, "Roast", "ROAST", -60_000);
    categorize(&conn, sub, coffee); // a subcategory of the rule's category
    let under = add_txn(&conn, account, import, "Cafe Y", "CAFE Y", -40_000);
    categorize(&conn, under, dining);
    let other = add_txn(&conn, account, import, "Mart", "MART", -60_000);
    categorize(&conn, other, groceries);

    let created = detect_flags(&conn, import).unwrap();
    assert!(created >= 2, "the return count must include custom flags");
    assert_eq!(count_custom(&conn), 2);
    assert_eq!(
        custom_flag(&conn, over),
        Some((Some("Over $500.00".into()), Some(rule)))
    );
    assert_eq!(custom_flag(&conn, sub).map(|f| f.1), Some(Some(rule)));
    assert_eq!(custom_flag(&conn, under), None); // under the minimum
    assert_eq!(custom_flag(&conn, other), None); // wrong category
}

#[test]
fn disabled_rule_flags_nothing() {
    let (conn, account) = setup();
    let import = add_import(&conn, account, "f.csv");
    let rule = rule(&conn, 50_000, None, None);
    set_flag_rule_enabled(&conn, rule, false).unwrap();
    add_txn(&conn, account, import, "Store", "STORE", -90_000);
    detect_flags(&conn, import).unwrap();
    assert_eq!(count_custom(&conn), 0);
}

#[test]
fn rescan_flags_history_once() {
    let (conn, account) = setup();
    let import = add_import(&conn, account, "f.csv");
    // Rows that predate the rule are exactly what the rescan is for.
    let big = add_txn(&conn, account, import, "Cafe X", "CAFE X", -60_000);
    add_txn(&conn, account, import, "Cafe Y", "CAFE Y", -40_000);
    let rule = rule(&conn, 50_000, None, None);

    assert_eq!(rescan_flag_rule(&conn, rule).unwrap(), 1);
    assert_eq!(custom_flag(&conn, big).map(|f| f.1), Some(Some(rule)));
    // Second rescan creates nothing: idempotent.
    assert_eq!(rescan_flag_rule(&conn, rule).unwrap(), 0);
    assert_eq!(count_custom(&conn), 1);

    // A disabled rule rescans to 0, and an unknown id errors.
    set_flag_rule_enabled(&conn, rule, false).unwrap();
    add_txn(&conn, account, import, "Cafe Z", "CAFE Z", -70_000);
    assert_eq!(rescan_flag_rule(&conn, rule).unwrap(), 0);
    assert!(rescan_flag_rule(&conn, 999).is_err());
}

#[test]
fn rescan_skips_dismissed() {
    let (conn, account) = setup();
    let import = add_import(&conn, account, "f.csv");
    let big = add_txn(&conn, account, import, "Cafe X", "CAFE X", -60_000);
    let rule = rule(&conn, 50_000, None, None);
    assert_eq!(rescan_flag_rule(&conn, rule).unwrap(), 1);

    let id: i64 = conn
        .query_row(
            "SELECT id FROM flags WHERE transaction_id = ?1 AND kind = 'custom'",
            [big],
            |r| r.get(0),
        )
        .unwrap();
    set_flag_status(&conn, id, "dismissed").unwrap();
    assert_eq!(rescan_flag_rule(&conn, rule).unwrap(), 0);
    // Still exactly one flag for that transaction, still dismissed.
    let (n, status): (i64, String) = conn
        .query_row(
            "SELECT COUNT(*), MIN(status) FROM flags
              WHERE transaction_id = ?1 AND kind = 'custom'",
            [big],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((n, status.as_str()), (1, "dismissed"));
}

#[test]
fn list_flags_names_the_rule() {
    let (conn, account) = setup();
    let import = add_import(&conn, account, "f.csv");
    add_txn(&conn, account, import, "Cafe X", "CAFE X", -60_000);
    let rule = rule(&conn, 50_000, None, None); // named "rule-50000-any"
    rescan_flag_rule(&conn, rule).unwrap();
    detect_flags(&conn, import).unwrap(); // also creates built-in flags

    let rows = list_flags(&conn, None).unwrap();
    let custom = rows.iter().find(|r| r.kind == "custom").unwrap();
    assert_eq!(custom.rule_name.as_deref(), Some("rule-50000-any"));
    assert!(
        rows.iter()
            .filter(|r| r.kind != "custom")
            .all(|r| r.rule_name.is_none()),
        "built-in flags carry no rule name"
    );
}

#[test]
fn merchant_pattern_is_case_insensitive() {
    let (conn, account) = setup();
    let import = add_import(&conn, account, "f.csv");
    let rule = rule(&conn, 10_000, None, Some("cafe"));
    let hit = add_txn(&conn, account, import, "CAFE LUNA", "CAFE LUNA", -20_000);
    let miss = add_txn(&conn, account, import, "Books", "BOOKS", -20_000);
    // No merchant: the raw description is searched instead.
    let raw = add_txn(&conn, account, import, "", "ANGIE'S CAFE", -20_000);
    conn.execute(
        "UPDATE transactions SET merchant = NULL WHERE id = ?1",
        [raw],
    )
    .unwrap();

    detect_flags(&conn, import).unwrap();
    assert_eq!(count_custom(&conn), 2);
    assert_eq!(custom_flag(&conn, hit).map(|f| f.1), Some(Some(rule)));
    assert_eq!(custom_flag(&conn, raw).map(|f| f.1), Some(Some(rule)));
    assert_eq!(custom_flag(&conn, miss), None);
}

#[test]
fn switched_off_builtin_creates_no_flags() {
    let (conn, account) = setup();
    // "FX fee" matches the default fee keyword: an fx_fee flag when on.
    set_builtin_flag_enabled(&conn, "fx_fee", false).unwrap();
    let off = add_import(&conn, account, "off.csv");
    let fee_off = add_txn(&conn, account, off, "SHOP A", "FX fee", -1_500);
    detect_flags(&conn, off).unwrap();
    assert_eq!(kind_count(&conn, fee_off, "fx_fee"), 0);

    // Turning it back on: a new import flags again.
    set_builtin_flag_enabled(&conn, "fx_fee", true).unwrap();
    let on = add_import(&conn, account, "on.csv");
    let fee_on = add_txn(&conn, account, on, "SHOP B", "FX fee", -1_500);
    detect_flags(&conn, on).unwrap();
    assert_eq!(kind_count(&conn, fee_on, "fx_fee"), 1);

    // Re-detecting with the kind off leaves the existing flag in place (AC3).
    set_builtin_flag_enabled(&conn, "fx_fee", false).unwrap();
    detect_flags(&conn, on).unwrap();
    assert_eq!(kind_count(&conn, fee_on, "fx_fee"), 1);
}

#[test]
fn builtin_defaults_on() {
    let (conn, _account) = setup();
    for kind in BUILTIN_KINDS {
        assert!(builtin_flag_enabled(&conn, kind).unwrap(), "{kind} on");
    }
    // Anything but "0" reads as on; the switch round-trips.
    settings::set(&conn, "flags.large.enabled", "yes").unwrap();
    assert!(builtin_flag_enabled(&conn, "large").unwrap());
    set_builtin_flag_enabled(&conn, "new_merchant", false).unwrap();
    assert!(!builtin_flag_enabled(&conn, "new_merchant").unwrap());
    set_builtin_flag_enabled(&conn, "new_merchant", true).unwrap();
    assert!(builtin_flag_enabled(&conn, "new_merchant").unwrap());
    // Unknown kinds are refused.
    let bogus = set_builtin_flag_enabled(&conn, "custom", false);
    assert!(matches!(bogus, Err(DbError::InvalidFlagRule(_))));
}
