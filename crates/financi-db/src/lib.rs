//! SQLite storage for financi.
//!
//! - [`open`] opens (or creates) a database, enables WAL and foreign keys, and
//!   applies pending migrations.
//! - [`DbWorker`] owns the connections on worker threads — a writer and, for
//!   file databases, a read-only reader — so imports and queries never block
//!   the GPUI thread.
//! - [`seed`] (feature `dev-seed`) fills a database with synthetic data.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

mod worker;
pub use worker::{DbWorker, QueryLog, WorkerGone, on_db_typed};

pub mod accounts;
pub use accounts::{
    Account, Institution, create_account, get_account, list_accounts, list_institutions,
};

pub mod categories;

pub mod export;

pub mod flag_rules;
pub use flag_rules::{FlagRule, NewFlagRule, create_flag_rule, list_flag_rules};
pub use flag_rules::{delete_flag_rule, set_flag_rule_enabled, update_flag_rule};

pub mod flags;
pub use flags::{
    BUILTIN_KINDS, FlagRow, builtin_flag_enabled, detect_all_flags, detect_flags, list_flags,
    open_flag_count, rescan_flag_rule, set_builtin_flag_enabled, set_flag_status,
};

pub mod forecast;
pub use forecast::{ForecastMonth, forecast};

pub mod import;

pub mod master_csv;

pub mod overrides;
pub use overrides::{apply_rule_from_merchant, clear_override, set_category, set_hidden};

pub mod queue;
pub use queue::{
    Suggestion, UncategorizedGroup, categorize_group, categorize_group_with_use, categorize_groups,
    categorize_merchants, suggest_categories, uncategorized_by_merchant,
};

pub mod recurring;
pub use recurring::{
    RecurringRow, RecurringSeries, detect_recurring, list_recurring, set_recurring_status,
};

pub mod repair;
pub use repair::{repair_misclassified_card_payments, repair_row_hashes_from_bytes};

pub mod reports;

pub mod rules;
pub use rules::{add_rule, delete_rule, list_rules, update_rule};

pub mod settings;

pub mod tags;
pub use tags::{TagTotal, add_tag, list_tags_with_totals, remove_tag, set_note};

pub mod starter_pack;
pub use starter_pack::{PackRule, PlannedRule, StarterPlan, apply_starter_pack, plan_starter_pack};

pub mod transfers;
pub use transfers::{
    PairingSummary, TransferCandidate, TransferPair, TransferReview, list_transfer_reviews,
    list_transfers, resolve_transfer_review, run_transfer_pairing, unpair_transaction,
};

pub mod undo;

pub mod views;
pub use views::{
    CategorySpend, FilterSql, MonthlySummary, MonthlySummaryRow, TxSort, TxSortColumn,
    TxTableFilter, ViewFilter, ViewNarrow, count_transactions_filtered, dashboard,
    list_category_transactions, list_transactions_filtered, list_transactions_page,
    monthly_summary, spend_by_category,
};

#[cfg(feature = "dev-seed")]
pub mod seed;

