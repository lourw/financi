//! Flag-detection tests: each kind, settings-backed thresholds, idempotence
//! (dismissed survives re-run, re-import adds none), exclusions (transfers,
//! hidden) and the undo cascade — plus the AC5 queries: the list's join and
//! order, status moves and the open count.

use rusqlite::Connection;

use financi_core::{AccountKind, CategoryKind, RawFile, read_raw_file};
use financi_parsers::amex::Amex;

use crate::categories::{create_child, create_parent};
use crate::import::{CommitOptions, ImportOutcome, commit_import, undo_last_import};
use crate::settings;
use crate::{create_account, open_in_memory};

use super::{
    BACKFILLED_KEY, DEFAULT_FEE_KEYWORDS, DEFAULT_LARGE_MULTIPLE, detect_all_flags, detect_flags,
    list_flags, open_flag_count, set_flag_status,
};

pub(super) fn setup() -> (Connection, i64) {
    let conn = open_in_memory().unwrap();
    let account = create_account(&conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    (conn, account)
}

pub(super) fn add_import(conn: &Connection, account: i64, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', ?2, '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 1)",
        (account, name),
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Insert a transaction directly: unit tests control pairing, hiding and
/// categories by hand instead of running the whole pipeline.
pub(super) fn add_txn(
    conn: &Connection,
    account: i64,
    import: i64,
    merchant: &str,
    desc: &str,
    cents: i64,
) -> i64 {
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                   posted_date, amount_cents, description_raw, merchant)
         VALUES (?1, ?2, 0, X'00', ?3, '2026-10-31', ?4, ?5, ?6)",
        (
            account,
            import,
            uuid::Uuid::new_v4().to_string(),
            cents,
            desc,
            merchant,
        ),
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Same as [`add_txn`] but with an explicit posted date, for the
/// backfill's 90-day window.
fn add_txn_at(
    conn: &Connection,
    account: i64,
    import: i64,
    merchant: &str,
    desc: &str,
    cents: i64,
    date: &str,
) -> i64 {
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                   posted_date, amount_cents, description_raw, merchant)
         VALUES (?1, ?2, 0, X'00', ?3, ?6, ?4, ?5, ?7)",
        (
            account,
            import,
            uuid::Uuid::new_v4().to_string(),
            cents,
            desc,
            date,
            merchant,
        ),
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn kinds(conn: &Connection, txn: i64) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT kind FROM flags WHERE transaction_id = ?1 ORDER BY kind")
        .unwrap();
    stmt.query_map([txn], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn flag_detail(conn: &Connection, txn: i64, kind: &str) -> Option<String> {
    conn.query_row(
        "SELECT detail FROM flags WHERE transaction_id = ?1 AND kind = ?2",
        (txn, kind),
        |r| r.get::<_, String>(0),
    )
    .ok()
}

fn count_flags(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM flags", [], |r| r.get(0))
        .unwrap()
}

const HEADER: &str = "Date,Date Processed,Description,Amount";

fn csv(rows: &[&str]) -> RawFile {
    let text = std::iter::once(HEADER)
        .chain(rows.iter().copied())
        .collect::<Vec<_>>()
        .join("\n");
    read_raw_file(text.as_bytes()).unwrap()
}

fn import(conn: &mut Connection, account: i64, file: &RawFile) -> ImportOutcome {
    commit_import(
        conn,
        account,
        &Amex,
        file,
        "activity.csv",
        "2026-11-07T12:00:00",
        CommitOptions::default(),
    )
    .unwrap()
}

#[test]
fn large_charge_against_merchant_median() {
    let (conn, account) = setup();
    let past = add_import(&conn, account, "past.csv");
    for cents in [-1000, -2000, -3000] {
        add_txn(
            &conn,
            account,
            past,
            "COFFEE",
            "COFFEE SHOP          VANCOUVER",
            cents,
        );
    }
    let fresh = add_import(&conn, account, "new.csv");
    // Median 2000 -> threshold 3 x 2000: 7000 is out, 5000 is not.
    let big = add_txn(
        &conn,
        account,
        fresh,
        "COFFEE",
        "COFFEE SHOP          VANCOUVER",
        -7000,
    );
    let ok = add_txn(
        &conn,
        account,
        fresh,
        "COFFEE",
        "COFFEE SHOP          VANCOUVER",
        -5000,
    );
    // Income is never "large" (medians are computed over expenses).
    let income = add_txn(&conn, account, fresh, "COFFEE", "COFFEE REFUND", 90000);
    assert_eq!(detect_flags(&conn, fresh).unwrap(), 1);
    assert_eq!(kinds(&conn, big), ["large"]);
    assert_eq!(
        flag_detail(&conn, big, "large").unwrap(),
        "3.5\u{d7} the usual $20.00"
    );
    assert!(kinds(&conn, ok).is_empty());
    assert!(kinds(&conn, income).is_empty());
}

#[test]
fn large_falls_back_to_category_median() {
    let (conn, account) = setup();
    let dining = create_parent(&conn, "Dining", CategoryKind::Expense).unwrap();
    let past = add_import(&conn, account, "past.csv");
    // COFFEE has only two past charges (< 3); the Dining category has five.
    let in_dining = |conn: &Connection, merchant: &str, cents: i64| {
        let id = add_txn(conn, account, past, merchant, "DINING OUT", cents);
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (dining, id),
        )
        .unwrap();
    };
    for cents in [-1000, -1500] {
        in_dining(&conn, "COFFEE", cents);
    }
    for cents in [-2000, -4000, -6000] {
        in_dining(&conn, "GROCER", cents);
    }
    let fresh = add_import(&conn, account, "new.csv");
    // Category median 2000 -> 16000 is 8x the usual $20.00.
    let big = add_txn(
        &conn,
        account,
        fresh,
        "COFFEE",
        "COFFEE SHOP          VANCOUVER",
        -16000,
    );
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        (dining, big),
    )
    .unwrap();
    // A row with no merchant history *and* no category has no median at all.
    let lone = add_txn(&conn, account, fresh, "NEWCO", "NEWCO STORE", -999999);
    detect_flags(&conn, fresh).unwrap();
    assert_eq!(
        flag_detail(&conn, big, "large").unwrap(),
        "8.0\u{d7} the usual $20.00 for the category"
    );
    assert_eq!(kinds(&conn, lone), ["new_merchant"]);
}

