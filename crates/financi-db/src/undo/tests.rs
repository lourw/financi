use rusqlite::{Connection, Params};

use super::{begin_action, clear_undo, discard_action, end_action, undo_action, undo_last};
use crate::DbError;

/// A database with one account, one import, an expense category and no
/// transactions.
fn setup() -> Connection {
    let conn = crate::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO accounts (account_key, institution_id, name, kind)
         VALUES ('acct-1', 1, 'Cobalt', 'credit_card')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO categories (name, parent_id, kind) VALUES ('Groceries', NULL, 'expense')",
        [],
    )
    .unwrap();
    conn
}

fn insert_tx(conn: &Connection) -> i64 {
    let n: i64 = count(conn, "SELECT count(*) FROM transactions", []);
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                   row_hash, posted_date, amount_cents, description_raw)
         VALUES (1, 1, 0, X'00', ?1, '2026-11-01', -1000, 'ROW')",
        [format!("hash-{n}")],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn count<P: Params>(conn: &Connection, sql: &str, params: P) -> i64 {
    conn.query_row(sql, params, |r| r.get(0)).unwrap()
}

/// The category id of 'Groceries' (ids 1..3 are the system transfer ones).
fn grocery_id(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT id FROM categories WHERE name = 'Groceries'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn transactions_update_round_trip() {
    let conn = setup();
    let tx = insert_tx(&conn);
    let action = begin_action(&conn, "categorize").unwrap();
    let groceries = grocery_id(&conn);
    conn.execute(
        "UPDATE transactions SET category_id = ?1, category_locked = 1 WHERE id = ?2",
        (groceries, tx),
    )
    .unwrap();
    end_action(&conn).unwrap();
    assert_eq!(undo_last(&conn).unwrap(), Some(action));
    let (cat, locked): (Option<i64>, i64) = conn
        .query_row(
            "SELECT category_id, category_locked FROM transactions WHERE id = ?1",
            [tx],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(cat, None);
    assert_eq!(locked, 0);
}

#[test]
fn transactions_multiple_changes_replay_in_reverse() {
    let conn = setup();
    let tx = insert_tx(&conn);
    let groceries = grocery_id(&conn);
    let action = begin_action(&conn, "twice").unwrap();
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        (groceries, tx),
    )
    .unwrap();
    conn.execute(
        "UPDATE transactions SET category_locked = 1 WHERE id = ?1",
        [tx],
    )
    .unwrap();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    let (cat, locked): (Option<i64>, i64) = conn
        .query_row(
            "SELECT category_id, category_locked FROM transactions WHERE id = ?1",
            [tx],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((cat, locked), (None, 0));
}

#[test]
fn transactions_insert_round_trip() {
    let conn = setup();
    insert_tx(&conn); // outside any action: this one must survive
    begin_action(&conn, "added").unwrap();
    insert_tx(&conn);
    end_action(&conn).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM transactions", []), 2);
    undo_last(&conn).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM transactions", []), 1);
}

#[test]
fn transactions_delete_round_trip() {
    let conn = setup();
    let tx = insert_tx(&conn);
    begin_action(&conn, "delete").unwrap();
    conn.execute("DELETE FROM transactions WHERE id = ?1", [tx])
        .unwrap();
    end_action(&conn).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM transactions", []), 0);
    undo_last(&conn).unwrap();
    let hash: String = conn
        .query_row(
            "SELECT row_hash FROM transactions WHERE id = ?1",
            [tx],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(hash, "hash-0");
}

#[test]
fn untracked_column_change_is_not_logged() {
    let conn = setup();
    let tx = insert_tx(&conn);
    begin_action(&conn, "merchant").unwrap();
    conn.execute("UPDATE transactions SET merchant = 'A' WHERE id = ?1", [tx])
        .unwrap();
    end_action(&conn).unwrap();
    // Nothing tracked changed, so the action recorded no entries and was dropped.
    assert_eq!(undo_last(&conn).unwrap(), None);
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_actions", []), 0);
}

#[test]
fn categories_round_trip() {
    let conn = setup();
    let cat = grocery_id(&conn);

    let action = begin_action(&conn, "rename").unwrap();
    conn.execute("UPDATE categories SET name = 'Food' WHERE id = ?1", [cat])
        .unwrap();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM categories WHERE name = 'Groceries'",
            []
        ),
        1
    );

    let action = begin_action(&conn, "new category").unwrap();
    conn.execute(
        "INSERT INTO categories (name, parent_id, kind) VALUES ('Gifts', NULL, 'expense')",
        [],
    )
    .unwrap();
    let new = conn.last_insert_rowid();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM categories WHERE id = ?1",
            [new]
        ),
        0
    );

    let action = begin_action(&conn, "delete category").unwrap();
    conn.execute("DELETE FROM categories WHERE id = ?1", [cat])
        .unwrap();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    let kind: String = conn
        .query_row("SELECT kind FROM categories WHERE id = ?1", [cat], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(kind, "expense");
}

