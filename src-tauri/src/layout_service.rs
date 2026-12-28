use crate::{
    domain::{AppError, EditorNote, EditorSession, Result, WorkspaceState},
    repository,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChoice {
    pub id: String,
    pub title: String,
    pub owner_id: String,
    pub owner_title: String,
    pub relevant: bool,
    pub done: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum PanelChange {
    Create { title: String },
    Show { id: String },
    Rename { title: String },
    Delete { id: String },
    Close,
    Dismiss,
}

pub fn resume(db: &Connection) -> Result<Option<EditorSession>> {
    let current = db
        .query_row(
            "SELECT t.id, t.title, t.workspace_id,
                coalesce(json_extract(l.layout_json,'$.x'),0.5),
                coalesce(json_extract(l.layout_json,'$.y'),0.5)
         FROM session s JOIN workspace_resume r ON r.workspace_id=s.workspace_id
         JOIN thoughts t ON t.id=r.thought_id
         JOIN thought_layouts l ON l.thought_id=t.id",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            },
        )
        .optional()?;
    let Some((thought_id, title, workspace, split_x, split_y)) = current else {
        return Ok(None);
    };
    let mut stmt = db.prepare_cached(
        "SELECT o.id, o.title, d.id, d.title, d.markdown, d.revision,
                p.cursor, p.anchor, p.scroll_top, p.scroll_left, p.scroll_from, p.scroll_offset,
                p.mode, p.preview_top, p.preview_left
         FROM layout_panels p JOIN documents d ON d.id=p.document_id
         JOIN thoughts o ON d.thought_id=o.id
         WHERE p.thought_id=?1 AND o.workspace_id=?2 ORDER BY p.slot",
    )?;
    let panels = stmt
        .query_map([&thought_id, &workspace], |row| {
            Ok(EditorNote {
                thought_id: thought_id.clone(),
                owner_id: row.get(0)?,
                title: row.get(1)?,
                document_id: row.get(2)?,
                document_title: row.get(3)?,
                markdown: row.get(4)?,
                revision: row.get(5)?,
                cursor: row.get(6)?,
                anchor: row.get(7)?,
                scroll_top: row.get(8)?,
                scroll_left: row.get(9)?,
                scroll_from: row.get(10)?,
                scroll_offset: row.get(11)?,
                mode: row.get(12)?,
                preview_top: row.get(13)?,
                preview_left: row.get(14)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(EditorSession {
        thought_id,
        title,
        panels,
        split_x,
        split_y,
    }))
}

// The chooser needs titles, never the bodies of unopened documents.
pub fn choices(db: &Connection, thought: &str) -> Result<Vec<DocumentChoice>> {
    let mut stmt = db.prepare_cached(
        "SELECT d.id,d.title,t.id,t.title,r.thought_id IS NOT NULL,t.status='DONE'
         FROM thoughts context JOIN thoughts t ON context.workspace_id=t.workspace_id
         JOIN documents d ON d.thought_id=t.id
         LEFT JOIN relevants r ON r.thought_id=context.id AND r.relevant_thought_id=t.id
         WHERE context.id=?1
         ORDER BY t.id=?1 DESC,r.thought_id IS NOT NULL DESC,t.last_opened_at DESC,t.id,d.created_at,d.search_id")?;
    let rows = stmt.query_map([thought], |r| {
        Ok(DocumentChoice {
            id: r.get(0)?,
            title: r.get(1)?,
            owner_id: r.get(2)?,
            owner_title: r.get(3)?,
            relevant: r.get(4)?,
            done: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn name(input: &str) -> Result<String> {
    let title = input.trim();
    let stem = if title.to_ascii_lowercase().ends_with(".md") {
        &title[..title.len() - 3]
    } else {
        title
    };
    let stem = stem.trim();
    if stem.is_empty() || stem.chars().any(char::is_control) {
        return Err(AppError::new("name", "Enter a document name on one line."));
    }
    Ok(format!("{stem}.md"))
}

fn stale() -> AppError {
    AppError::new(
        "stale_layout",
        "The open documents have changed. Reopen this thought to refresh its panels.",
    )
}

// A cascade can leave slot gaps. The UI addresses the ordered set, not stale
// row numbers. Compare the IDs under the write lock before changing anything.
fn verify(db: &Connection, thought: &str, expected: &[String]) -> Result<Vec<i64>> {
    let mut stmt = db.prepare_cached(
        "SELECT slot,document_id FROM layout_panels WHERE thought_id=?1 ORDER BY slot",
    )?;
    let mut rows = stmt.query([thought])?;
    let mut slots = Vec::new();
    while let Some(row) = rows.next()? {
        if expected.get(slots.len()) != Some(&row.get::<_, String>(1)?) {
            return Err(stale());
        }
        slots.push(row.get(0)?);
    }
    if slots.len() != expected.len() || (!slots.is_empty() && slots.first() != Some(&0)) {
        return Err(stale());
    }
    Ok(slots)
}

// Preserve the promoted panel's cursor and mode. An owned document must
// always occupy slot zero, even if all other panels are external references.
pub(crate) fn remove_primary(
    db: &Connection,
    thought: &str,
    id: &str,
    deleting: bool,
) -> Result<()> {
    let next: Option<(String, Option<i64>)> = db
        .query_row(
            "SELECT d.id,p.slot FROM documents d LEFT JOIN layout_panels p
          ON p.document_id=d.id AND p.thought_id=?1
         WHERE d.thought_id=?1 AND d.id<>?2
         ORDER BY p.slot IS NULL,p.slot,d.search_id LIMIT 1",
            [thought, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (replacement,slot)=match next{
        Some(pair)=>pair,
        None if deleting=>{
            let fresh=Uuid::new_v4().to_string();
            db.execute("INSERT INTO documents(id,thought_id,title) VALUES(?1,?2,'Notes.md')",[&fresh,thought])?;
            (fresh,None)
        }
        None=>return Err(AppError::new("primary","Keep one document from this thought open. Choose a replacement or return to the workspace.")),
    };
    if let Some(position) = slot {
        db.execute(
            "DELETE FROM layout_panels WHERE thought_id=?1 AND slot=0",
            [thought],
        )?;
        db.execute(
            "UPDATE layout_panels SET slot=0 WHERE thought_id=?1 AND slot=?2",
            params![thought, position],
        )?;
    } else {
        db.execute(
            "UPDATE layout_panels SET document_id=?1,mode='raw',cursor=0,anchor=0,scroll_top=0,
            scroll_left=0,scroll_from=0,scroll_offset=0,preview_top=0,preview_left=0
            WHERE thought_id=?2 AND slot=0",
            [&replacement, thought],
        )?;
    }
    Ok(())
}

pub fn change(
    db: &mut Connection,
    thought: &str,
    expected: &[String],
    slot: usize,
    change: PanelChange,
) -> Result<WorkspaceState> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let slots = verify(&tx, thought, expected)?;
    if slot > slots.len() || slot >= 4 {
        return Err(AppError::new(
            "limit",
            "A thought can display at most four panels.",
        ));
    }
    let workspace:String=tx.query_row(
        "SELECT s.workspace_id FROM session s JOIN workspace_resume r ON r.workspace_id=s.workspace_id WHERE r.thought_id=?1",
        [thought],|r|r.get(0)).optional()?.ok_or_else(stale)?;
    let next = match change {
        PanelChange::Create { title } => {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO documents(id,thought_id,title) VALUES(?1,?2,?3)",
                params![id, thought, name(&title)?],
            )?;
            Some(id)
        }
        PanelChange::Show { id } => {
            let owner: Option<String> = tx
                .query_row(
                    "SELECT d.thought_id FROM documents d JOIN thoughts t ON t.id=d.thought_id
                 WHERE d.id=?1 AND t.workspace_id=?2",
                    [&id, &workspace],
                    |r| r.get(0),
                )
                .optional()?;
            if owner.is_none() || (slot == 0 && owner.as_deref() != Some(thought)) {
                return Err(AppError::new("owner","Choose a document from this thought for the primary panel and from this workspace for references."));
            }
            if expected.contains(&id) {
                return Err(AppError::new("duplicate", "This document is already open."));
            }
            Some(id)
        }
        PanelChange::Rename { title } => {
            let id = expected.get(slot).ok_or_else(stale)?;
            tx.execute("UPDATE documents SET title=?1,updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER) WHERE id=?2",
                params![name(&title)?,id])?;
            None
        }
        PanelChange::Delete { id } => {
            if expected.first() == Some(&id) {
                remove_primary(&tx, thought, &id, true)?;
            }
            if tx.execute(
                "DELETE FROM documents WHERE id=?1 AND thought_id=?2",
                [&id, thought],
            )? != 1
            {
                return Err(AppError::new(
                    "owner",
                    "Delete a document from its owning thought.",
                ));
            }
            None
        }
        PanelChange::Close => {
            let id = expected.get(slot).ok_or_else(stale)?;
            if slot == 0 {
                remove_primary(&tx, thought, id, false)?;
            } else {
                tx.execute(
                    "DELETE FROM layout_panels WHERE thought_id=?1 AND document_id=?2",
                    [thought, id],
                )?;
            }
            None
        }
        PanelChange::Dismiss => {
            let id = expected.get(slot).ok_or_else(stale)?;
            tx.execute("DELETE FROM layout_panels WHERE thought_id=?1 AND document_id=?2",[thought,id])?;
            let mut remaining=slots.iter().enumerate().filter(|(i,_)|*i!=slot).map(|(_,n)|*n).collect::<Vec<_>>();
            // Promote an already-open owned document when possible, without opening another file.
            if slot==0 {
                let owned:Option<i64>=tx.query_row("SELECT p.slot FROM layout_panels p JOIN documents d ON d.id=p.document_id WHERE p.thought_id=?1 AND d.thought_id=?1 ORDER BY p.slot LIMIT 1",[thought],|r|r.get(0)).optional()?;
                if let Some(n)=owned { remaining.retain(|s|*s!=n);remaining.insert(0,n); }
            }
            // Delete and reinsert to avoid composite-key collisions while reordering.
            let mut rows=Vec::new();
            for n in remaining {
                rows.push(tx.query_row("SELECT document_id,cursor,anchor,scroll_top,scroll_left,scroll_from,scroll_offset,mode,preview_top,preview_left FROM layout_panels WHERE thought_id=?1 AND slot=?2",params![thought,n],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,f64>(3)?,r.get::<_,f64>(4)?,r.get::<_,i64>(5)?,r.get::<_,f64>(6)?,r.get::<_,String>(7)?,r.get::<_,f64>(8)?,r.get::<_,f64>(9)?)))?);
            }
            tx.execute("DELETE FROM layout_panels WHERE thought_id=?1",[thought])?;
            for (i,r) in rows.iter().enumerate() {
                tx.execute("INSERT INTO layout_panels(thought_id,slot,document_id,cursor,anchor,scroll_top,scroll_left,scroll_from,scroll_offset,mode,preview_top,preview_left) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![thought,i as i64,r.0,r.1,r.2,r.3,r.4,r.5,r.6,r.7,r.8,r.9])?;
            }
            None
        }
    };
    if let Some(id) = next {
        if let Some(existing) = slots.get(slot) {
            tx.execute("UPDATE layout_panels SET document_id=?1, mode='raw', cursor=0, anchor=0,
                scroll_top=0, scroll_left=0, scroll_from=0, scroll_offset=0, preview_top=0, preview_left=0
                WHERE thought_id=?2 AND slot=?3",params![id,thought,existing])?;
        } else {
            // Close gaps left by a removed reference before appending.
            if slots.last() != Some(&(slot as i64 - 1)) {
                for (i, old) in slots.iter().enumerate() {
                    if *old != i as i64 {
                        tx.execute(
                            "UPDATE layout_panels SET slot=?1 WHERE thought_id=?2 AND slot=?3",
                            params![i as i64, thought, old],
                        )?;
                    }
                }
            }
            tx.execute(
                "INSERT INTO layout_panels(thought_id,slot,document_id) VALUES(?1,?2,?3)",
                params![thought, slot as i64, id],
            )?;
            tx.execute(
                "UPDATE thought_layouts SET layout_json='{}' WHERE thought_id=?1",
                [thought],
            )?;
        }
    }
    let state = repository::snapshot(&tx)?;
    tx.commit()?;
    Ok(state)
}

pub fn save_splits(
    db: &mut Connection,
    thought: &str,
    expected: &[String],
    x: f64,
    y: f64,
) -> Result<()> {
    if !(0.1..=0.9).contains(&x) || !(0.1..=0.9).contains(&y) {
        return Err(AppError::new("split", "The divider is out of bounds."));
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    verify(&tx, thought, expected)?;
    tx.execute(
        "UPDATE thought_layouts SET layout_json=json_object('x',?1,'y',?2),
        updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER) WHERE thought_id=?3",
        params![x, y, thought],
    )?;
    tx.commit()?;
    Ok(())
}