pub use rusqlite;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("could not determine an app data directory for this platform")]
    NoDataDir,
    #[error("io error creating {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("database schema version {found} is newer than this build supports ({supported})")]
    TooNew { found: u32, supported: u32 },
    #[error("export format version {found} is newer than this build supports ({supported})")]
    ExportFormatTooNew { found: u32, supported: u32 },
    #[error(
        "{path}: {entry} does not match its manifest SHA-256 (manifest {expected}, file {found})"
    )]
    ExportHashMismatch {
        path: PathBuf,
        entry: String,
        expected: String,
        found: String,
    },
    #[error("{path} is not a valid export: {reason}")]
    InvalidExport { path: PathBuf, reason: String },
    #[error("restore needs a file database, so it can write the .bak backup first")]
    RestoreNeedsFile,
    #[error("the database job panicked; the worker survived")]
    JobPanicked,
    #[error("job superseded by a newer one with the same key")]
    Superseded,
    #[error("not a valid YYYY-MM month or year: {month}")]
    BadMonth { month: String },
    #[error(transparent)]
    WorkerGone(#[from] worker::WorkerGone),
    #[error("unknown institution {0:?}")]
    UnknownInstitution(String),
    #[error("no parser with id {0:?}")]
    UnknownParser(String),
    #[error("stored account kind {0:?} is not known")]
    UnknownAccountKind(String),
    #[error("no account with id {0}")]
    UnknownAccount(i64),
    #[error("an account named {name:?} already exists at this institution")]
    DuplicateAccount { name: String },
    #[error("no category with id {0}")]
    UnknownCategory(i64),
    #[error("a category named {name:?} already exists under the same category")]
    DuplicateCategory { name: String },
    #[error("{0} is a category; only subcategories can hold transactions and rules")]
    ParentCategoryNotAssignable(String),
    #[error("only subcategories can be moved; {0} is a category")]
    CannotMoveParent(String),
    #[error("{0} is a subcategory; subcategories cannot have subcategories")]
    CategoryHasParent(String),
    #[error("{0} still has subcategories; delete or move them first")]
    CategoryHasChildren(String),
    #[error("cannot move subcategory {child:?} under category {parent:?}: the kinds differ")]
    CategoryKindMismatch { child: String, parent: String },
    #[error("category {id} is a system category and cannot be {action}")]
    SystemCategory { id: i64, action: &'static str },
    #[error("the system category {0:?} is missing from the database")]
    MissingSystemCategory(&'static str),
    #[error("cannot reassign category {0} to itself")]
    CategoryReassignToSelf(i64),
    #[error("no rule with id {0}")]
    UnknownRule(i64),
    #[error("no transaction with id {0}")]
    UnknownTransaction(i64),
    #[error("no flag with id {0}")]
    UnknownFlag(i64),
    #[error("{0}")]
    InvalidFlagRule(String),
    #[error("no recurring series with id {0}")]
    UnknownSeries(i64),
    #[error("the forecast needs 1 to 3 months, got {0}")]
    BadForecastMonths(u32),
    #[error(
        "import {expected} is not the newest import for this account ({newest} is); \
         refresh the history and undo that one first"
    )]
    ImportNotNewest { expected: i64, newest: i64 },
    #[error("transaction {0} has no merchant to build a rule from")]
    EmptyMerchant(i64),
    #[error("a rule needs a non-empty pattern")]
    EmptyRulePattern,
    #[error("a tag needs a non-empty name")]
    EmptyTagName,
    #[error("invalid regex pattern {pattern:?}: {message}")]
    InvalidRulePattern { pattern: String, message: String },
    #[error("That rule doesn't match {0}")]
    RuleDoesNotMatchMerchant(String),
    #[error("transaction {0} is not paired with anything")]
    NotPaired(i64),
    #[error("transaction {0} has no open transfer review")]
    NoTransferReview(i64),
    #[error("transaction {candidate} is not a pairable candidate for transaction {transaction}")]
    NotTransferCandidate { transaction: i64, candidate: i64 },
    #[error("no undo action with id {0}")]
    UnknownUndoAction(i64),
    #[error(
        "cannot undo {action:?}: {newer:?} changed the same rows after it — undo the newer changes first"
    )]
    UndoBlocked { action: String, newer: String },
}

pub type Result<T, E = DbError> = std::result::Result<T, E>;

/// Ordered migrations. Index + 1 is the schema version (`PRAGMA user_version`).
/// Public so restore tests can build snapshots at an older version (5.2).
pub const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_categorize.sql"),
    include_str!("../migrations/0003_transfers.sql"),
    include_str!("../migrations/0004_replacements.sql"),
    include_str!("../migrations/0005_perf_indexes.sql"),
    include_str!("../migrations/0006_replacement_fx.sql"),
    include_str!("../migrations/0007_undo.sql"),
    include_str!("../migrations/0008_recurring.sql"),
    include_str!("../migrations/0009_notes_tags.sql"),
    include_str!("../migrations/0010_flag_rules.sql"),
];

pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// `~/Library/Application Support/financi/financi.sqlite` on macOS,
/// `$XDG_DATA_HOME/financi/financi.sqlite` on Linux.
pub fn default_db_path() -> Result<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", "financi").ok_or(DbError::NoDataDir)?;
    Ok(dirs.data_dir().join("financi.sqlite"))
}

