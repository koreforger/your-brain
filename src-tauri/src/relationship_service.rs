use crate::domain::{AppError, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct Thought {
    pub id: String,
    pub title: String,
    pub done: bool,
    pub status: crate::domain::ThoughtStatus,
}

#[derive(Debug, Serialize)]
pub struct Dependency {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Serialize)]
pub struct Relevant {
    pub source: String,
    pub target: String,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Relationships {
    pub thoughts: Vec<Thought>,
    pub dependencies: Vec<Dependency>,
    pub relevants: Vec<Relevant>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Change {
    AddDependency,
    RemoveDependency,
    SetRelevant { reason: Option<String> },
    RemoveRelevant,
}

// Titles and the two edge sets are read at one point in time. No document content
// crosses the IPC boundary when focusing the graph or choosing a link.
fn snapshot(db: &Connection, workspace: &str) -> Result<Relationships> {
    let mut nodes = db.prepare_cached(
        "SELECT id, title, status='DONE',status FROM thoughts WHERE workspace_id=?1
         ORDER BY last_opened_at DESC, search_id DESC",
    )?;
    let thoughts = nodes
        .query_map([workspace], |row| {
            Ok(Thought {
                id: row.get(0)?,
                title: row.get(1)?,
                done: row.get(2)?,
                status: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut links = db.prepare_cached(
        "SELECT thought_id, depends_on_thought_id FROM dependencies
         WHERE workspace_id=?1 ORDER BY rowid",
    )?;
    let dependencies = links
        .query_map([workspace], |row| {
            Ok(Dependency {
                source: row.get(0)?,
                target: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut background = db.prepare_cached(
        "SELECT thought_id, relevant_thought_id, reason FROM relevants
         WHERE workspace_id=?1 ORDER BY rowid",
    )?;
    let relevants = background
        .query_map([workspace], |row| {
            Ok(Relevant {
                source: row.get(0)?,
                target: row.get(1)?,
                reason: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Relationships {
        thoughts,
        dependencies,
        relevants,
    })
}

pub fn load(db: &mut Connection, workspace: &str) -> Result<Relationships> {
    let tx = db.transaction()?;
    let data = snapshot(&tx, workspace)?;
    tx.commit()?;
    Ok(data)
}

pub fn change(
    db: &mut Connection,
    workspace: &str,
    source: &str,
    target: &str,
    change: Change,
) -> Result<Relationships> {
    if source == target {
        return Err(AppError::new(
            "self_link",
            "A thought cannot link to itself.",
        ));
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let pair = [workspace, source, target];
    let count: i64 = tx.query_row(
        "SELECT count(*) FROM thoughts WHERE workspace_id=?1 AND id IN (?2, ?3)",
        pair,
        |row| row.get(0),
    )?;
    if count != 2 {
        return Err(AppError::new(
            "missing",
            "Both thoughts must exist in this workspace.",
        ));
    }
    match change {
        Change::AddDependency => {
            // The recursive SQL trigger in migration 001 also protects concurrent
            // callers and cycles that run through hidden completed thoughts.
            let inserted = tx
                .execute(
                    "INSERT INTO dependencies(workspace_id,thought_id,depends_on_thought_id)
                 VALUES (?1,?2,?3) ON CONFLICT DO NOTHING",
                    pair,
                )
                .map_err(|e| match &e {
                    rusqlite::Error::SqliteFailure(_, Some(msg)) if msg == "dependency cycle" => {
                        AppError::new(
                            "cycle",
                            "That thought already depends on this one, directly or indirectly.",
                        )
                    }
                    _ => e.into(),
                })?;
            if inserted == 0 {
                return Err(AppError::new(
                    "duplicate",
                    "This dependency already exists.",
                ));
            }
        }
        Change::RemoveDependency => {
            tx.execute("DELETE FROM dependencies WHERE workspace_id=?1 AND thought_id=?2 AND depends_on_thought_id=?3", pair)?;
        }
        Change::SetRelevant { reason } => {
            let reason = reason.as_deref().map(str::trim).filter(|s| !s.is_empty());
            tx.execute(
                "INSERT INTO relevants(workspace_id, thought_id, relevant_thought_id, reason)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(thought_id, relevant_thought_id) DO UPDATE SET reason=excluded.reason",
                params![workspace, source, target, reason],
            )?;
        }
        Change::RemoveRelevant => {
            tx.execute("DELETE FROM relevants WHERE workspace_id=?1 AND thought_id=?2 AND relevant_thought_id=?3", pair)?;
        }
    }
    tx.execute(
        "UPDATE thoughts SET updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER) WHERE id=?1",
        [source],
    )?;
    let data = snapshot(&tx, workspace)?;
    tx.commit()?;
    Ok(data)
}