#[test]
fn new_merchant_flagged_once_only() {
    let (conn, account) = setup();
    let first = add_import(&conn, account, "one.csv");
    let a = add_txn(&conn, account, first, "NOODLES", "NOODLE HOUSE", -1000);
    let b = add_txn(&conn, account, first, "NOODLES", "NOODLE HOUSE", -1200);
    assert_eq!(detect_flags(&conn, first).unwrap(), 1);
    assert_eq!(kinds(&conn, a), ["new_merchant"]);
    assert_eq!(
        flag_detail(&conn, a, "new_merchant").unwrap(),
        "First charge at NOODLES"
    );
    // The same merchant appearing later in the same import is not new again.
    assert!(kinds(&conn, b).is_empty());
    // And the next import knows it too.
    let second = add_import(&conn, account, "two.csv");
    let c = add_txn(&conn, account, second, "NOODLES", "NOODLE HOUSE", -900);
    assert_eq!(detect_flags(&conn, second).unwrap(), 0);
    assert!(kinds(&conn, c).is_empty());
}

#[test]
fn only_the_imports_new_rows_are_detected() {
    let (conn, account) = setup();
    let past = add_import(&conn, account, "past.csv");
    let old = add_txn(&conn, account, past, "OLDCO", "OLDCO STORE", -1000000);
    let fresh = add_import(&conn, account, "new.csv");
    let new = add_txn(&conn, account, fresh, "NEWCO", "NEWCO STORE", -100);
    assert_eq!(detect_flags(&conn, fresh).unwrap(), 1);
    assert_eq!(kinds(&conn, new), ["new_merchant"]);
    // The undetected older import is left alone.
    assert!(kinds(&conn, old).is_empty());
}

