//! Starter rules pack (004): a curated data file of substring rules for
//! common Canadian merchants, mapped onto a starter category tree.
//!
//! The data lives in `data/starter_pack.txt`, one `Parent > Child | PATTERN`
//! line per rule, `include_str!`-ed at build time. [`plan_starter_pack`]
//! previews what loading it would do to a database — rules are skipped when
//! the pattern already exists, categories are matched by case-insensitive
//! parent › child name, and the rest are listed as new.
//! [`apply_starter_pack`] writes a plan in one transaction, creating the
//! missing categories only when told to.

use std::collections::{HashMap, HashSet};

use financi_core::CategoryKind;
use financi_core::rules::{CompiledRules, Rule};
use rusqlite::OptionalExtension;
use rusqlite::{Connection, params};

use crate::Result;
use crate::categories::{create_child, create_parent, ensure_assignable};
use crate::rules::{list_rules, reapply_rules};

const PACK_TEXT: &str = include_str!("../data/starter_pack.txt");

/// One entry of the pack data file: a substring rule and the parent ›
/// child category it belongs under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackRule {
    pub parent: String,
    pub child: String,
    pub pattern: String,
}

/// Parse the pack file: blank lines and `#` comments are skipped, and so
/// are malformed lines (missing `>` or `|`, empty parts).
fn parse_pack(text: &str) -> Vec<PackRule> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((category, pattern)) = line.split_once('|') else {
            continue;
        };
        let Some((parent, child)) = category.split_once('>') else {
            continue;
        };
        let (parent, child, pattern) = (parent.trim(), child.trim(), pattern.trim());
        if parent.is_empty() || child.is_empty() || pattern.is_empty() {
            continue;
        }
        entries.push(PackRule {
            parent: parent.to_string(),
            child: child.to_string(),
            pattern: pattern.to_string(),
        });
    }
    entries
}

/// One pack rule resolved against the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedRule {
    pub parent: String,
    pub child: String,
    pub pattern: String,
    /// The existing child category this rule targets, or `None` when no
    /// parent › child category of these names exists yet.
    pub category_id: Option<i64>,
}

/// What [`plan_starter_pack`] would do: the rules to add (pack patterns the
/// database already has are skipped), the categories to create (each pair
/// once; a pair whose parent is also new creates both), and how many
/// currently uncategorized unlocked rows the new rules would win.
#[derive(Debug, Clone, Default)]
pub struct StarterPlan {
    pub rules: Vec<PlannedRule>,
    pub new_categories: Vec<(String, String)>,
    pub would_categorize: usize,
}

/// Case key for pattern and category-name matching.
fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// Preview loading the starter pack into this database.
pub fn plan_starter_pack(conn: &Connection) -> Result<StarterPlan> {
    // Existing child categories by case-insensitive parent › child name.
    let mut child_ids: HashMap<(String, String), i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT c.name, p.name, c.id FROM categories c \
               JOIN categories p ON p.id = c.parent_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (name, parent, id) = row?;
            child_ids.insert((lower(&parent), lower(&name)), id);
        }
    }
    let existing_rules = list_rules(conn)?;
    let existing_patterns: HashSet<String> = existing_rules
        .iter()
        .map(|r| lower(r.pattern.trim()))
        .collect();

    let mut plan = StarterPlan::default();
    let mut seen_pattern = HashSet::new();
    let mut planned_new = HashSet::new();
    for entry in parse_pack(PACK_TEXT) {
        // Skip patterns the database already has (any case) and pack
        // duplicates, so applying can't insert a rule twice.
        let key = lower(&entry.pattern);
        if existing_patterns.contains(&key) || !seen_pattern.insert(key) {
            continue;
        }
        let category_id = child_ids
            .get(&(lower(&entry.parent), lower(&entry.child)))
            .copied();
        if category_id.is_none() && planned_new.insert((lower(&entry.parent), lower(&entry.child)))
        {
            plan.new_categories
                .push((entry.parent.clone(), entry.child.clone()));
        }
        plan.rules.push(PlannedRule {
            parent: entry.parent,
            child: entry.child,
            pattern: entry.pattern,
            category_id,
        });
    }

    // Preview count: one combined rule set (existing rules plus the
    // planned ones under fake ids above the current maximum) decides each
    // uncategorized, unlocked, visible row; a row counts when a planned
    // rule wins it. Rules whose category would be created count too —
    // with `create_missing` they win the row, otherwise apply skips them.
    if !plan.rules.is_empty() {
        let first_planned = existing_rules.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let mut combined = existing_rules;
        combined.extend(plan.rules.iter().enumerate().map(|(i, r)| Rule {
            id: first_planned + i as i64,
            pattern: r.pattern.clone(),
            is_regex: false,
            // Only the winning rule id is read here; the sentinel keeps
            // unmapped rules distinct from every real category.
            category_id: r.category_id.unwrap_or(i64::MIN),
        }));
        let compiled = CompiledRules::new(&combined);
        let mut stmt = conn.prepare(
            "SELECT description_raw FROM transactions \
              WHERE category_locked = 0 AND category_id IS NULL AND hidden = 0",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            if compiled
                .winner_ids(&row?)
                .is_some_and(|(rule_id, _)| rule_id >= first_planned)
            {
                plan.would_categorize += 1;
            }
        }
    }
    Ok(plan)
}

