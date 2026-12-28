use crate::domain::{AppError, DocumentSave, Result, WorkspaceState};
use crate::repository;
use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use uuid::Uuid;

pub fn create(db: &mut Connection, workspace: &str, title: &str) -> Result<WorkspaceState> {
    let title = title.trim();
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err(AppError::new("title", "Enter a title on one line."));
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let thought = Uuid::new_v4().to_string();
    let document = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO thoughts(id, workspace_id, title) VALUES (?1, ?2, ?3)",
        params![thought, workspace, title],
    )?;
    tx.execute(
        "INSERT INTO documents(id, thought_id, title) VALUES (?1, ?2, 'Notes.md')",
        params![document, thought],
    )?;
    tx.execute(
        "INSERT INTO thought_layouts(thought_id) VALUES (?1)",
        [&thought],
    )?;
    tx.execute(
        "INSERT INTO layout_panels(thought_id, slot, document_id) VALUES (?1, 0, ?2)",
        params![thought, document],
    )?;
    navigate(tx, workspace, Some(&thought))
}

pub fn open(db: &mut Connection, workspace: &str, thought: Option<&str>) -> Result<WorkspaceState> {
    navigate(
        db.transaction_with_behavior(TransactionBehavior::Immediate)?,
        workspace,
        thought,
    )
}

pub(crate) fn navigate(tx: Transaction<'_>, workspace: &str, thought: Option<&str>) -> Result<WorkspaceState> {
    repository::activate(&tx, workspace)?;
    if let Some(id) = thought {
        tx.execute("INSERT INTO layout_panels(thought_id,slot,document_id)
          SELECT ?1,0,d.id FROM documents d WHERE d.thought_id=?1
          AND NOT EXISTS(SELECT 1 FROM layout_panels WHERE thought_id=?1) ORDER BY d.search_id LIMIT 1",[id])?;
        let changed = tx.execute(
            "UPDATE thoughts SET last_opened_at = max(CAST(unixepoch('subsec') * 1000 AS INTEGER),
               coalesce((SELECT max(last_opened_at)+1 FROM thoughts WHERE workspace_id=?1),0))
             WHERE workspace_id=?1 AND id=?2",
            [workspace, id],
        )?;
        if changed == 0 {
            return Err(AppError::new(
                "missing",
                "That thought is unavailable in this workspace.",
            ));
        }
        tx.execute(
            "INSERT INTO workspace_resume(workspace_id, thought_id) VALUES (?1, ?2)
                    ON CONFLICT(workspace_id) DO UPDATE SET thought_id=excluded.thought_id",
            [workspace, id],
        )?;
    } else {
        tx.execute(
            "DELETE FROM workspace_resume WHERE workspace_id=?1",
            [workspace],
        )?;
    }
    let state = repository::snapshot(&tx)?;
    if thought.is_some() && state.editor.is_none() {
        return Err(AppError::new(
            "missing",
            "Could not find this thought’s primary document.",
        ));
    }
    tx.commit()?;
    Ok(state)
}

pub fn save(db: &mut Connection, edit: &DocumentSave) -> Result<i64> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut revision = edit.revision;
    if let Some(markdown) = &edit.markdown {
        let changed = tx.execute(
            "UPDATE documents SET markdown=?1, revision=revision+1,
                updated_at=CAST(unixepoch('subsec') * 1000 AS INTEGER)
             WHERE id=?2 AND revision=?3 AND EXISTS (
               SELECT 1 FROM layout_panels WHERE thought_id=?4 AND document_id=?2
             )",
            params![markdown, edit.document_id, revision, edit.thought_id],
        )?;
        if changed == 0 {
            return Err(AppError::new("conflict",
                "The saved note changed elsewhere. Your edits are still here. Copy them before reloading."));
        }
        revision += 1;
        tx.execute(
            "UPDATE thoughts SET updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER)
            WHERE id=(SELECT thought_id FROM documents WHERE id=?1)",
            [&edit.document_id],
        )?;
    }
    // Selection and scroll updates alone never rewrite text or touch the FTS index.
    let changed = tx.execute(
        "UPDATE layout_panels SET cursor=?1, anchor=?2, scroll_top=?3, scroll_left=?4,
                scroll_from=?8, scroll_offset=?9, mode=?10, preview_top=?11, preview_left=?12
         WHERE thought_id=?5 AND document_id=?6
         AND EXISTS (SELECT 1 FROM documents WHERE id=?6 AND revision=?7)",
        params![
            edit.cursor,
            edit.anchor,
            edit.scroll_top,
            edit.scroll_left,
            edit.thought_id,
            edit.document_id,
            revision,
            edit.scroll_from,
            edit.scroll_offset,
            edit.mode,
            edit.preview_top,
            edit.preview_left
        ],
    )?;
    if changed == 0 {
        return Err(AppError::new(
            "stale",
            "This document is no longer current. Copy any unsaved edits before reloading.",
        ));
    }
    tx.commit()?;
    Ok(revision)
}