#[test]
fn fx_and_fee_flags() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "fees.csv");
    let usd = add_txn(&conn, account, imp, "HOTEL", "HOTEL NEW WEST", -5000);
    conn.execute(
        "UPDATE transactions SET original_currency = 'USD' WHERE id = ?1",
        [usd],
    )
    .unwrap();
    let fx_kw = add_txn(&conn, account, imp, "AMEX", "FX FEE 1.5 PCT", -150);
    let interest = add_txn(&conn, account, imp, "BANK", "INTEREST CHARGE", -899);
    let annual = add_txn(&conn, account, imp, "AMEX", "Annual Fee", -9900);
    let nsf = add_txn(&conn, account, imp, "BANK", "NSF 45.00", -4500);
    // Same currency as the account (case-insensitive) is not foreign.
    let same = add_txn(&conn, account, imp, "SHOP", "SHOP MART", -2000);
    conn.execute(
        "UPDATE transactions SET original_currency = 'cad' WHERE id = ?1",
        [same],
    )
    .unwrap();
    detect_flags(&conn, imp).unwrap();
    // Merchants here are all new too; assert on the fx_fee kind under test.
    assert!(kinds(&conn, usd).contains(&"fx_fee".to_string()));
    assert_eq!(
        flag_detail(&conn, usd, "fx_fee").unwrap(),
        "Foreign currency USD"
    );
    for row in [fx_kw, interest, annual, nsf] {
        assert!(kinds(&conn, row).contains(&"fx_fee".to_string()));
    }
    assert_eq!(
        flag_detail(&conn, interest, "fx_fee").unwrap(),
        "Fee keyword \"interest\""
    );
    assert!(!kinds(&conn, same).contains(&"fx_fee".to_string()));
}

#[test]
fn dismissed_flags_survive_rerun() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "one.csv");
    let row = add_txn(&conn, account, imp, "NEWCO", "NEWCO STORE", -100);
    assert_eq!(detect_flags(&conn, imp).unwrap(), 1);
    conn.execute(
        "UPDATE flags SET status = 'dismissed' WHERE transaction_id = ?1",
        [row],
    )
    .unwrap();
    // Re-detection never brings a dismissed flag back, and adds no row.
    assert_eq!(detect_flags(&conn, imp).unwrap(), 0);
    assert_eq!(count_flags(&conn), 1);
    let status: String = conn
        .query_row(
            "SELECT status FROM flags WHERE transaction_id = ?1",
            [row],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "dismissed");
}

#[test]
fn thresholds_come_from_settings() {
    let (conn, account) = setup();
    // AC2 defaults.
    assert_eq!(DEFAULT_LARGE_MULTIPLE, 3.0);
    assert_eq!(
        DEFAULT_FEE_KEYWORDS,
        "fx fee,foreign transaction,interest,nsf,late fee,annual fee"
    );
    let past = add_import(&conn, account, "past.csv");
    for cents in [-1000, -2000, -3000] {
        add_txn(&conn, account, past, "COFFEE", "COFFEE SHOP", cents);
    }
    let fresh = add_import(&conn, account, "new.csv");
    let big = add_txn(&conn, account, fresh, "COFFEE", "COFFEE SHOP", -7000);
    settings::set(&conn, "flags.large_multiple", "10").unwrap();
    detect_flags(&conn, fresh).unwrap();
    assert!(kinds(&conn, big).is_empty());
    settings::set(&conn, "flags.large_multiple", "2").unwrap();
    detect_flags(&conn, fresh).unwrap();
    assert_eq!(kinds(&conn, big), ["large"]);

    // Custom keyword list replaces the defaults entirely.
    settings::set(&conn, "flags.fee_keywords", "coffee").unwrap();
    let fees = add_import(&conn, account, "fees.csv");
    let coffee = add_txn(&conn, account, fees, "BEANERY", "BEANERY COFFEE", -500);
    let interest = add_txn(&conn, account, fees, "BANK", "INTEREST CHARGE", -899);
    detect_flags(&conn, fees).unwrap();
    assert!(kinds(&conn, coffee).contains(&"fx_fee".to_string()));
    assert!(!kinds(&conn, interest).contains(&"fx_fee".to_string()));
}