/// Open the database at `path`, creating parent directories and applying
/// migrations as needed.
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| DbError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    migrate(&mut conn)?;
    // One-time data repairs recorded in settings; they need the migrated
    // schema and run before anything else touches the data (3.66).
    repair::repair_misclassified_card_payments(&mut conn)?;
    repair::repair_row_hashes_from_bytes(&mut conn)?;
    // One-time flag backfill over the last 90 days, large and fx_fee only
    // (AC4); recorded in settings, so it runs at most once per database.
    flags::detect_all_flags(&conn)?;
    // Undo journal (022): the TEMP triggers watch this writer connection;
    // the journal itself is per-session and always starts empty.
    undo::install(&conn)?;
    undo::clear_undo(&conn)?;
    optimize(&conn)?;
    Ok(conn)
}

/// An in-memory database with the full schema, for tests.
pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&mut conn)?;
    undo::install(&conn)?;
    optimize(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    // WAL is a no-op (stays "memory") for in-memory databases. It is what
    // lets the reader thread query while the writer thread writes (3.77).
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.busy_timeout(worker::BUSY_TIMEOUT)?;
    Ok(())
}

/// Refresh the query planner's statistics after migrations (3.77). Cheap
/// when nothing changed.
fn optimize(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA optimize;")?;
    Ok(())
}

/// Apply every migration newer than the database's `user_version`, each in
/// its own transaction.
pub fn migrate(conn: &mut Connection) -> Result<()> {
    let current: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if current > SCHEMA_VERSION {
        return Err(DbError::TooNew {
            found: current,
            supported: SCHEMA_VERSION,
        });
    }
    for (ix, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (ix + 1) as u32)?;
        tx.commit()?;
    }
    Ok(())
}

