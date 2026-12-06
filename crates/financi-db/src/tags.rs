//! Notes and tags (item 025): a free-text note per transaction and
//! user-defined tags many-to-many. Both live beside the imported columns
//! — neither feeds `row_hash`, so re-importing a file matches the row
//! again and keeps them — and both ride the zip snapshot (the whole
//! database is `VACUUM INTO`'d) and the transactions CSV export.
//!
//! Tag names are unique case-insensitively (`UNIQUE COLLATE NOCASE`);
//! [`add_tag`] returns the existing tag's id instead of duplicating.
//! [`remove_tag`] prunes a tag row once its last link goes, so `tags`
//! holds exactly the tags in use.

use rusqlite::{Connection, OptionalExtension, params_from_iter};

use crate::views::{FilterSql, ViewFilter, ViewNarrow};
use crate::{DbError, Result};

/// Set or clear (`None`) the note on a transaction. Whitespace-only text
/// is stored as no note. Unknown transactions error; nothing else about
/// the row (least of all `row_hash`) changes.
pub fn set_note(conn: &Connection, transaction_id: i64, note: Option<&str>) -> Result<()> {
    let note = note.map(str::trim).filter(|s| !s.is_empty());
    let changed = conn.execute(
        "UPDATE transactions SET note = ?1 WHERE id = ?2",
        (note, transaction_id),
    )?;
    if changed == 0 {
        return Err(DbError::UnknownTransaction(transaction_id));
    }
    Ok(())
}

/// Attach the tag `name` to a transaction, creating the tag if no
/// case-insensitive match exists; returns the tag's id. Attaching a tag
/// twice is a no-op. Blank names are refused.
pub fn add_tag(conn: &Connection, transaction_id: i64, name: &str) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err(DbError::EmptyTagName);
    }
    let tx = conn.unchecked_transaction()?;
    let known: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM transactions WHERE id = ?1",
            [transaction_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()?;
    known.ok_or(DbError::UnknownTransaction(transaction_id))?;
    tx.execute(
        "INSERT INTO tags (name) VALUES (?1) ON CONFLICT DO NOTHING",
        [name],
    )?;
    let tag_id: i64 = tx.query_row("SELECT id FROM tags WHERE name = ?1", [name], |r| r.get(0))?;
    tx.execute(
        "INSERT INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2) \
         ON CONFLICT DO NOTHING",
        (transaction_id, tag_id),
    )?;
    tx.commit()?;
    Ok(tag_id)
}

/// Detach the tag `name` from a transaction; a no-op when the tag or the
/// link does not exist. The tag row itself goes when its last link does,
/// so [`list_tags_with_totals`] only ever lists tags in use.
pub fn remove_tag(conn: &Connection, transaction_id: i64, name: &str) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM transaction_tags WHERE transaction_id = ?1 \
           AND tag_id = (SELECT id FROM tags WHERE name = ?2)",
        (transaction_id, name.trim()),
    )?;
    tx.execute(
        "DELETE FROM tags WHERE NOT EXISTS \
           (SELECT 1 FROM transaction_tags WHERE tag_id = tags.id)",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

/// One tag and its money over a filtered window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagTotal {
    pub id: i64,
    pub name: String,
    /// Tagged, non-hidden rows in the window.
    pub count: i64,
    /// Sum of `amount_cents` over those rows.
    pub total_cents: i64,
}

/// Every tag in use with its row count and amount sum over `filter`, in
/// tag-name order: the shared view filter (date range, accounts,
/// transfers, hidden rows) applies exactly as in the dashboard table.
pub fn list_tags_with_totals(conn: &Connection, filter: &ViewFilter) -> Result<Vec<TagTotal>> {
    let fs = FilterSql::new(filter, &ViewNarrow::default(), None);
    let sql = format!(
        "SELECT tg.id, tg.name, COUNT(*) AS n, COALESCE(SUM(t.amount_cents), 0)
           FROM transaction_tags tt
           JOIN tags tg ON tg.id = tt.tag_id
           JOIN transactions t ON t.id = tt.transaction_id
           LEFT JOIN categories c ON c.id = t.category_id
          WHERE 1 = 1{}
          GROUP BY tg.id, tg.name
          ORDER BY tg.name COLLATE NOCASE",
        fs.sql
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(fs.args), |r| {
        Ok(TagTotal {
            id: r.get(0)?,
            name: r.get(1)?,
            count: r.get(2)?,
            total_cents: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