#[test]
fn transfers_and_hidden_are_never_flagged() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "mixed.csv");
    let hidden = add_txn(&conn, account, imp, "GHOST", "GHOST STORE", -100000);
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [hidden])
        .unwrap();
    // A paired transfer: huge, and both merchants are new.
    let out_row = add_txn(&conn, account, imp, "MOVEOUT", "TRANSFER OUT", -100000);
    let in_row = add_txn(&conn, account, imp, "MOVEIN", "TRANSFER IN", 100000);
    conn.execute(
        "UPDATE transactions SET transfer_pair_id = ?1 WHERE id = ?2",
        (in_row, out_row),
    )
    .unwrap();
    conn.execute(
        "UPDATE transactions SET transfer_pair_id = ?1 WHERE id = ?2",
        (out_row, in_row),
    )
    .unwrap();
    // A locked card-payment row: transfer category but not (yet) paired.
    // "Transfers" is the built-in category from migration 0002.
    let transfers: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE name = 'Transfers' AND parent_id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let card_pay = add_txn(
        &conn,
        account,
        imp,
        "CARDPAY",
        "CREDIT CARD PAYMENT",
        -100000,
    );
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        (transfers, card_pay),
    )
    .unwrap();
    assert_eq!(detect_flags(&conn, imp).unwrap(), 0);
    assert_eq!(count_flags(&conn), 0);
}

#[test]
fn re_import_adds_no_flags() {
    let (mut conn, account) = setup();
    let file = csv(&[
        "06 Nov 2026,06 Nov 2026,BEANERY COFFEE          VANCOUVER,5.75",
        "05 Nov 2026,05 Nov 2026,\"SHOP, INC               TORONTO\",42.10",
    ]);
    let out = import(&mut conn, account, &file);
    assert_eq!(out.inserted, 2);
    // commit_import ran detection itself: two brand-new merchants.
    assert_eq!(count_flags(&conn), 2);
    let out2 = import(&mut conn, account, &file);
    assert_eq!(out2.import_id, None);
    assert_eq!(out2.inserted, 0);
    assert_eq!(count_flags(&conn), 2);
}

#[test]
fn undo_import_removes_its_flags() {
    let (mut conn, account) = setup();
    let file = csv(&["06 Nov 2026,06 Nov 2026,BEANERY COFFEE          VANCOUVER,5.75"]);
    let out = import(&mut conn, account, &file);
    assert_eq!(count_flags(&conn), 1);
    let undone = undo_last_import(&mut conn, account, out.import_id.unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(undone.removed, 1);
    // Flags cascade with the rows (and the undo's re-detection adds none).
    assert_eq!(count_flags(&conn), 0);
}

#[test]
fn child_category_merchant_still_uses_merchant_median() {
    // 3+ merchant rows win over the category pool even with a child category.
    let (conn, account) = setup();
    let parent = create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
    let groceries = create_child(&conn, parent, "Groceries").unwrap();
    let past = add_import(&conn, account, "past.csv");
    for cents in [-1000, -2000, -3000] {
        let id = add_txn(&conn, account, past, "MARKET", "MARKET GROCERIES", cents);
        conn.execute(
            "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
            (groceries, id),
        )
        .unwrap();
    }
    let fresh = add_import(&conn, account, "new.csv");
    let big = add_txn(&conn, account, fresh, "MARKET", "MARKET GROCERIES", -7000);
    conn.execute(
        "UPDATE transactions SET category_id = ?1 WHERE id = ?2",
        (groceries, big),
    )
    .unwrap();
    detect_flags(&conn, fresh).unwrap();
    assert_eq!(
        flag_detail(&conn, big, "large").unwrap(),
        "3.5\u{d7} the usual $20.00"
    );
}

#[test]
fn backfill_runs_once() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "old.csv");
    let fee = add_txn_at(
        &conn,
        account,
        imp,
        "BANK",
        "INTEREST CHARGE",
        -899,
        "2026-11-30",
    );
    assert_eq!(detect_all_flags(&conn).unwrap(), 1);
    assert_eq!(kinds(&conn, fee), ["fx_fee"]);
    // A second run never re-detects, even for rows added after the first.
    let later = add_txn_at(
        &conn,
        account,
        imp,
        "BANK",
        "LATE FEE 35.00",
        -3500,
        "2026-11-30",
    );
    assert_eq!(detect_all_flags(&conn).unwrap(), 0);
    assert_eq!(count_flags(&conn), 1);
    assert!(kinds(&conn, later).is_empty());
    assert!(settings::get(&conn, BACKFILLED_KEY).unwrap().is_some());
}

