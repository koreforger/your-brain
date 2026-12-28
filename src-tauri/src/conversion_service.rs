use crate::{
    domain::{AppError, Result, WorkspaceState},
    editor_service,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize)]
pub struct Plan {
    pub title: String,
    pub documents: Vec<(String, String, i64)>,
    pub metadata: bool,
    pub stamp: String,
}

fn missing() -> AppError {
    AppError::new(
        "conversion",
        "This thought or document changed. Close the review and try again.",
    )
}

fn details(db: &Connection, workspace: &str, source: &str) -> Result<String> {
    db.query_row("SELECT json_object('id',t.id,'title',t.title,'description',t.description,'status',t.status,
      'colour',t.colour,'pin',t.pin_position,'remindAt',t.remind_at,'reminder',t.reminder,
      'flags',json((SELECT json_group_array(f.name) FROM thought_flags a JOIN flags f ON f.id=a.flag_id WHERE a.thought_id=t.id ORDER BY f.name)),
      'dependencies',json((SELECT json_group_array(json_object('from',d.thought_id,'to',d.depends_on_thought_id,'fromTitle',a.title,'toTitle',b.title)) FROM dependencies d JOIN thoughts a ON a.id=d.thought_id JOIN thoughts b ON b.id=d.depends_on_thought_id WHERE d.thought_id=t.id OR d.depends_on_thought_id=t.id)),
      'relevant',json((SELECT json_group_array(json_object('from',r.thought_id,'to',r.relevant_thought_id,'reason',r.reason,'fromTitle',a.title,'toTitle',b.title)) FROM relevants r JOIN thoughts a ON a.id=r.thought_id JOIN thoughts b ON b.id=r.relevant_thought_id WHERE r.thought_id=t.id OR r.relevant_thought_id=t.id)))
      FROM thoughts t JOIN workspaces w ON w.id=t.workspace_id WHERE t.id=?1 AND t.workspace_id=?2 AND w.archived IS NULL", [source,workspace], |r|r.get(0)).optional()?.ok_or_else(missing)
}