fn find_parent(conn: &Connection, name: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM categories WHERE parent_id IS NULL AND name = ?1 COLLATE NOCASE",
            [name],
            |r| r.get(0),
        )
        .optional()?)
}

fn find_child(conn: &Connection, parent_id: i64, name: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM categories WHERE parent_id = ?1 AND name = ?2 COLLATE NOCASE",
            params![parent_id, name],
            |r| r.get(0),
        )
        .optional()?)
}

/// The child category `parent > child`, created (expense kind) when it
/// doesn't exist yet.
fn resolve_or_create(conn: &Connection, parent: &str, child: &str) -> Result<i64> {
    let parent_id = match find_parent(conn, parent)? {
        Some(id) => id,
        None => create_parent(conn, parent, CategoryKind::Expense)?,
    };
    match find_child(conn, parent_id, child)? {
        Some(id) => Ok(id),
        None => create_child(conn, parent_id, child),
    }
}

/// Write the plan in one transaction: rules whose target category is
/// missing get it created only when `create_missing`, otherwise they are
/// skipped; patterns a previous apply (or the user) already added are
/// skipped, so applying twice adds nothing. The rules then re-run once
/// over the unlocked rows and recurring detection runs before the commit
/// — the v1.3 convention for rule-write sites ([`crate::rules::add_rule`]).
/// Locked rows are never touched.
pub fn apply_starter_pack(
    conn: &Connection,
    plan: &StarterPlan,
    create_missing: bool,
) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let mut patterns: HashSet<String> = list_rules(&tx)?
        .iter()
        .map(|r| lower(r.pattern.trim()))
        .collect();
    let mut inserted = 0usize;
    for rule in &plan.rules {
        let pattern = rule.pattern.trim();
        if pattern.is_empty() || patterns.contains(&lower(pattern)) {
            continue;
        }
        // A target deleted between plan and apply re-resolves (or skips),
        // the same as a never-existing one.
        let category_id = match rule
            .category_id
            .filter(|id| ensure_assignable(&tx, *id).is_ok())
        {
            Some(id) => id,
            None if create_missing => resolve_or_create(&tx, &rule.parent, &rule.child)?,
            None => continue,
        };
        tx.execute(
            "INSERT INTO category_rules (pattern, is_regex, category_id) VALUES (?1, 0, ?2)",
            params![pattern, category_id],
        )?;
        patterns.insert(lower(pattern));
        inserted += 1;
    }
    if inserted > 0 {
        reapply_rules(&tx)?;
        crate::recurring::detect_recurring(&tx)?;
    }
    tx.commit()?;
    Ok(())
}