#[test]
fn backfill_skips_new_merchant() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "old.csv");
    let newco = add_txn_at(
        &conn,
        account,
        imp,
        "NEWCO",
        "NEWCO STORE",
        -100,
        "2026-11-30",
    );
    let fee = add_txn_at(
        &conn,
        account,
        imp,
        "BANK",
        "NSF 45.00",
        -4500,
        "2026-11-29",
    );
    // AC4: the upgrade backfill only produces large and fx_fee flags.
    assert_eq!(detect_all_flags(&conn).unwrap(), 1);
    assert!(kinds(&conn, newco).is_empty());
    assert_eq!(kinds(&conn, fee), ["fx_fee"]);
    // New-merchant flags come only from imports after the feature ships.
    detect_flags(&conn, imp).unwrap();
    assert_eq!(kinds(&conn, newco), ["new_merchant"]);
}

#[test]
fn backfill_limited_to_90_days() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "old.csv");
    // Window anchors on the newest transaction (30 Nov), reaching back to
    // 1 Sep inclusive.
    add_txn_at(
        &conn,
        account,
        imp,
        "SHOP",
        "SHOP MART",
        -1000,
        "2026-11-30",
    );
    for cents in [-1000, -2000, -3000] {
        add_txn_at(
            &conn,
            account,
            imp,
            "COFFEE",
            "COFFEE SHOP",
            cents,
            "2026-11-20",
        );
    }
    let big = add_txn_at(
        &conn,
        account,
        imp,
        "COFFEE",
        "COFFEE SHOP",
        -7000,
        "2026-11-25",
    );
    let edge = add_txn_at(
        &conn,
        account,
        imp,
        "BANK",
        "INTEREST CHARGE",
        -899,
        "2026-09-01",
    );
    let old = add_txn_at(
        &conn,
        account,
        imp,
        "BANK",
        "INTEREST CHARGE",
        -899,
        "2026-08-31",
    );
    assert_eq!(detect_all_flags(&conn).unwrap(), 2);
    assert_eq!(kinds(&conn, big), ["large"]);
    assert_eq!(kinds(&conn, edge), ["fx_fee"]);
    assert!(kinds(&conn, old).is_empty());
}

// ---- AC5: the list page's queries and actions ----

