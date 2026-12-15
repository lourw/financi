use financi_core::AccountKind;

use super::{NewFlagRule, create_flag_rule, list_flag_rules};
use super::{delete_flag_rule, set_flag_rule_enabled, update_flag_rule};
use crate::DbError;

fn rule(name: &str, cents: i64) -> NewFlagRule {
    NewFlagRule {
        name: name.into(),
        min_amount_cents: cents,
        ..Default::default()
    }
}

#[test]
fn creates_and_lists_rules_by_name() {
    let conn = crate::open_in_memory().unwrap();
    create_flag_rule(&conn, &rule("  Big groceries  ", 50_000)).unwrap();
    let mut pat = rule("aerospace", 10_000);
    pat.merchant_pattern = Some("  ".into());
    create_flag_rule(&conn, &pat).unwrap();
    let got = list_flag_rules(&conn).unwrap();
    assert_eq!(
        got.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["aerospace", "Big groceries"],
        "name trimmed on insert, list ordered by lower(name)"
    );
    assert!(got[1].enabled && got[1].min_amount_cents == 50_000);
    assert!(got[0].merchant_pattern.is_none(), "pattern stored NULL");
}

#[test]
fn refuses_duplicate_name_any_case() {
    let conn = crate::open_in_memory().unwrap();
    create_flag_rule(&conn, &rule("Coffee", 1_000)).unwrap();
    let err = create_flag_rule(&conn, &rule(" COFFEE ", 2_000)).unwrap_err();
    assert!(matches!(&err, DbError::InvalidFlagRule(m)
            if m == "A flag named COFFEE already exists"));
    assert_eq!(list_flag_rules(&conn).unwrap().len(), 1);
}

#[test]
fn refuses_non_positive_amount() {
    let conn = crate::open_in_memory().unwrap();
    for cents in [0, -5] {
        let err = create_flag_rule(&conn, &rule("x", cents)).unwrap_err();
        assert!(matches!(err, DbError::InvalidFlagRule(_)), "{cents}");
    }
    let blank = create_flag_rule(&conn, &rule("   ", 100)).unwrap_err();
    assert!(matches!(blank, DbError::InvalidFlagRule(_)), "blank name");
    assert!(list_flag_rules(&conn).unwrap().is_empty());
}

#[test]
fn updates_and_toggles_a_rule() {
    let conn = crate::open_in_memory().unwrap();
    let id = create_flag_rule(&conn, &rule("Big groceries", 50_000)).unwrap();
    create_flag_rule(&conn, &rule("Other", 1_000)).unwrap();
    set_flag_rule_enabled(&conn, id, false).unwrap();
    let mut upd = rule("  Huge groceries  ", 60_000);
    upd.merchant_pattern = Some("  ".into());
    update_flag_rule(&conn, id, &upd).unwrap();
    let got = list_flag_rules(&conn).unwrap();
    assert_eq!(got[0].name, "Huge groceries", "trim + updated in place");
    assert_eq!(got[0].min_amount_cents, 60_000);
    assert!(!got[0].enabled, "update keeps enabled=false");
    assert!(got[0].merchant_pattern.is_none(), "empty pattern NULL");
    assert!(matches!(update_flag_rule(&conn, id, &rule("OTHER", 1)),
        Err(DbError::InvalidFlagRule(m)) if m == "A flag named OTHER already exists"));
    let bad = update_flag_rule(&conn, id, &rule("x", 0)).unwrap_err();
    assert!(matches!(bad, DbError::InvalidFlagRule(_)), "validates");
}

#[test]
fn unknown_rule_is_refused() {
    let conn = crate::open_in_memory().unwrap();
    for e in [
        update_flag_rule(&conn, 7, &rule("x", 100)),
        set_flag_rule_enabled(&conn, 7, true),
        delete_flag_rule(&conn, 7),
    ] {
        assert!(matches!(&e, Err(DbError::InvalidFlagRule(m)) if m == "unknown flag rule"));
    }
}

#[test]
fn delete_removes_its_flags() {
    let conn = crate::open_in_memory().unwrap();
    let acct = crate::create_account(&conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    let id = create_flag_rule(&conn, &rule("Spendy", 1_000)).unwrap();
    let count = || conn.query_row("SELECT COUNT(*) FROM flags", [], |r| r.get::<_, i64>(0));
    let seed = format!(
        "INSERT INTO imports (id, account_id, parser_id, file_name, imported_at, header_raw,
         encoding, has_bom, line_ending, trailing_newline, row_count) VALUES (1, {acct},
         'amex', 'c.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 1); INSERT INTO transactions
         (id, account_id, import_id, source_line, raw_bytes, row_hash, posted_date, amount_cents,
         description_raw) VALUES (1, {acct}, 1, 0, X'00', 'h1', '2026-10-31', -5000, 'BIG CO');
         INSERT INTO flags (transaction_id, kind, rule_id) VALUES (1, 'custom', {id});"
    );
    conn.execute_batch(&seed).unwrap();
    assert_eq!(count().unwrap(), 1, "custom flag seeded");
    delete_flag_rule(&conn, id).unwrap();
    assert_eq!(count().unwrap(), 0, "flags cascade with the rule");
}
