//! Trigger-based undo journal (022).
//!
//! While an action is active — between [`begin_action`] and [`end_action`]
//! — TEMP triggers (installed by [`install`] on the writer connection)
//! record one inverse statement per changed row into `undo_log`. The
//! triggers watch a one-row temp table with their `WHEN` clause, so
//! changes made outside an action (imports, restores, repairs) are never
//! journaled. [`undo_action`] replays the inverses newest-first in one
//! transaction.

use rusqlite::Connection;

use crate::{DbError, Result};

/// Undo history depth; older actions are trimmed by [`end_action`].
pub const MAX_ACTIONS: i64 = 20;

const INSTALL: &str = "
CREATE TEMP TABLE IF NOT EXISTS _undo_active (action_id INTEGER PRIMARY KEY);

CREATE TEMP TRIGGER IF NOT EXISTS undo_tx_update AFTER UPDATE OF
    category_id, category_locked, hidden, transfer_pair_id, transfer_excluded
    ON transactions FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
     AND (OLD.category_id IS NOT NEW.category_id
       OR OLD.category_locked IS NOT NEW.category_locked
       OR OLD.hidden IS NOT NEW.hidden
       OR OLD.transfer_pair_id IS NOT NEW.transfer_pair_id
       OR OLD.transfer_excluded IS NOT NEW.transfer_excluded)
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'transactions', OLD.id,
           'UPDATE transactions SET category_id=' || quote(OLD.category_id)
        || ', category_locked=' || quote(OLD.category_locked)
        || ', hidden=' || quote(OLD.hidden)
        || ', transfer_pair_id=' || quote(OLD.transfer_pair_id)
        || ', transfer_excluded=' || quote(OLD.transfer_excluded)
        || ' WHERE id=' || OLD.id
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_tx_insert AFTER INSERT ON transactions
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'transactions', NEW.id,
           'DELETE FROM transactions WHERE id=' || NEW.id
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_tx_delete AFTER DELETE ON transactions
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'transactions', OLD.id,
           'INSERT INTO transactions (id, account_id, import_id, source_line,
                raw_bytes, row_hash, posted_date, processed_date, amount_cents,
                original_currency, original_amount_cents, description_raw,
                merchant, category_id, category_locked, transfer_pair_id,
                hidden, transfer_excluded)
            VALUES ('
        || quote(OLD.id) || ',' || quote(OLD.account_id)
        || ',' || quote(OLD.import_id) || ',' || quote(OLD.source_line)
        || ',' || quote(OLD.raw_bytes) || ',' || quote(OLD.row_hash)
        || ',' || quote(OLD.posted_date) || ',' || quote(OLD.processed_date)
        || ',' || quote(OLD.amount_cents) || ',' || quote(OLD.original_currency)
        || ',' || quote(OLD.original_amount_cents) || ',' || quote(OLD.description_raw)
        || ',' || quote(OLD.merchant) || ',' || quote(OLD.category_id)
        || ',' || quote(OLD.category_locked) || ',' || quote(OLD.transfer_pair_id)
        || ',' || quote(OLD.hidden) || ',' || quote(OLD.transfer_excluded)
        || ')'
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_review_insert AFTER INSERT ON transfer_reviews
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'transfer_reviews', NEW.transaction_id,
           'DELETE FROM transfer_reviews WHERE transaction_id=' || NEW.transaction_id
    FROM _undo_active;
END;

-- transfer_reviews needs no UPDATE trigger: the pairing engine deletes
-- and re-inserts rows wholesale (0003), so INSERT + DELETE cover it.
CREATE TEMP TRIGGER IF NOT EXISTS undo_review_delete AFTER DELETE ON transfer_reviews
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'transfer_reviews', OLD.transaction_id,
           'INSERT INTO transfer_reviews (transaction_id, candidate_ids)
            VALUES ('
        || quote(OLD.transaction_id) || ',' || quote(OLD.candidate_ids) || ')'
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_cat_update AFTER UPDATE ON categories
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
     AND (OLD.name IS NOT NEW.name
       OR OLD.parent_id IS NOT NEW.parent_id
       OR OLD.kind IS NOT NEW.kind
       OR OLD.is_system IS NOT NEW.is_system)
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'categories', OLD.id,
           'UPDATE categories SET name=' || quote(OLD.name)
        || ', parent_id=' || quote(OLD.parent_id)
        || ', kind=' || quote(OLD.kind)
        || ', is_system=' || quote(OLD.is_system)
        || ' WHERE id=' || OLD.id
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_cat_insert AFTER INSERT ON categories
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'categories', NEW.id,
           'DELETE FROM categories WHERE id=' || NEW.id
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_cat_delete AFTER DELETE ON categories
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'categories', OLD.id,
           'INSERT INTO categories (id, name, parent_id, kind, is_system)
            VALUES ('
        || quote(OLD.id) || ',' || quote(OLD.name)
        || ',' || quote(OLD.parent_id) || ',' || quote(OLD.kind)
        || ',' || quote(OLD.is_system) || ')'
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_rule_update AFTER UPDATE ON category_rules
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
     AND (OLD.pattern IS NOT NEW.pattern
       OR OLD.category_id IS NOT NEW.category_id
       OR OLD.priority IS NOT NEW.priority
       OR OLD.is_regex IS NOT NEW.is_regex)
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'category_rules', OLD.id,
           'UPDATE category_rules SET pattern=' || quote(OLD.pattern)
        || ', category_id=' || quote(OLD.category_id)
        || ', priority=' || quote(OLD.priority)
        || ', is_regex=' || quote(OLD.is_regex)
        || ' WHERE id=' || OLD.id
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_rule_insert AFTER INSERT ON category_rules
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'category_rules', NEW.id,
           'DELETE FROM category_rules WHERE id=' || NEW.id
    FROM _undo_active;
END;

CREATE TEMP TRIGGER IF NOT EXISTS undo_rule_delete AFTER DELETE ON category_rules
    FOR EACH ROW
    WHEN (SELECT count(*) FROM _undo_active) > 0
BEGIN
    INSERT INTO undo_log (action_id, tbl, row_id, inv_sql)
    SELECT action_id, 'category_rules', OLD.id,
           'INSERT INTO category_rules (id, pattern, category_id, priority, is_regex)
            VALUES ('
        || quote(OLD.id) || ',' || quote(OLD.pattern)
        || ',' || quote(OLD.category_id) || ',' || quote(OLD.priority)
        || ',' || quote(OLD.is_regex) || ')'
    FROM _undo_active;
END;
";

/// Install the journal triggers on this connection, after migrations. They
/// are TEMPorary because they watch the per-connection `_undo_active` flag.
pub(crate) fn install(conn: &Connection) -> Result<()> {
    conn.execute_batch(INSTALL)?;
    Ok(())
}

/// Start journaling. Row changes until [`end_action`] are recorded against
/// one undoable action, whose id is returned.
pub fn begin_action(conn: &Connection, label: &str) -> Result<i64> {
    conn.execute("INSERT INTO undo_actions (label) VALUES (?1)", [label])?;
    let id = conn.last_insert_rowid();
    conn.execute("DELETE FROM _undo_active", [])?;
    conn.execute("INSERT INTO _undo_active (action_id) VALUES (?1)", [id])?;
    Ok(id)
}

/// Stop journaling. An action that changed nothing is dropped, and the
/// journal is trimmed to the last [`MAX_ACTIONS`] actions.
pub fn end_action(conn: &Connection) -> Result<()> {
    let active = conn.query_row("SELECT action_id FROM _undo_active", [], |r| {
        r.get::<_, i64>(0)
    });
    conn.execute("DELETE FROM _undo_active", [])?;
    if let Ok(id) = active {
        let entries: i64 = conn.query_row(
            "SELECT count(*) FROM undo_log WHERE action_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        if entries == 0 {
            conn.execute("DELETE FROM undo_actions WHERE id = ?1", [id])?;
        }
    }
    conn.execute(
        "DELETE FROM undo_actions
         WHERE id NOT IN (SELECT id FROM undo_actions ORDER BY id DESC LIMIT ?1)",
        [MAX_ACTIONS],
    )?;
    Ok(())
}

/// Stop journaling and throw away the active action with everything it
/// recorded — the UI wrapper calls this when the write failed, so a
/// half-done action never shows up in the undo history.
pub fn discard_action(conn: &Connection) -> Result<()> {
    conn.execute(
        "DELETE FROM undo_actions WHERE id IN (SELECT action_id FROM _undo_active)",
        [],
    )?;
    conn.execute("DELETE FROM _undo_active", [])?;
    Ok(())
}

/// Undo one recorded action: replay its inverse statements newest-first in
/// one transaction, then delete its journal rows. Refused with
/// [`DbError::UndoBlocked`] when a later still-undoable action touched the
/// same rows.
pub fn undo_action(conn: &Connection, id: i64) -> Result<()> {
    let label: String = conn
        .query_row("SELECT label FROM undo_actions WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .map_err(|_| DbError::UnknownUndoAction(id))?;
    let newer: Option<String> = conn
        .query_row(
            "SELECT a.label
             FROM undo_log l
             JOIN undo_log m ON m.tbl = l.tbl AND m.row_id = l.row_id
             JOIN undo_actions a ON a.id = m.action_id
             WHERE l.action_id = ?1 AND m.action_id > ?1
             LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .ok();
    if let Some(newer) = newer {
        return Err(DbError::UndoBlocked {
            action: label,
            newer,
        });
    }
    // The replay itself must not be journaled.
    conn.execute("DELETE FROM _undo_active", [])?;
    let tx = conn.unchecked_transaction()?;
    let statements: Vec<String> = tx
        .prepare("SELECT inv_sql FROM undo_log WHERE action_id = ?1 ORDER BY seq DESC")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for sql in &statements {
        tx.execute(sql, [])?;
    }
    tx.execute("DELETE FROM undo_log WHERE action_id = ?1", [id])?;
    tx.execute("DELETE FROM undo_actions WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// Undo the most recent action. Returns its id, or `None` when the journal
/// is empty.
pub fn undo_last(conn: &Connection) -> Result<Option<i64>> {
    let last = conn.query_row(
        "SELECT id FROM undo_actions ORDER BY id DESC LIMIT 1",
        [],
        |r| r.get::<_, i64>(0),
    );
    match last {
        Ok(id) => {
            undo_action(conn, id)?;
            Ok(Some(id))
        }
        Err(_) => Ok(None),
    }
}

/// Empty the journal without reverting anything; called at app startup.
pub fn clear_undo(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM undo_log", [])?;
    conn.execute("DELETE FROM undo_actions", [])?;
    Ok(())
}

#[cfg(test)]
mod tests;
