//! Item 025 AC1/AC5: notes and tags live beside the imported row —
//! `note` on `transactions`, `tags` + `transaction_tags` tables — set
//! through `set_note`, `add_tag` and `remove_tag` and summed by
//! `list_tags_with_totals`. They never touch `row_hash`, re-importing a
//! file keeps them, and the zip export/restore round-trips them.

use std::fs;
use std::path::PathBuf;

use financi_core::{AccountKind, RawFile, read_raw_file};
use financi_db::export;
use financi_db::import::{CommitOptions, commit_import};
use financi_db::rusqlite::Connection;
use financi_db::{
    DbError, MIGRATIONS, SCHEMA_VERSION, ViewFilter, add_tag, create_account,
    list_tags_with_totals, open, open_in_memory, remove_tag, set_note,
};

const AMEX_HEADER: &str = "Date,Date Processed,Description,Amount";

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("financi-notes-tags-{tag}-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn amex_file(rows: &[&str]) -> RawFile {
    let text = std::iter::once(AMEX_HEADER)
        .chain(rows.iter().copied())
        .collect::<Vec<_>>()
        .join("\n");
    read_raw_file(text.as_bytes()).unwrap()
}

fn commit(conn: &mut Connection, account_id: i64, file: &RawFile, name: &str) {
    let parser = financi_parsers::by_id("amex").unwrap();
    commit_import(
        conn,
        account_id,
        parser.as_ref(),
        file,
        name,
        "2026-11-07T12:00:00",
        CommitOptions::default(),
    )
    .unwrap();
}

/// One committed Amex account whose rows are the given `date,merchant`
/// pairs (5.00 each); returns the connection and the transaction ids in
/// insertion order.
fn seeded(tag: &str, rows: &[(&str, &str)]) -> (Connection, PathBuf, Vec<i64>) {
    let dir = temp_dir(tag);
    let mut conn = open(&dir.join("financi.sqlite")).unwrap();
    let acct = create_account(&conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    let lines: Vec<String> = rows
        .iter()
        .map(|(date, merchant)| format!("{date},{date},{merchant},5.00"))
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    commit(&mut conn, acct, &amex_file(&refs), "act.csv");
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM transactions ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    (conn, dir, ids)
}

/// Sum of `amount_cents` for one tagged set of ids, straight from the
/// rows: the expected total without assuming the parser's sign.
fn expected_total(conn: &Connection, ids: &[i64]) -> i64 {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT amount_cents FROM transactions WHERE id IN ({})",
            vec!["?"; ids.len()].join(",")
        ))
        .unwrap();
    let args: Vec<&dyn rusqlite::ToSql> = ids.iter().map(|i| i as &dyn rusqlite::ToSql).collect();
    stmt.query_map(rusqlite::params_from_iter(args), |r| r.get(0))
        .unwrap()
        .collect::<Result<Vec<i64>, _>>()
        .unwrap()
        .iter()
        .sum()
}

#[test]
fn migration_adds_note_column_and_tag_tables() {
    let conn = open_in_memory().unwrap();
    assert_eq!(SCHEMA_VERSION, MIGRATIONS.len() as u32);
    let cols: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('transactions')")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(
        cols.contains(&"note".to_string()),
        "transactions.note missing"
    );
    for table in ["tags", "transaction_tags"] {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "{table} missing");
    }
    // … links are unique per pair and cascade with the transaction.
    let acct = create_account(&conn, "amex", "Cobalt", AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'a.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [acct],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO transactions (id, account_id, import_id, source_line, raw_bytes,
                                   row_hash, posted_date, amount_cents, description_raw)
         VALUES (1, ?1, 1, 1, X'00', 'h', '2026-11-05', -500, 'COFFEE')",
        [acct],
    )
    .unwrap();
    // Tag names are unique case-insensitively …
    let err = conn
        .execute_batch("INSERT INTO tags (name) VALUES ('Trip'), ('tRIP');")
        .unwrap_err();
    assert!(err.to_string().contains("UNIQUE"), "{err}");
    conn.execute("INSERT INTO tags (id, name) VALUES (1, 'Trip')", [])
        .unwrap();
    conn.execute(
        "INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (1, 1)",
        [],
    )
    .unwrap();
    assert!(
        conn.execute(
            "INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (1, 1)",
            []
        )
        .is_err()
    );
    conn.execute("DELETE FROM transactions WHERE id = 1", [])
        .unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM transaction_tags", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0, "link should cascade");
}

