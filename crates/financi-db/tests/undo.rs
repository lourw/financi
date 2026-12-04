//! 022 AC2: every undoable write path round-trips. Each test takes a
//! full dump of the tracked tables (transactions, categories,
//! category_rules, transfer_reviews), runs the DB function behind one UI
//! write between
//! `begin_action`/`end_action` (exactly what the app's `on_db_undoable`
//! wrapper does), undoes the action, and asserts the dump is byte-equal
//! to the one taken before the action.

use financi_core::CategoryKind;
use financi_db::rules::{delete_rule_with_use, move_rules_with_use, update_rule_with_use};
use financi_db::rusqlite::Connection;
use financi_db::rusqlite::types::Value;
use financi_db::undo::{begin_action, end_action, undo_action};
use financi_db::{
    add_rule, apply_rule_from_merchant, categories, categorize_group_with_use,
    resolve_transfer_review, set_category, set_hidden, unpair_transaction,
};

fn setup() -> Connection {
    let conn = financi_db::open_in_memory().unwrap();
    account(&conn, "card", "credit_card");
    account(&conn, "chequing", "chequing");
    conn.execute(
        "INSERT INTO categories (name, parent_id, kind) VALUES ('Dining', NULL, 'expense')",
        [],
    )
    .unwrap();
    let dining = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO categories (name, parent_id, kind) VALUES ('Coffee', ?1, 'expense')",
        [dining],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO categories (name, parent_id, kind) VALUES ('Groceries', NULL, 'expense')",
        [],
    )
    .unwrap();
    let groceries = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO categories (name, parent_id, kind) VALUES ('Market', ?1, 'expense')",
        [groceries],
    )
    .unwrap();
    conn
}

fn account(conn: &Connection, key: &str, kind: &str) -> i64 {
    conn.execute(
        "INSERT INTO accounts (account_key, institution_id, name, kind) VALUES (?1, 1, ?1, ?2)",
        (key, kind),
    )
    .unwrap();
    let account = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'seed.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [account],
    )
    .unwrap();
    account
}

/// `add_tx` on the fixture's first account, unless `account_key` names
/// the chequing one.
fn add_tx(conn: &Connection, account_key: &str, description: &str, amount_cents: i64) -> i64 {
    let account_id: i64 = conn
        .query_row(
            "SELECT id FROM accounts WHERE account_key = ?1",
            [account_key],
            |r| r.get(0),
        )
        .unwrap();
    let import_id: i64 = conn
        .query_row(
            "SELECT id FROM imports WHERE account_id = ?1 LIMIT 1",
            [account_id],
            |r| r.get(0),
        )
        .unwrap();
    let n: i64 = conn
        .query_row("SELECT count(*) FROM transactions", [], |r| r.get(0))
        .unwrap();
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                   posted_date, amount_cents, description_raw)
         VALUES (?1, ?2, 0, X'00', ?3, '2026-11-01', ?4, ?5)",
        (
            account_id,
            import_id,
            format!("hash-{n}"),
            amount_cents,
            description,
        ),
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn category_id(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |r| {
        r.get(0)
    })
    .unwrap()
}

/// The full dump: every row of the four journaled tables, rowids in
/// order (`transfer_reviews` has no `id` column; its PK is its rowid).
fn dump(conn: &Connection) -> String {
    let mut out = String::new();
    for table in [
        "transactions",
        "categories",
        "category_rules",
        "transfer_reviews",
    ] {
        out.push_str("== ");
        out.push_str(table);
        out.push('\n');
        let mut stmt = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
            .unwrap();
        let width = stmt.column_count();
        let rows = stmt
            .query_map([], |r| {
                Ok((0..width)
                    .map(|i| format!("{:?}", r.get::<_, Value>(i).unwrap()))
                    .collect::<Vec<_>>()
                    .join("|"))
            })
            .unwrap();
        for row in rows {
            out.push_str(&row.unwrap());
            out.push('\n');
        }
    }
    out
}

/// Run `f` as one undoable action, then undo it (the wrapper's contract).
fn act_then_undo(conn: &mut Connection, label: &str, f: impl FnOnce(&mut Connection)) {
    let id = begin_action(conn, label).unwrap();
    f(conn);
    end_action(conn).unwrap();
    undo_action(conn, id).unwrap();
}

