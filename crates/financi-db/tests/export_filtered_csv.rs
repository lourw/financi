//! AC4 (item 004): `export_filtered_csv` writes the dashboard table's rows
//! as CSV — same rows and order as `list_transactions_filtered`, signed
//! `1234.56` amounts, commas and quotes quoted, hidden rows only with
//! show-hidden, written atomically (temp file + rename).

use std::fs;
use std::path::{Path, PathBuf};

use financi_core::AccountKind;
use financi_db::categories::{create_child, create_parent};
use financi_db::export::export_filtered_csv;
use financi_db::rusqlite::{Connection, limits::Limit};
use financi_db::{
    TxSort, TxSortColumn, TxTableFilter, ViewFilter, ViewNarrow, add_tag, create_account,
    list_transactions_filtered, open_in_memory, set_hidden, set_note,
};

const HEADER: &str = "Date,Account,Merchant,Category,Subcategory,Amount,Description,Note,Tags";

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("financi-fcsv-{tag}-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// One account with its own import; rows are inserted with `add`.
fn account(conn: &Connection, institution: &str, name: &str) -> i64 {
    let id = create_account(conn, institution, name, AccountKind::CreditCard).unwrap();
    conn.execute(
        "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                              encoding, has_bom, line_ending, trailing_newline, row_count)
         VALUES (?1, 'amex', 'activity.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 0)",
        [id],
    )
    .unwrap();
    id
}

#[allow(clippy::too_many_arguments)]
fn add(
    conn: &Connection,
    account_id: i64,
    source_line: i64,
    posted_date: &str,
    merchant: &str,
    description: &str,
    amount_cents: i64,
    category_id: Option<i64>,
) -> i64 {
    conn.execute(
        "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                   posted_date, amount_cents, description_raw, merchant,
                                   category_id)
         VALUES (?1, (SELECT id FROM imports WHERE account_id = ?2), ?3, X'00', ?4,
                 ?5, ?6, ?7, ?8, ?9)",
        (
            account_id,
            account_id,
            source_line,
            uuid::Uuid::new_v4().to_string(),
            posted_date,
            amount_cents,
            description,
            merchant,
            category_id,
        ),
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// The line the export is expected to write for one listed row, quoting
/// the same way the format requires; `names` is [`category_names`].
fn expected_line(
    row: &financi_db::import::TransactionRow,
    names: &std::collections::HashMap<i64, (String, String)>,
) -> String {
    let (category, subcategory) = names.get(&row.id).cloned().unwrap_or_default();
    let quote = |value: &str| {
        if value.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    };
    let cents = row.amount_cents;
    let (sign, abs) = if cents < 0 {
        ("-", cents.unsigned_abs())
    } else {
        ("", cents as u64)
    };
    [
        row.posted_date.clone(),
        row.account.clone(),
        quote(row.merchant.as_deref().unwrap_or("")),
        quote(&category),
        quote(&subcategory),
        format!("{sign}{}.{:02}", abs / 100, abs % 100),
        quote(&row.description),
        // Note and Tags (025): empty for the rows these fixture tests
        // never annotate; the dedicated test covers the populated form.
        String::new(),
        String::new(),
    ]
    .join(",")
}

/// Category/Subcategory names per transaction id straight from the schema:
/// a child's parent's name plus its own, empty for uncategorized rows.
fn category_names(conn: &Connection) -> std::collections::HashMap<i64, (String, String)> {
    let mut stmt = conn
        .prepare(
            "SELECT t.id, COALESCE(p.name, c.name, ''), COALESCE(CASE WHEN p.id IS NULL
                       THEN NULL ELSE c.name END, '')
               FROM transactions t
               LEFT JOIN categories c ON c.id = t.category_id
               LEFT JOIN categories p ON p.id = c.parent_id",
        )
        .unwrap();
    stmt.query_map([], |r| {
        let id = r.get::<_, i64>(0)?;
        Ok((id, (r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
    })
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

/// The CSV body lines expected for a table query: one per row returned by
/// `list_transactions_filtered`, in its order.
fn expected_rows(conn: &Connection, table: &TxTableFilter) -> Vec<String> {
    let names = category_names(conn);
    let rows = list_transactions_filtered(conn, &ViewFilter::default(), table).unwrap();
    rows.iter().map(|r| expected_line(r, &names)).collect()
}

fn export(conn: &Connection, path: &Path) -> usize {
    export_filtered_csv(
        conn,
        &ViewFilter::default(),
        &ViewNarrow::default(),
        &TxTableFilter::default(),
        path,
    )
    .unwrap()
}

fn csv_text(path: &Path) -> String {
    String::from_utf8(fs::read(path).unwrap()).unwrap()
}

#[test]
fn rows_and_order_match_list_transactions_filtered() {
    let conn = open_in_memory().unwrap();
    let food = create_parent(&conn, "Food", financi_core::CategoryKind::Expense).unwrap();
    let groceries = create_child(&conn, food, "Groceries").unwrap();
    let amex = account(&conn, "amex", "Cobalt");
    let simplii = account(&conn, "simplii", "Chequing");
    add(
        &conn,
        amex,
        0,
        "2026-11-01",
        "COFFEE",
        "COFFEE 4.25",
        -425,
        Some(groceries),
    );
    add(
        &conn,
        amex,
        1,
        "2026-11-02",
        "SCHOOL FEE",
        "TUITION",
        150000,
        None,
    );
    add(
        &conn,
        simplii,
        0,
        "2026-11-03",
        "WALL*MART",
        "WALMART SUPERCENTRE",
        -123456,
        Some(groceries),
    );

    let dir = temp_dir("order");
    let path = dir.join("rows.csv");
    let count = export(&conn, &path);
    let rows = expected_rows(&conn, &TxTableFilter::default());
    assert_eq!(count, rows.len());
    assert_eq!(csv_text(&path), format!("{HEADER}\n{}\n", rows.join("\n")));

    // Sorting the table changes the export's order identically.
    let sorted = TxTableFilter {
        sort: TxSort {
            column: TxSortColumn::Amount,
            descending: true,
        },
        ..TxTableFilter::default()
    };
    let sorted_path = dir.join("sorted.csv");
    export_filtered_csv(
        &conn,
        &ViewFilter::default(),
        &ViewNarrow::default(),
        &sorted,
        &sorted_path,
    )
    .unwrap();
    let sorted_rows = expected_rows(&conn, &sorted);
    assert_eq!(
        csv_text(&sorted_path),
        format!("{HEADER}\n{}\n", sorted_rows.join("\n"))
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn quotes_commas_and_quotes_and_keeps_amounts_signed() {
    let conn = open_in_memory().unwrap();
    let amex = account(&conn, "amex", "Cobalt");
    add(
        &conn,
        amex,
        0,
        "2026-11-01",
        "CAFÉ, \"BELLA\"",
        "LATTE, \"OAT\" MILK",
        5,
        None,
    );
    add(
        &conn,
        amex,
        1,
        "2026-11-02",
        "MULTI",
        "LINE1\nLINE2",
        -12345678901,
        None,
    );

    let dir = temp_dir("quoting");
    let path = dir.join("quoted.csv");
    assert_eq!(export(&conn, &path), 2);
    assert_eq!(
        csv_text(&path),
        concat!(
            "Date,Account,Merchant,Category,Subcategory,Amount,Description,Note,Tags\n",
            "2026-11-02,American Express · Cobalt,MULTI,,,-123456789.01,\"LINE1\n",
            "LINE2\",,\n",
            "2026-11-01,American Express · Cobalt,\"CAFÉ, \"\"BELLA\"\"\",,,0.05,\"LATTE, \"\"OAT\"\" MILK\",,\n",
        )
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hidden_rows_only_with_show_hidden() {
    let conn = open_in_memory().unwrap();
    let amex = account(&conn, "amex", "Cobalt");
    let visible = add(
        &conn,
        amex,
        0,
        "2026-11-01",
        "VISIBLE",
        "VISIBLE",
        -100,
        None,
    );
    let hidden = add(&conn, amex, 1, "2026-11-02", "HIDDEN", "HIDDEN", -200, None);
    assert_ne!(visible, hidden);
    set_hidden(&conn, hidden, true).unwrap();

    let dir = temp_dir("hidden");
    let path = dir.join("hidden.csv");
    assert_eq!(export(&conn, &path), 1);
    let text = csv_text(&path);
    assert!(!text.contains("HIDDEN"), "{text}");
    assert!(text.contains("VISIBLE"), "{text}");

    let show = ViewNarrow {
        show_hidden: true,
        ..ViewNarrow::default()
    };
    let shown_path = dir.join("shown.csv");
    export_filtered_csv(
        &conn,
        &ViewFilter::default(),
        &show,
        &TxTableFilter::default(),
        &shown_path,
    )
    .unwrap();
    let text = csv_text(&shown_path);
    assert!(text.contains("HIDDEN"), "{text}");
    assert_eq!(text.lines().count(), 3); // header + both rows
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn written_atomically_no_temp_leftovers() {
    let conn = open_in_memory().unwrap();
    let amex = account(&conn, "amex", "Cobalt");
    add(&conn, amex, 0, "2026-11-01", "COFFEE", "COFFEE", -425, None);

    let dir = temp_dir("atomic");
    let path = dir.join("out.csv");
    fs::write(&path, "stale").unwrap();
    export(&conn, &path);
    // The rename replaced the old file, and no temp file remains beside it.
    let entries: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(entries, vec!["out.csv".to_string()]);
    assert_ne!(csv_text(&path), "stale");

    // A failing write (missing directory) errors and leaves nothing behind.
    let bad = dir.join("missing").join("out.csv");
    assert!(
        export_filtered_csv(
            &conn,
            &ViewFilter::default(),
            &ViewNarrow::default(),
            &TxTableFilter::default(),
            &bad,
        )
        .is_err()
    );
    assert!(!bad.exists());
    let entries: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(entries, vec!["out.csv".to_string()]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn note_and_tags_columns() {
    let conn = open_in_memory().unwrap();
    let amex = account(&conn, "amex", "Cobalt");
    let annotated = add(
        &conn,
        amex,
        0,
        "2026-11-01",
        "COFFEE",
        "COFFEE 4.25",
        -425,
        None,
    );
    add(&conn, amex, 1, "2026-11-02", "HOTEL", "HOTEL", -20000, None);
    set_note(&conn, annotated, Some("team coffee, \"on me\"")).unwrap();
    add_tag(&conn, annotated, "Trip").unwrap();
    add_tag(&conn, annotated, "food").unwrap();
    let dir = temp_dir("notetags");
    let path = dir.join("notes.csv");
    export(&conn, &path);
    let text = csv_text(&path);
    let line = text.lines().find(|l| l.contains("COFFEE")).unwrap();
    // Note quoted like any other field; tags in case-insensitive name
    // order joined with "; ". The un-annotated row gets two empty cells.
    assert!(
        line.ends_with(",\"team coffee, \"\"on me\"\"\",food; Trip"),
        "{line}"
    );
    let other = text.lines().find(|l| l.contains("HOTEL")).unwrap();
    assert!(other.ends_with(",,"), "{other}");
    fs::remove_dir_all(&dir).unwrap();
}

/// Regression (item 025 review): the Note/Tags lookup must not bind one
/// variable per exported row — SQLite caps the variables per statement
/// (`SQLITE_LIMIT_VARIABLE_NUMBER`, 32 766 by default) and the 100k-row
/// scale fixture outgrows that. Dropping the cap below the row count is
/// the same shape: the old single `IN (…)` list fails to prepare, while
/// batched lookups export every row with the same Note and Tags cells.
#[test]
fn exports_many_rows_under_a_low_variable_limit() {
    let conn = open_in_memory().unwrap();
    let amex = account(&conn, "amex", "Cobalt");
    let mut expected = std::collections::HashMap::new();
    for i in 0..60i64 {
        let id = add(
            &conn,
            amex,
            i,
            "2026-11-05",
            "MERCHANT",
            &format!("row {i}"),
            -100,
            None,
        );
        let mut cells = (String::new(), String::new());
        if i % 2 == 0 {
            cells.0 = format!("note {i}");
            set_note(&conn, id, Some(&cells.0)).unwrap();
        }
        if i % 3 == 0 {
            add_tag(&conn, id, "beta").unwrap();
            add_tag(&conn, id, "Alpha").unwrap();
            cells.1 = "Alpha; beta".into();
        }
        expected.insert(format!("row {i}"), cells);
    }
    // Fewer bindable variables than rows, so no single IN list can hold them.
    conn.set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 16)
        .unwrap();
    let dir = temp_dir("varlimit");
    let path = dir.join("many.csv");
    assert_eq!(export(&conn, &path), 60);
    let text = csv_text(&path);
    let mut lines = text.lines();
    assert_eq!(lines.next().unwrap(), HEADER);
    let mut seen = 0;
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(cells.len(), 9, "{line}");
        let want = &expected[cells[6]];
        assert_eq!(cells[7], want.0, "{line}");
        assert_eq!(cells[8], want.1, "{line}");
        seen += 1;
    }
    assert_eq!(seen, 60);
    fs::remove_dir_all(&dir).unwrap();
}