#[test]
fn set_note_round_trip_and_clear() {
    let (conn, dir, ids) = seeded("note", &[("05 Nov 2026", "COFFEE")]);
    set_note(&conn, ids[0], Some("team offsite coffee")).unwrap();
    let note: Option<String> = conn
        .query_row(
            "SELECT note FROM transactions WHERE id = ?1",
            [ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(note.as_deref(), Some("team offsite coffee"));
    set_note(&conn, ids[0], None).unwrap();
    let note: Option<String> = conn
        .query_row(
            "SELECT note FROM transactions WHERE id = ?1",
            [ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(note, None);
    // Blank after trimming is the same as clearing.
    set_note(&conn, ids[0], Some("  ")).unwrap();
    let note: Option<String> = conn
        .query_row(
            "SELECT note FROM transactions WHERE id = ?1",
            [ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(note, None);

    let err = set_note(&conn, 999_999, Some("x")).unwrap_err();
    assert!(
        matches!(err, DbError::UnknownTransaction(999_999)),
        "{err:?}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn add_and_remove_tag_is_case_insensitive_and_prunes() {
    let (conn, dir, ids) = seeded(
        "tag",
        &[("05 Nov 2026", "COFFEE"), ("06 Nov 2026", "LUNCH")],
    );
    let trip = add_tag(&conn, ids[0], "Trip").unwrap();
    // NOCASE: "trip" is the same tag, on the other transaction.
    assert_eq!(add_tag(&conn, ids[1], "trip").unwrap(), trip);
    // Adding the same tag to the same row again is a no-op.
    assert_eq!(add_tag(&conn, ids[0], "TRIP").unwrap(), trip);
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM transaction_tags", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 2);

    remove_tag(&conn, ids[0], "Trip").unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transaction_tags WHERE tag_id = ?1",
            [trip],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    // Removing a link (or tag) that isn't there is a no-op; a blank name
    // is refused; an unknown transaction errors.
    remove_tag(&conn, ids[0], "Nope").unwrap();
    assert!(matches!(
        add_tag(&conn, ids[0], "  ").unwrap_err(),
        DbError::EmptyTagName
    ));
    let err = add_tag(&conn, 999_999, "Holiday").unwrap_err();
    assert!(
        matches!(err, DbError::UnknownTransaction(999_999)),
        "{err:?}"
    );

    // The last link going prunes the tag row itself.
    remove_tag(&conn, ids[1], "trip").unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM tags WHERE id = ?1", [trip], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(n, 0, "unused tag should be pruned");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn list_tags_with_totals_respects_filter() {
    let (conn, dir, ids) = seeded(
        "totals",
        &[
            ("05 Nov 2026", "COFFEE"),
            ("06 Nov 2026", "LUNCH"),
            ("06 Oct 2026", "PARK"),
        ],
    );
    add_tag(&conn, ids[0], "Food").unwrap();
    add_tag(&conn, ids[1], "Food").unwrap();
    add_tag(&conn, ids[2], "Fun").unwrap();

    let all = list_tags_with_totals(&conn, &ViewFilter::default()).unwrap();
    let food = all.iter().find(|t| t.name == "Food").unwrap();
    assert_eq!(food.count, 2);
    assert_eq!(food.total_cents, expected_total(&conn, &[ids[0], ids[1]]));
    let fun = all.iter().find(|t| t.name == "Fun").unwrap();
    assert_eq!(
        (fun.count, fun.total_cents),
        (1, expected_total(&conn, &[ids[2]]))
    );

    // A November window drops the October row.
    let nov = ViewFilter {
        from: "2026-11-01".parse().unwrap(),
        to: "2026-11-30".parse().unwrap(),
        ..ViewFilter::default()
    };
    let all = list_tags_with_totals(&conn, &nov).unwrap();
    let food = all.iter().find(|t| t.name == "Food").unwrap();
    assert_eq!(
        (food.count, food.total_cents),
        (2, expected_total(&conn, &[ids[0], ids[1]]))
    );
    assert!(
        all.iter().all(|t| t.name != "Fun"),
        "hidden-period tag listed"
    );

    // A foreign account id matches nothing (the shared filter's account list).
    let none = list_tags_with_totals(
        &conn,
        &ViewFilter {
            account_ids: vec![999_999],
            ..ViewFilter::default()
        },
    )
    .unwrap();
    assert!(none.is_empty(), "foreign account filter matched tags");

    // Hidden rows drop out of totals like in every other view.
    conn.execute("UPDATE transactions SET hidden = 1 WHERE id = ?1", [ids[0]])
        .unwrap();
    let all = list_tags_with_totals(&conn, &ViewFilter::default()).unwrap();
    let food = all.iter().find(|t| t.name == "Food").unwrap();
    assert_eq!(
        (food.count, food.total_cents),
        (1, expected_total(&conn, &[ids[1]]))
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reimport_keeps_notes_and_tags_and_hash_unchanged() {
    let (conn, dir, ids) = seeded("reimport", &[("05 Nov 2026", "COFFEE")]);
    let hash_before: String = conn
        .query_row(
            "SELECT row_hash FROM transactions WHERE id = ?1",
            [ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    set_note(&conn, ids[0], Some("daily ritual")).unwrap();
    let tag = add_tag(&conn, ids[0], "Routine").unwrap();

    // Re-importing the same file adds nothing and keeps note and tag.
    let mut conn = conn;
    commit(
        &mut conn,
        1,
        &amex_file(&["05 Nov 2026,05 Nov 2026,COFFEE,5.00"]),
        "act.csv",
    );
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1, "re-import must not duplicate rows");
    let (note, hash_after): (Option<String>, String) = conn
        .query_row(
            "SELECT note, row_hash FROM transactions WHERE id = ?1",
            [ids[0]],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(note.as_deref(), Some("daily ritual"));
    assert_eq!(hash_before, hash_after, "notes must not change row_hash");
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transaction_tags WHERE transaction_id = ?1 AND tag_id = ?2",
            rusqlite::params![ids[0], tag],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn export_and_restore_round_trips_notes_and_tags() {
    let (conn, dir, ids) = seeded("restore", &[("05 Nov 2026", "COFFEE")]);
    set_note(&conn, ids[0], Some("snapshot me")).unwrap();
    let tag = add_tag(&conn, ids[0], "Keeper").unwrap();

    let db_path = dir.join("financi.sqlite");
    let root = financi_db::master_csv::root_for_db(&db_path);
    let zip = dir.join("out.zip");
    export::export(&conn, &root, &zip, "v9.9.9-test").unwrap();

    // Lose the note and the tags, then restore the snapshot.
    let mut conn = conn;
    conn.execute("UPDATE transactions SET note = NULL", [])
        .unwrap();
    conn.execute("DELETE FROM transaction_tags", []).unwrap();
    conn.execute("DELETE FROM tags", []).unwrap();
    export::restore(&mut conn, &root, &zip).unwrap();

    let note: Option<String> = conn
        .query_row(
            "SELECT note FROM transactions WHERE id = ?1",
            [ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(note.as_deref(), Some("snapshot me"));
    let link: (i64, String) = conn
        .query_row(
            "SELECT tg.id, tg.name FROM tags tg \
             JOIN transaction_tags tt ON tt.tag_id = tg.id \
             WHERE tt.transaction_id = ?1",
            [ids[0]],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(link, (tag, "Keeper".into()));
    fs::remove_dir_all(&dir).unwrap();
}