#[test]
fn categorize_group_round_trips() {
    let mut conn = setup();
    add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    add_tx(&conn, "card", "COFFEE SHOP A    NEW WEST", -650);
    add_tx(&conn, "card", "BISTRO NO 8    VANCOUVER", -3000);
    let before = dump(&conn);
    let coffee = category_id(&conn, "Coffee");
    act_then_undo(&mut conn, "categorize COFFEE SHOP A", |c| {
        categorize_group_with_use(c, "COFFEE SHOP A", Some("COFFEE"), false, coffee).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn bulk_categorize_from_merchant_round_trips() {
    let mut conn = setup();
    let row = add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    add_tx(&conn, "card", "COFFEE SHOP A    NEW WEST", -650);
    let coffee = category_id(&conn, "Coffee");
    set_category(&conn, row, coffee).unwrap();
    let before = dump(&conn);
    act_then_undo(&mut conn, "categorize matching rows", |c| {
        apply_rule_from_merchant(c, row, coffee).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn add_rule_round_trips() {
    let mut conn = setup();
    add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let before = dump(&conn);
    let coffee = category_id(&conn, "Coffee");
    act_then_undo(&mut conn, "add rule COFFEE", |c| {
        add_rule(c, "COFFEE", false, coffee).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn edit_rule_round_trips() {
    let mut conn = setup();
    add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let coffee = category_id(&conn, "Coffee");
    let rule = add_rule(&conn, "COFFEE", false, coffee).unwrap();
    let before = dump(&conn);
    act_then_undo(&mut conn, "edit rule COFFEE SHOP", |c| {
        update_rule_with_use(c, rule, "COFFEE SHOP", false, coffee).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn delete_rule_round_trips() {
    let mut conn = setup();
    add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let coffee = category_id(&conn, "Coffee");
    let rule = add_rule(&conn, "COFFEE", false, coffee).unwrap();
    let before = dump(&conn);
    act_then_undo(&mut conn, "delete rule COFFEE", |c| {
        delete_rule_with_use(c, rule).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn move_rules_round_trips() {
    let mut conn = setup();
    add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let coffee = category_id(&conn, "Coffee");
    let market = category_id(&conn, "Market");
    let first = add_rule(&conn, "COFFEE SHOP", false, coffee).unwrap();
    let second = add_rule(&conn, "SHOP A", false, coffee).unwrap();
    let before = dump(&conn);
    act_then_undo(&mut conn, "move 2 rules", |c| {
        move_rules_with_use(c, &[first, second], market).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn add_category_round_trips() {
    let mut conn = setup();
    let dining = category_id(&conn, "Dining");
    let before = dump(&conn);
    act_then_undo(&mut conn, "add category Books", |c| {
        categories::create_parent(c, "Books", CategoryKind::Expense).unwrap();
        categories::create_child(c, dining, "Brunch").unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn rename_category_round_trips() {
    let mut conn = setup();
    let dining = category_id(&conn, "Dining");
    let before = dump(&conn);
    act_then_undo(&mut conn, "rename category to Brunch", |c| {
        categories::rename(c, dining, "Brunch").unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn delete_category_round_trips() {
    let mut conn = setup();
    add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let coffee = category_id(&conn, "Coffee");
    let market = category_id(&conn, "Market");
    add_rule(&conn, "COFFEE", false, coffee).unwrap();
    set_category(
        &conn,
        add_tx(&conn, "card", "COFFEE BEAN    VANCOUVER", -500),
        coffee,
    )
    .unwrap();
    let before = dump(&conn);
    act_then_undo(&mut conn, "delete category Coffee", |c| {
        categories::delete_category(c, coffee, market).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn row_category_override_round_trips() {
    let mut conn = setup();
    let tx = add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let coffee = category_id(&conn, "Coffee");
    let before = dump(&conn);
    act_then_undo(&mut conn, "categorize transaction", |c| {
        set_category(c, tx, coffee).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn hide_and_unhide_round_trip() {
    let mut conn = setup();
    let tx = add_tx(&conn, "card", "COFFEE SHOP A    VANCOUVER BC", -450);
    let before = dump(&conn);
    act_then_undo(&mut conn, "hide transaction", |c| {
        set_hidden(c, tx, true).unwrap();
    });
    assert_eq!(dump(&conn), before);
    set_hidden(&conn, tx, true).unwrap();
    let hidden = dump(&conn);
    act_then_undo(&mut conn, "unhide transaction", |c| {
        set_hidden(c, tx, false).unwrap();
    });
    assert_eq!(dump(&conn), hidden);
}

/// A review row with an explicit candidate list, comma-separated (the
/// shape the pairing engine writes).
fn add_review_ids(conn: &Connection, transaction_id: i64, candidate_ids: &str) {
    conn.execute(
        "INSERT INTO transfer_reviews (transaction_id, candidate_ids) VALUES (?1, ?2)",
        (transaction_id, candidate_ids),
    )
    .unwrap();
}

/// A review row naming `candidate` for `transaction_id` (the shape the
/// pairing engine writes).
fn add_review(conn: &Connection, transaction_id: i64, candidate: i64) {
    add_review_ids(conn, transaction_id, &candidate.to_string());
}

#[test]
fn pair_transfer_round_trips() {
    let mut conn = setup();
    let card = add_tx(&conn, "card", "PAYMENT APP    ONLINE", -50_000);
    let chequing = add_tx(&conn, "chequing", "PAYMENT TO CREDIT CARD", 50_000);
    add_review(&conn, card, chequing);
    let before = dump(&conn);
    act_then_undo(&mut conn, "pair transfer", |c| {
        resolve_transfer_review(c, card, Some(chequing)).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn not_a_transfer_round_trips() {
    let mut conn = setup();
    let tx = add_tx(&conn, "card", "INTEREST CHARGE    ONLINE", -12_345);
    add_review(&conn, tx, 999);
    let before = dump(&conn);
    act_then_undo(&mut conn, "mark not a transfer", |c| {
        resolve_transfer_review(c, tx, None).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

#[test]
fn unpair_round_trips() {
    let mut conn = setup();
    let card = add_tx(&conn, "card", "PAYMENT APP    ONLINE", -50_000);
    let chequing = add_tx(&conn, "chequing", "PAYMENT TO CREDIT CARD", 50_000);
    add_review(&conn, card, chequing);
    // Pair outside any action: the baseline the undo must return to.
    resolve_transfer_review(&mut conn, card, Some(chequing)).unwrap();
    let before = dump(&conn);
    act_then_undo(&mut conn, "unpair transaction", |c| {
        unpair_transaction(c, card).unwrap();
    });
    assert_eq!(dump(&conn), before);
}

/// Pairing rewrites *every* review: the engine deletes the table and
/// recomputes, so a still-ambiguous row's review comes back narrowed to
/// the remaining candidates. Undo must restore the review table
/// exactly — the narrowed row gone, the original back (022 fix round:
/// `transfer_reviews` was not journaled, so this failed).
#[test]
fn pair_restores_reviews_the_engine_rewrote() {
    let mut conn = setup();
    let card_payment = categories::card_payment_category(&conn).unwrap();
    // Two card-payment credits (+X, `Card Payment`) and three matching
    // chequing debits (−X): each card row is ambiguous with all three.
    let c1 = add_tx(&conn, "card", "PAYMENT RECEIVED - THANK YOU", 50_000);
    let c2 = add_tx(&conn, "card", "PAYMENT RECEIVED - THANK YOU", 50_000);
    let h1 = add_tx(&conn, "chequing", "PAYMENT TO CREDIT CARD", -50_000);
    let h2 = add_tx(&conn, "chequing", "PAYMENT TO CREDIT CARD", -50_000);
    let h3 = add_tx(&conn, "chequing", "PAYMENT TO CREDIT CARD", -50_000);
    for row in [c1, c2] {
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (card_payment, row),
        )
        .unwrap();
    }
    add_review_ids(&conn, c1, &format!("{h1},{h2},{h3}"));
    add_review_ids(&conn, c2, &format!("{h1},{h2},{h3}"));
    let before = dump(&conn);
    // Pair c2 with h1: the engine's recompute narrows c1's review to
    // h2,h3 — a DELETE + INSERT on transfer_reviews inside the action.
    act_then_undo(&mut conn, "pair transfer", |c| {
        resolve_transfer_review(c, c2, Some(h1)).unwrap();
    });
    assert_eq!(dump(&conn), before);
}