pub fn prepare(
    db: &Connection,
    workspace: &str,
    source: &str,
    document: Option<&str>,
) -> Result<Plan> {
    let metadata = details(db, workspace, source)?;
    let value: serde_json::Value = serde_json::from_str(&metadata).map_err(|_| missing())?;
    let mut q = db.prepare(
        "SELECT id,title,revision FROM documents WHERE thought_id=?1 ORDER BY search_id",
    )?;
    let documents = q
        .query_map([source], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if documents.is_empty() || document.is_some_and(|id| !documents.iter().any(|d| d.0 == id)) {
        return Err(missing());
    }
    let stamp = serde_json::to_string(&(&metadata, &documents)).map_err(|_| missing())?;
    let meaningful = value["description"] != ""
        || value["status"] != "IDEA"
        || !value["remindAt"].is_null()
        || value["flags"].as_array().is_some_and(|a| !a.is_empty())
        || value["dependencies"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        || value["relevant"].as_array().is_some_and(|a| !a.is_empty())
        || !value["pin"].is_null()
        || !value["colour"].is_null();
    Ok(Plan {
        title: value["title"].as_str().unwrap_or_default().into(),
        documents,
        metadata: meaningful,
        stamp,
    })
}

// Synced document ownership is immutable. Recreate the record and redirect local
// references before deleting the original; existing sync peers understand this.
fn transfer(
    db: &Connection,
    source: &str,
    target: &str,
    id: &str,
    title: Option<&str>,
) -> Result<String> {
    let fresh = Uuid::new_v4().to_string();
    db.execute("INSERT INTO documents(id,thought_id,title,markdown,created_at,updated_at)
      SELECT ?1,?2,coalesce(?3,title),markdown,created_at,updated_at FROM documents WHERE id=?4 AND thought_id=?5",
      params![fresh,target,title,id,source])?;
    db.execute(
        "UPDATE layout_panels SET document_id=?1 WHERE document_id=?2",
        [&fresh, id],
    )?;
    db.execute(
        "DELETE FROM documents WHERE id=?1 AND thought_id=?2",
        [id, source],
    )?;
    Ok(fresh)
}

pub fn convert(
    db: &mut Connection,
    workspace: &str,
    source: &str,
    document: Option<&str>,
    target: Option<&str>,
    title: &str,
    stamp: &str,
) -> Result<WorkspaceState> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let plan = prepare(&tx, workspace, source, document)?;
    if plan.stamp != stamp {
        return Err(missing());
    }
    let destination;
    if let Some(id) = document {
        let name = title.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(AppError::new("title", "Enter a thought title on one line."));
        }
        destination = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO thoughts(id,workspace_id,title) VALUES(?1,?2,?3)",
            params![destination, workspace, name],
        )?;
        tx.execute(
            "INSERT INTO thought_layouts(thought_id) VALUES(?1)",
            [&destination],
        )?;
        // Repair the owner's primary panel before redirecting references.
        let primary:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM layout_panels WHERE thought_id=?1 AND slot=0 AND document_id=?2)",[source,id],|r|r.get(0))?;
        let last = plan.documents.len() == 1;
        if primary {
            crate::layout_service::remove_primary(&tx, source, id, true)?;
        } else if last {
            tx.execute(
                "INSERT INTO documents(id,thought_id,title) VALUES(?1,?2,'Notes.md')",
                params![Uuid::new_v4().to_string(), source],
            )?;
        }
        let fresh = transfer(&tx, source, &destination, id, None)?;
        tx.execute(
            "INSERT INTO layout_panels(thought_id,slot,document_id) VALUES(?1,0,?2)",
            [&destination, &fresh],
        )?;
    } else {
        destination = target
            .ok_or_else(|| AppError::new("target", "Choose a destination thought."))?
            .to_string();
        if destination == source {
            return Err(AppError::new("target", "Choose another thought."));
        }
        details(&tx, workspace, &destination)?;
        let single = plan.documents.len() == 1;
        for (id, _, _) in &plan.documents {
            let name = single.then(|| format!("{}.md", plan.title));
            transfer(&tx, source, &destination, id, name.as_deref())?;
        }
        if plan.metadata {
            let metadata = details(&tx, workspace, source)?;
            let content=format!("# Converted thought: {}\n\nThe original thought was converted into documents. Its former status, flags, reminder and relationships are recorded below; they are no longer active.\n\n```json\n{}\n```\n",plan.title,metadata);
            tx.execute(
                "INSERT INTO documents(id,thought_id,title,markdown) VALUES(?1,?2,?3,?4)",
                params![
                    Uuid::new_v4().to_string(),
                    destination,
                    format!("{} - thought details.md", plan.title),
                    content
                ],
            )?;
        }
        tx.execute(
            "DELETE FROM thoughts WHERE id=?1 AND workspace_id=?2",
            [source, workspace],
        )?;
    }
    editor_service::navigate(tx, workspace, Some(&destination))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demotion_keeps_multiple_files_and_duplicate_names_separate() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = crate::repository::open(dir.path()).unwrap();
        let w = crate::workspace_service::load(&mut db).unwrap().active_id;
        let a = editor_service::create(&mut db, &w, "Source")
            .unwrap()
            .editor
            .unwrap();
        let b = editor_service::create(&mut db, &w, "Destination")
            .unwrap()
            .editor
            .unwrap();
        db.execute(
            "UPDATE documents SET markdown='first exact body' WHERE thought_id=?1",
            [&a.thought_id],
        )
        .unwrap();
        db.execute("INSERT INTO documents(id,thought_id,title,markdown) VALUES(?1,?2,'Notes.md','second exact body')",params![Uuid::new_v4().to_string(),a.thought_id]).unwrap();
        let plan = prepare(&db, &w, &a.thought_id, None).unwrap();
        convert(
            &mut db,
            &w,
            &a.thought_id,
            None,
            Some(&b.thought_id),
            "",
            &plan.stamp,
        )
        .unwrap();
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM documents WHERE thought_id=?1 AND title='Notes.md'",
                [&b.thought_id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            3
        );
        assert_eq!(db.query_row("SELECT count(*) FROM documents WHERE markdown IN ('first exact body','second exact body')",[],|r|r.get::<_,i64>(0)).unwrap(),2);
        assert_eq!(
            db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
    }
    use crate::{
        layout_service::{self, PanelChange},
        repository, workspace_service,
    };
    #[test]
    fn conversions_preserve_markdown_references_metadata_and_stale_guards() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = repository::open(dir.path()).unwrap();
        let w = workspace_service::load(&mut db).unwrap().active_id;
        let source = editor_service::create(&mut db, &w, "Original")
            .unwrap()
            .editor
            .unwrap();
        let a = &source.thought_id;
        let old = &source.panels[0].document_id;
        db.execute(
            "UPDATE documents SET markdown=?1,revision=revision+1 WHERE id=?2",
            ["# Exact\r\n\nKeep **everything**.\n", old],
        )
        .unwrap();
        let destination = editor_service::create(&mut db, &w, "Destination")
            .unwrap()
            .editor
            .unwrap();
        let b = &destination.thought_id;
        db.execute(
            "INSERT INTO layout_panels(thought_id,slot,document_id) VALUES(?1,1,?2)",
            [b, old],
        )
        .unwrap();
        let plan = prepare(&db, &w, a, Some(old)).unwrap();
        let promoted = convert(&mut db, &w, a, Some(old), None, "Promoted", &plan.stamp)
            .unwrap()
            .editor
            .unwrap();
        assert_eq!(
            promoted.panels[0].markdown,
            "# Exact\r\n\nKeep **everything**.\n"
        );
        assert_ne!(promoted.panels[0].document_id, *old);
        let reference: String = db
            .query_row(
                "SELECT document_id FROM layout_panels WHERE thought_id=?1 AND slot=1",
                [b],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(reference, promoted.panels[0].document_id);
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM documents WHERE thought_id=?1",
                [a],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            db.query_row(
                "SELECT markdown FROM documents WHERE thought_id=?1",
                [a],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            ""
        );
        let p = &promoted.thought_id;
        db.execute("UPDATE thoughts SET description='Important background',status='DONE',remind_at=123456,reminder='Call' WHERE id=?1",[p]).unwrap();
        db.execute("INSERT INTO dependencies VALUES(?1,?2,?3)", [&w, p, b])
            .unwrap();
        let stale = prepare(&db, &w, p, None).unwrap();
        db.execute(
            "UPDATE documents SET revision=revision+1 WHERE thought_id=?1",
            [p],
        )
        .unwrap();
        assert!(convert(&mut db, &w, p, None, Some(b), "", &stale.stamp).is_err());
        let plan = prepare(&db, &w, p, None).unwrap();
        assert!(plan.metadata);
        assert!(convert(&mut db, &w, p, None, Some(p), "", &plan.stamp).is_err());
        let other = workspace_service::create(&mut db, "Other")
            .unwrap()
            .active_id;
        let foreign = editor_service::create(&mut db, &other, "Foreign")
            .unwrap()
            .editor
            .unwrap();
        assert!(convert(
            &mut db,
            &w,
            p,
            None,
            Some(&foreign.thought_id),
            "",
            &plan.stamp
        )
        .is_err());
        let merged = convert(&mut db, &w, p, None, Some(b), "", &plan.stamp).unwrap();
        assert_eq!(merged.editor.unwrap().thought_id, *b);
        assert_eq!(
            db.query_row("SELECT count(*) FROM thoughts WHERE id=?1", [p], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            db.query_row(
                "SELECT markdown FROM documents WHERE thought_id=?1 AND title='Promoted.md'",
                [b],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "# Exact\r\n\nKeep **everything**.\n"
        );
        let details:String=db.query_row("SELECT markdown FROM documents WHERE thought_id=?1 AND title LIKE '%thought details.md'",[b],|r|r.get(0)).unwrap();
        assert!(
            details.contains("Important background")
                && details.contains("Destination")
                && details.contains("123456")
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
    }

    #[test]
    fn dismiss_closes_every_panel_without_deleting_documents_and_reopens_safely() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = repository::open(dir.path()).unwrap();
        let w = workspace_service::load(&mut db).unwrap().active_id;
        let a = editor_service::create(&mut db, &w, "A")
            .unwrap()
            .editor
            .unwrap();
        let b = editor_service::create(&mut db, &w, "B")
            .unwrap()
            .editor
            .unwrap();
        let mut current = editor_service::open(&mut db, &w, Some(&a.thought_id))
            .unwrap()
            .editor
            .unwrap();
        db.execute(
            "INSERT INTO layout_panels(thought_id,slot,document_id) VALUES(?1,1,?2)",
            [&a.thought_id, &b.panels[0].document_id],
        )
        .unwrap();
        current = layout_service::resume(&db).unwrap().unwrap_or(current);
        for _ in 0..2 {
            let ids = current
                .panels
                .iter()
                .map(|p| p.document_id.clone())
                .collect::<Vec<_>>();
            current = layout_service::change(&mut db, &a.thought_id, &ids, 0, PanelChange::Dismiss)
                .unwrap()
                .editor
                .unwrap();
        }
        assert!(current.panels.is_empty());
        assert_eq!(
            db.query_row("SELECT count(*) FROM documents", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert!(layout_service::resume(&db)
            .unwrap()
            .unwrap()
            .panels
            .is_empty());
        editor_service::open(&mut db, &w, None).unwrap();
        let reopened = editor_service::open(&mut db, &w, Some(&a.thought_id))
            .unwrap()
            .editor
            .unwrap();
        assert_eq!(reopened.panels.len(), 1);
        assert_eq!(reopened.panels[0].owner_id, a.thought_id);
    }
}
