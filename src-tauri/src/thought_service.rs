use crate::domain::{AppError, Result, ThoughtList, ThoughtSummary, ThoughtUpdate};
use rusqlite::{params, Connection, TransactionBehavior};
use std::collections::HashMap;
use uuid::Uuid;

// The search box accepts ordinary prose. Quote tokens so FTS operators in pasted
// text never change the meaning of a search or produce a query syntax error.
fn terms(query: &str) -> String {
    let words: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect();
    if words.is_empty() {
        "\"\"".into()
    } else {
        words.join(" AND ")
    }
}

pub fn list(
    db: &mut Connection,
    workspace: &str,
    query: &str,
    completed: bool,
) -> Result<ThoughtList> {
    let tx = db.transaction()?;
    let query = query.trim();
    let mut assignments: HashMap<String, Vec<String>> = HashMap::new();
    let mut flags = vec![];
    {
        let mut stmt = tx.prepare(
            "SELECT f.name, a.thought_id FROM flags f
             LEFT JOIN thought_flags a ON a.flag_id=f.id
             WHERE f.workspace_id=?1 ORDER BY f.name COLLATE NOCASE, f.id",
        )?;
        let mut rows = stmt.query([workspace])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            if flags.last() != Some(&name) {
                flags.push(name.clone());
            }
            if let Some(id) = row.get::<_, Option<String>>(1)? {
                assignments.entry(id).or_default().push(name);
            }
        }
    }
    let items = {
        let mut stmt = tx.prepare_cached(include_str!("list_thoughts.sql"))?;
        let rows = stmt.query_map(params![workspace, completed, query, terms(query)], |row| {
            let id: String = row.get(0)?;
            Ok(ThoughtSummary {
                flags: assignments.remove(&id).unwrap_or_default(),
                id,
                title: row.get(1)?,
                status: row.get(2)?,
                opened: row.get(3)?,
                excerpt: row.get(4)?,
                document: row.get(5)?,
                description: row.get(6)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    tx.commit()?;
    Ok(ThoughtList { items, flags })
}

// Inline changes never resubmit an old title, description or set of flags.
pub fn set_status(
    db: &Connection,
    workspace: &str,
    id: &str,
    expected: crate::domain::ThoughtStatus,
    status: crate::domain::ThoughtStatus,
) -> Result<()> {
    let n = db.execute(
        "UPDATE thoughts SET status=?1,updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER)
      WHERE workspace_id=?2 AND id=?3 AND status=?4",
        params![status, workspace, id, expected],
    )?;
    if n != 1 {
        return Err(AppError::new(
            "status_changed",
            "This thought changed. Check its current status and try again.",
        ));
    }
    Ok(())
}

pub fn update(db: &mut Connection, workspace: &str, edit: ThoughtUpdate) -> Result<()> {
    let title = edit.title.trim();
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err(AppError::new("title", "Enter a title on one line."));
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = edit.status;
    let changed = tx.execute(
        "UPDATE thoughts SET title=?1,status=?2,description=?5,updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER)
         WHERE workspace_id=?3 AND id=?4", params![title,status,workspace,edit.id,edit.description.trim()])?;
    if changed == 0 {
        return Err(AppError::new(
            "missing",
            "This thought is no longer available.",
        ));
    }
    tx.execute("DELETE FROM thought_flags WHERE thought_id=?1", [&edit.id])?;
    for flag in edit.flags {
        let name = flag.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(AppError::new("flag", "Enter a flag name on one line."));
        }
        tx.execute(
            "INSERT INTO flags(id,workspace_id,name)
             SELECT ?1,?2,?3 WHERE NOT EXISTS
             (SELECT 1 FROM flags WHERE workspace_id=?2 AND name=?3 COLLATE NOCASE)",
            params![Uuid::new_v4().to_string(), workspace, name],
        )?;
        tx.execute(
            "INSERT INTO thought_flags(workspace_id,thought_id,flag_id)
             SELECT ?1,?2,id FROM flags WHERE workspace_id=?1 AND name=?3 COLLATE NOCASE
             ON CONFLICT(thought_id,flag_id) DO NOTHING",
            params![workspace, edit.id, name],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn delete(
    db: &mut Connection,
    workspace: &str,
    id: &str,
) -> Result<crate::domain::WorkspaceState> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    crate::repository::activate(&tx, workspace)?;
    // SQLite foreign keys also remove inbound edges and panels in other thoughts.
    if tx.execute(
        "DELETE FROM thoughts WHERE workspace_id=?1 AND id=?2",
        [workspace, id],
    )? != 1
    {
        return Err(AppError::new(
            "missing",
            "This thought is no longer available.",
        ));
    }
    let snapshot = crate::repository::snapshot(&tx)?;
    tx.commit()?;
    Ok(snapshot)
}