#[test]
fn category_rules_round_trip() {
    let conn = setup();
    let cat = grocery_id(&conn);

    let action = begin_action(&conn, "add rule").unwrap();
    conn.execute(
        "INSERT INTO category_rules (pattern, category_id, priority, is_regex)
         VALUES ('COOP', ?1, 3, 0)",
        [cat],
    )
    .unwrap();
    let added = conn.last_insert_rowid();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM category_rules WHERE id = ?1",
            [added]
        ),
        0
    );

    // Update round-trip on a rule made outside any action.
    conn.execute(
        "INSERT INTO category_rules (pattern, category_id, priority, is_regex)
         VALUES ('METRO', ?1, 1, 0)",
        [cat],
    )
    .unwrap();
    let rule = conn.last_insert_rowid();
    let action = begin_action(&conn, "edit rule").unwrap();
    conn.execute(
        "UPDATE category_rules SET pattern = 'METRO MARKET', priority = 2 WHERE id = ?1",
        [rule],
    )
    .unwrap();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    let (pattern, priority): (String, i64) = conn
        .query_row(
            "SELECT pattern, priority FROM category_rules WHERE id = ?1",
            [rule],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((pattern.as_str(), priority), ("METRO", 1));

    let action = begin_action(&conn, "delete rule").unwrap();
    conn.execute("DELETE FROM category_rules WHERE id = ?1", [rule])
        .unwrap();
    end_action(&conn).unwrap();
    undo_action(&conn, action).unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT count(*) FROM category_rules WHERE id = ?1",
            [rule]
        ),
        1
    );
}

#[test]
fn inactive_changes_are_not_logged() {
    let conn = setup();
    let tx = insert_tx(&conn);
    conn.execute(
        "UPDATE transactions SET category_locked = 1 WHERE id = ?1",
        [tx],
    )
    .unwrap();
    assert_eq!(undo_last(&conn).unwrap(), None);
    let locked: i64 = conn
        .query_row(
            "SELECT category_locked FROM transactions WHERE id = ?1",
            [tx],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(locked, 1);
}

#[test]
fn journal_is_capped_at_twenty_actions() {
    let conn = setup();
    let txs: Vec<i64> = (0..25).map(|_| insert_tx(&conn)).collect();
    for tx in &txs {
        begin_action(&conn, "lock").unwrap();
        conn.execute(
            "UPDATE transactions SET category_locked = 1 WHERE id = ?1",
            [*tx],
        )
        .unwrap();
        end_action(&conn).unwrap();
    }
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_actions", []), 20);
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_log", []), 20);
    for _ in 0..20 {
        assert!(undo_last(&conn).unwrap().is_some());
    }
    assert_eq!(undo_last(&conn).unwrap(), None);
    // The first five actions were trimmed, so their changes are permanent.
    let locked: i64 = conn
        .query_row(
            "SELECT category_locked FROM transactions WHERE id = ?1",
            [txs[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(locked, 1);
    // The most recent action was undone by the loop above.
    let locked: i64 = conn
        .query_row(
            "SELECT category_locked FROM transactions WHERE id = ?1",
            [txs[24]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(locked, 0);
}

#[test]
fn stale_undo_is_refused_until_the_newer_action_is_undone() {
    let conn = setup();
    let tx = insert_tx(&conn);
    let groceries = grocery_id(&conn);
    let first = begin_action(&conn, "first").unwrap();
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        (groceries, tx),
    )
    .unwrap();
    end_action(&conn).unwrap();
    let second = begin_action(&conn, "second").unwrap();
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [tx])
        .unwrap();
    end_action(&conn).unwrap();

    let err = undo_action(&conn, first).unwrap_err();
    assert!(matches!(err, DbError::UndoBlocked { .. }));
    assert!(err.to_string().contains("second"));

    // Undoing the newer action first clears the conflict.
    assert_eq!(undo_last(&conn).unwrap(), Some(second));
    undo_action(&conn, first).unwrap();
    let (cat, hidden): (Option<i64>, i64) = conn
        .query_row(
            "SELECT category_id, hidden FROM transactions WHERE id = ?1",
            [tx],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((cat, hidden), (None, 0));
}

#[test]
fn undo_replay_is_not_journaled() {
    let conn = setup();
    let tx = insert_tx(&conn);
    begin_action(&conn, "hide").unwrap();
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [tx])
        .unwrap();
    end_action(&conn).unwrap();
    undo_last(&conn).unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_log", []), 0);
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_actions", []), 0);
}

#[test]
fn clear_undo_empties_the_journal_without_reverting() {
    let conn = setup();
    let tx = insert_tx(&conn);
    begin_action(&conn, "hide").unwrap();
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [tx])
        .unwrap();
    end_action(&conn).unwrap();
    clear_undo(&conn).unwrap();
    assert_eq!(undo_last(&conn).unwrap(), None);
    let hidden: i64 = conn
        .query_row("SELECT hidden FROM transactions WHERE id = ?1", [tx], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(hidden, 1);
}

#[test]
fn unknown_action_id_is_an_error() {
    let conn = setup();
    let err = undo_action(&conn, 999).unwrap_err();
    assert!(matches!(err, DbError::UnknownUndoAction(999)));
}

#[test]
fn discard_action_drops_the_active_action() {
    let conn = setup();
    let tx = insert_tx(&conn);
    let _ = begin_action(&conn, "failed write").unwrap();
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [tx])
        .unwrap();
    discard_action(&conn).unwrap();
    // The action and its entries are gone; nothing can be undone, and
    // journaling is off again.
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_actions", []), 0);
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_log", []), 0);
    assert_eq!(undo_last(&conn).unwrap(), None);
    conn.execute("UPDATE transactions SET hidden = 0 WHERE id = ?1", [tx])
        .unwrap();
    assert_eq!(count(&conn, "SELECT count(*) FROM undo_log", []), 0);
}