fn add_flag(conn: &Connection, txn: i64, kind: &str, detail: &str) -> i64 {
    conn.execute(
        "INSERT INTO flags (transaction_id, kind, detail) VALUES (?1, ?2, ?3)",
        (txn, kind, detail),
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn list_flags_newest_first_with_transaction_fields() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "q.csv");
    // Insert oldest first, so the id order is the reverse of the wanted
    // date order and the sort has to earn its keep.
    let old = add_txn_at(
        &conn,
        account,
        imp,
        "MARKET",
        "MARKET",
        -10_000,
        "2026-09-01",
    );
    let mid = add_txn_at(
        &conn,
        account,
        imp,
        "COFFEE",
        "COFFEE",
        -20_000,
        "2026-10-15",
    );
    let new = add_txn_at(&conn, account, imp, "HOTEL", "HOTEL", -30_000, "2026-11-02");
    let f_old = add_flag(&conn, old, "large", "3.5× the usual $100.00");
    let f_mid = add_flag(&conn, mid, "new_merchant", "First charge at COFFEE");
    let f_new = add_flag(&conn, new, "fx_fee", "Foreign currency JPY");
    // Same-date tie against the newest row: the newer flag id leads.
    let same = add_txn_at(&conn, account, imp, "BANK", "INTEREST", -500, "2026-11-02");
    let f_same = add_flag(&conn, same, "fx_fee", "Fee keyword \"interest\"");

    let rows = list_flags(&conn, None).unwrap();
    assert_eq!(
        rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        [f_same, f_new, f_mid, f_old],
        "flags must come back newest posted date first, newer flag first on ties"
    );
    let r = rows[1].clone();
    assert_eq!(r.transaction_id, new);
    assert_eq!(r.posted_date, "2026-11-02");
    assert_eq!(r.merchant.as_deref(), Some("HOTEL"));
    assert_eq!(r.amount_cents, -30_000);
    assert!(
        r.account.contains("Cobalt"),
        "account should read as Institution · Name, got {:?}",
        r.account
    );
    assert_eq!(r.kind, "fx_fee");
    assert_eq!(r.detail.as_deref(), Some("Foreign currency JPY"));
    assert_eq!(r.status, "open");
}

#[test]
fn list_flags_filters_by_status_and_set_flag_status_moves_it() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "s.csv");
    let a = add_txn(&conn, account, imp, "A", "A", -100);
    let b = add_txn(&conn, account, imp, "B", "B", -200);
    let fa = add_flag(&conn, a, "large", "d1");
    let fb = add_flag(&conn, b, "fx_fee", "d2");

    assert_eq!(list_flags(&conn, Some("open")).unwrap().len(), 2);
    assert_eq!(list_flags(&conn, Some("dismissed")).unwrap().len(), 0);

    set_flag_status(&conn, fa, "dismissed").unwrap();
    let open = list_flags(&conn, Some("open")).unwrap();
    assert_eq!(open.iter().map(|r| r.id).collect::<Vec<_>>(), [fb]);
    let dismissed = list_flags(&conn, Some("dismissed")).unwrap();
    assert_eq!(dismissed.iter().map(|r| r.id).collect::<Vec<_>>(), [fa]);

    set_flag_status(&conn, fb, "confirmed").unwrap();
    assert!(list_flags(&conn, Some("open")).unwrap().is_empty());
    assert_eq!(
        list_flags(&conn, Some("confirmed")).unwrap()[0].status,
        "confirmed"
    );

    // Unknown flag ids are refused, not silently ignored (set_hidden style).
    assert!(set_flag_status(&conn, 9999, "open").is_err());
}

#[test]
fn open_flag_count_counts_only_open_flags() {
    let (conn, account) = setup();
    let imp = add_import(&conn, account, "c.csv");
    let a = add_txn(&conn, account, imp, "A", "A", -100);
    let b = add_txn(&conn, account, imp, "B", "B", -200);
    let c = add_txn(&conn, account, imp, "C", "C", -300);
    let fa = add_flag(&conn, a, "large", "d1");
    let fb = add_flag(&conn, b, "fx_fee", "d2");
    add_flag(&conn, c, "new_merchant", "d3");

    assert_eq!(open_flag_count(&conn).unwrap(), 3);
    set_flag_status(&conn, fa, "dismissed").unwrap();
    assert_eq!(open_flag_count(&conn).unwrap(), 2);
    set_flag_status(&conn, fb, "confirmed").unwrap();
    assert_eq!(open_flag_count(&conn).unwrap(), 1);
}