/// Spend per top-level category (parents roll up their children), largest
/// first. Transfers and hidden rows are excluded; refunds net against spend.
///
/// 3.88: not a dashboard query any more — the dashboard uses
/// [`crate::views::dashboard`]. Kept only for the tests as an independent
/// reference implementation of the spend rules, with its own hand-written
/// conditions to check the shared [`FilterSql`] builder against.
#[cfg(test)]
pub fn spend_by_parent_category(conn: &Connection) -> Result<Vec<(String, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT COALESCE(p.name, c.name, 'Uncategorized') AS cat,
                -SUM(t.amount_cents) AS spend
           FROM transactions t
           LEFT JOIN categories c ON c.id = t.category_id
           LEFT JOIN categories p ON p.id = c.parent_id
          WHERE t.hidden = 0
            AND COALESCE(c.kind, 'expense') = 'expense'
          GROUP BY cat
          ORDER BY spend DESC",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Sidebar numbers: `(visible transactions, uncategorized visible
/// transactions)` — the footer count and the To categorize pill. Counts
/// every non-hidden row whatever the dashboard filter (transfers included),
/// so the conditions come from the shared [`FilterSql`] builder with an
/// open, transfers-inclusive filter — one query, not two.
pub fn sidebar_counts(conn: &Connection) -> Result<(i64, i64)> {
    let open = views::FilterSql::new(
        &views::ViewFilter {
            include_transfers: true,
            ..Default::default()
        },
        &views::ViewNarrow::default(),
        None,
    );
    let sql = format!(
        "SELECT COUNT(*), COALESCE(SUM(t.category_id IS NULL), 0)
           FROM transactions t
           LEFT JOIN categories c ON c.id = t.category_id
          WHERE 1 = 1{}",
        open.sql
    );
    let (total, uncategorized) =
        conn.query_row(&sql, rusqlite::params_from_iter(open.args), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
    Ok((total, uncategorized))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_fresh_database_to_latest() {
        let conn = open_in_memory().unwrap();
        let v: u32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let fk: bool = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert!(fk);
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut conn = open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        migrate(&mut conn).unwrap();
    }

    #[test]
    fn flag_rules_migration_keeps_existing_flags() {
        // 034 AC1: upgrading a database that already has flags keeps every
        // row, and the rebuilt `flags` accepts 'custom' flags keyed per rule.
        let mut conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        // Apply every migration except the newest (0010) by hand.
        for (ix, sql) in MIGRATIONS[..MIGRATIONS.len() - 1].iter().enumerate() {
            conn.execute_batch(sql).unwrap();
            conn.pragma_update(None, "user_version", (ix + 1) as u32)
                .unwrap();
        }
        conn.execute_batch(
            "INSERT INTO accounts (account_key, institution_id, name, kind)
               VALUES ('acct-1', 1, 'Cobalt', 'credit_card');
             INSERT INTO imports (account_id, parser_id, file_name, imported_at,
               header_raw, encoding, has_bom, line_ending, trailing_newline, row_count)
               VALUES (1, 'amex', 'x.csv', '2026-01-01T00:00:00Z',
               X'00', 'utf-8', 0, 'lf', 1, 1);
             INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
               row_hash, posted_date, amount_cents, description_raw)
               VALUES (1, 1, 1, X'00', 'hash-1', '2026-01-01', -150000, 'BIG SHOP');
             INSERT INTO flags (id, transaction_id, kind, detail, status)
               VALUES (7, 1, 'large', 'over threshold', 'dismissed');",
        )
        .unwrap();

        migrate(&mut conn).unwrap();

        let row: (String, Option<String>, String, Option<i64>) = conn
            .query_row(
                "SELECT kind, detail, status, rule_id FROM flags WHERE id = 7",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            row,
            (
                "large".into(),
                Some("over threshold".into()),
                "dismissed".into(),
                None
            )
        );

        conn.execute(
            "INSERT INTO flag_rules (name, min_amount_cents) VALUES ('Spendy', 10000)",
            [],
        )
        .unwrap();
        let n = conn
            .execute(
                "INSERT INTO flags (transaction_id, kind, rule_id) VALUES (1, 'custom', 1)
                 ON CONFLICT DO NOTHING",
                [],
            )
            .unwrap();
        assert_eq!(n, 1, "a 'custom' flag with a rule_id inserts");
        let dup = conn
            .execute(
                "INSERT INTO flags (transaction_id, kind, rule_id) VALUES (1, 'custom', 1)
                 ON CONFLICT DO NOTHING",
                [],
            )
            .unwrap();
        assert_eq!(
            dup, 0,
            "duplicate (transaction_id, 'custom', rule_id) ignored"
        );

        // The kind/rule_id CHECK still holds: non-custom kinds take no rule.
        assert!(
            conn.execute(
                "INSERT INTO flags (transaction_id, kind, rule_id) VALUES (1, 'large', 1)",
                []
            )
            .is_err()
        );
    }

    #[test]
    fn perf_indexes_exist() {
        // 3.73: undo resolves `transfer_pair_id` links per deleted row,
        // category reassign/counts/filters look rows up by `category_id`,
        // and the transactions table's default order is
        // (posted_date, import_id, source_line). All three must exist.
        let conn = open_in_memory().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT name, sql FROM sqlite_master
                  WHERE type = 'index' AND tbl_name = 'transactions'
                    AND name IN ('tx_transfer_pair', 'tx_category', 'tx_date_import_line')",
            )
            .unwrap();
        let mut indexes: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        indexes.sort();
        assert_eq!(indexes.len(), 3, "all three indexes exist: {indexes:?}");
        assert_eq!(indexes[0].0, "tx_category");
        assert!(indexes[0].1.contains("(category_id)"));
        assert_eq!(indexes[1].0, "tx_date_import_line");
        assert!(
            indexes[1]
                .1
                .contains("(posted_date, import_id, source_line)")
        );
        assert_eq!(indexes[2].0, "tx_transfer_pair");
        assert!(indexes[2].1.contains("WHERE transfer_pair_id IS NOT NULL"));
    }

    #[test]
    fn sidebar_counts_see_visible_rows_only() {
        let conn = open_in_memory().unwrap();
        let account = crate::accounts::create_account(
            &conn,
            "amex",
            &uuid::Uuid::new_v4().to_string(),
            financi_core::AccountKind::CreditCard,
        )
        .unwrap();
        let parent =
            crate::categories::create_parent(&conn, "Food", financi_core::CategoryKind::Expense)
                .unwrap();
        let child = crate::categories::create_child(&conn, parent, "Groceries").unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'activity.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 3)",
            [account],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        let add = |category: Option<i64>, hidden: i64| {
            conn.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents,
                                           description_raw, category_id, hidden)
                 VALUES (?1, ?2, 0, X'00', ?3, '2026-10-31', -450, 'SHOP', ?4, ?5)",
                (
                    account,
                    import,
                    uuid::Uuid::new_v4().to_string(),
                    category,
                    hidden,
                ),
            )
            .unwrap();
        };
        add(None, 0);
        add(None, 0);
        add(Some(child), 0);
        add(None, 1);

        assert_eq!(sidebar_counts(&conn).unwrap(), (3, 2));
    }

    #[test]
    fn rejects_newer_schema() {
        let mut conn = open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        assert!(matches!(migrate(&mut conn), Err(DbError::TooNew { .. })));
    }

    #[test]
    fn file_database_uses_wal() {
        let dir = std::env::temp_dir().join(format!("financi-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("nested").join("financi.sqlite");
        let conn = open(&path).unwrap();
        let mode: String = conn
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        drop(conn);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_repairs_misclassified_card_payments() {
        // 3.66: the first open after the upgrade repairs rows the old
        // kind-blind Simplii rule locked into Card Payment on chequing.
        let dir = std::env::temp_dir().join(format!("financi-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("financi.sqlite");
        {
            let conn = open(&path).unwrap();
            let account = crate::accounts::create_account(
                &conn,
                "simplii",
                "Chequing",
                financi_core::AccountKind::Chequing,
            )
            .unwrap();
            conn.execute(
                "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                      encoding, has_bom, line_ending, trailing_newline, row_count)
                 VALUES (?1, 'simplii', 'chequing.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 1)",
                [account],
            )
            .unwrap();
            let card = crate::categories::card_payment_category(&conn).unwrap();
            conn.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents,
                                           description_raw, category_id, category_locked)
                 VALUES (?1, ?2, 0, X'00', 'gst', '2026-10-12', 10000,
                         ' GST PAYMENT CANADA', ?3, 1)",
                rusqlite::params![account, conn.last_insert_rowid(), card],
            )
            .unwrap();
            // Make the database look like one written before the repair
            // existed (fresh opens record the key immediately).
            conn.execute(
                "DELETE FROM settings WHERE key = ?1",
                [repair::MISCLASSIFIED_CARD_PAYMENTS],
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        let (category, locked): (Option<i64>, bool) = conn
            .query_row(
                "SELECT category_id, category_locked FROM transactions",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(category, None, "the locked income row is uncategorized");
        assert!(!locked, "and free for the rules again");
        drop(conn);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_rehashes_stored_row_hashes() {
        // 3.71: the first open after the upgrade rewrites stored row
        // hashes from the rows' own bytes.
        let dir = std::env::temp_dir().join(format!("financi-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("financi.sqlite");
        const RAW: &[u8] = b"10/07/2026,CAF\xC9,,12.34";
        {
            let conn = open(&path).unwrap();
            let account = crate::accounts::create_account(
                &conn,
                "simplii",
                "Chequing",
                financi_core::AccountKind::Chequing,
            )
            .unwrap();
            conn.execute(
                "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                      encoding, has_bom, line_ending, trailing_newline, row_count)
                 VALUES (?1, 'simplii', 'chequing.csv', '2026-11-01', X'00',
                         'windows-1252', 0, 'lf', 0, 1)",
                [account],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes,
                                           row_hash, posted_date, amount_cents, description_raw)
                 VALUES (?1, ?2, 0, ?3, 'decoded', '2026-07-10', -1234, 'CAFÉ')",
                rusqlite::params![account, conn.last_insert_rowid(), RAW],
            )
            .unwrap();
            // Make the database look like one written before the repair
            // existed (fresh opens record the key immediately).
            conn.execute(
                "DELETE FROM settings WHERE key = ?1",
                [repair::ROW_HASH_BYTES],
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        let hash: String = conn
            .query_row("SELECT row_hash FROM transactions", [], |r| r.get(0))
            .unwrap();
        let account_key: String = conn
            .query_row("SELECT account_key FROM accounts", [], |r| r.get(0))
            .unwrap();
        let want = financi_parsers::by_id("simplii")
            .unwrap()
            .row_hash(
                &financi_core::AccountKey(account_key),
                &financi_core::raw_record_from_bytes(RAW, financi_core::Encoding::Windows1252),
            )
            .0;
        assert_eq!(hash, want, "the row now answers to its own bytes");
        drop(conn);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fresh_database_has_only_the_system_transfer_categories() {
        let conn = open_in_memory().unwrap();
        let rows = conn
            .prepare(
                "SELECT c.name, p.name, c.kind, c.is_system FROM categories c
                   LEFT JOIN categories p ON p.id = c.parent_id
                  ORDER BY c.name",
            )
            .unwrap()
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>();
        let transfers = Some("Transfers".to_string());
        assert_eq!(
            rows,
            vec![
                (
                    "Between Accounts".to_string(),
                    transfers.clone(),
                    "transfer".to_string(),
                    1
                ),
                (
                    "Card Payment".to_string(),
                    transfers.clone(),
                    "transfer".to_string(),
                    1
                ),
                ("Transfers".to_string(), None, "transfer".to_string(), 1),
            ]
        );
        // The 0002 columns exist (is_system was exercised above via the query).
        let has_is_regex: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('category_rules')
                  WHERE name = 'is_regex'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(has_is_regex, 1);
    }

    #[test]
    fn migrating_a_version_one_database_keeps_existing_transactions() {
        // Build a database the way the M1 build left them: only 0001 applied,
        // user_version = 1, and a transaction already stored.
        let mut conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1u32).unwrap();

        let acct = create_account(
            &conn,
            "amex",
            "Cobalt",
            financi_core::AccountKind::CreditCard,
        )
        .unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'activity.csv', '2026-11-01', X'00', 'utf-8', 0, 'lf', 0, 1)",
            [acct],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                       posted_date, amount_cents, description_raw)
             VALUES (?1, ?2, 0, X'00', 'h1', '2026-10-31', -450, 'COFFEE')",
            (acct, import),
        )
        .unwrap();

        migrate(&mut conn).unwrap();

        let v: u32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let kept: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transactions
                  WHERE row_hash = 'h1' AND amount_cents = -450 AND description_raw = 'COFFEE'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, 1, "pre-existing transactions survive the migration");
        let system: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM categories WHERE is_system = 1 AND kind = 'transfer'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            system, 3,
            "the migration inserts exactly the 3 system categories"
        );
    }

    #[test]
    fn top_level_category_names_are_unique() {
        let conn = open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO categories (name, kind) VALUES ('Food', 'expense')",
            [],
        )
        .unwrap();
        let dup = conn.execute(
            "INSERT INTO categories (name, kind) VALUES ('Food', 'expense')",
            [],
        );
        assert!(dup.is_err());
    }

    #[test]
    fn expense_kind_round_trips_as_expense() {
        use financi_core::CategoryKind;

        let conn = open_in_memory().unwrap();
        let id = crate::categories::create_parent(&conn, "Food", CategoryKind::Expense).unwrap();
        let stored: String = conn
            .query_row("SELECT kind FROM categories WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, "expense");

        let tree = crate::categories::list_categories(&conn).unwrap();
        let food = tree.iter().find(|p| p.name == "Food").unwrap();
        assert_eq!(food.kind, CategoryKind::Expense);
    }

    #[test]
    fn category_kind_check_rejects_the_old_spend_value() {
        let conn = open_in_memory().unwrap();
        let old = conn.execute(
            "INSERT INTO categories (name, kind) VALUES ('Food', 'spend')",
            [],
        );
        assert!(old.is_err(), "the CHECK no longer allows 'spend'");
    }

    #[test]
    fn undo_import_cascades_to_transactions_and_aliases() {
        let conn = open_in_memory().unwrap();
        let acct =
            create_account(&conn, "amex", "Test", financi_core::AccountKind::CreditCard).unwrap();
        conn.execute(
            "INSERT INTO imports (account_id, parser_id, file_name, imported_at, header_raw,
                                  encoding, has_bom, line_ending, trailing_newline, row_count)
             VALUES (?1, 'amex', 'activity.csv', '2026-11-07', X'00', 'utf-8', 0, 'lf', 0, 1)",
            [acct],
        )
        .unwrap();
        let import = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO transactions (account_id, import_id, source_line, raw_bytes, row_hash,
                                       posted_date, amount_cents, description_raw)
             VALUES (?1, ?2, 0, X'00', 'h1', '2026-11-05', -450, 'COFFEE')",
            (acct, import),
        )
        .unwrap();
        let tx = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO row_aliases (transaction_id, row_hash, import_id) VALUES (?1, 'h0', ?2)",
            (tx, import),
        )
        .unwrap();

        conn.execute("DELETE FROM imports WHERE id = ?1", [import])
            .unwrap();

        let left: i64 = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM transactions) + (SELECT COUNT(*) FROM row_aliases)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }
}
