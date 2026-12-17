//! Phone queries operate on the same workspace and journal as the desktop.
use crate::domain::{AppError, Result, ThoughtStatus};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use uuid::Uuid;

fn invalid() -> AppError {
    AppError::new(
        "mobile",
        "This note has changed or is unavailable. Keep your draft and reopen the note.",
    )
}
pub fn perform(db: &mut Connection, action: &str, w: &str, input: &str) -> Result<Value> {
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND archived IS NULL)",
        [w],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(invalid());
    }
    match action {
        "browse"=>{
            let opts:Value=serde_json::from_str(input).map_err(|_|invalid())?;
            let query=opts["query"].as_str().unwrap_or_default().trim();
            let offset=opts["offset"].as_i64().unwrap_or(0).max(0);
            let mut q=db.prepare("SELECT t.title,d.title,substr(d.markdown,1,140),t.status,d.id,t.pin_position IS NOT NULL
                FROM thoughts t JOIN documents d ON d.thought_id=t.id WHERE t.workspace_id=?1
                AND (?2='' OR instr(lower(t.title),lower(?2)) OR instr(lower(d.title),lower(?2)) OR instr(lower(d.markdown),lower(?2)))
                ORDER BY t.pin_position IS NULL,t.pin_position,t.updated_at DESC,t.id,d.search_id LIMIT 41 OFFSET ?3")?;
            let mut rows=q.query_map(params![w,query,offset],|r|Ok(json!({
                "thought":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"summary":r.get::<_,String>(2)?,
                "status":r.get::<_,ThoughtStatus>(3)?.label(),"id":r.get::<_,String>(4)?,"pinned":r.get::<_,bool>(5)?
            })))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let more=rows.len()>40;
            rows.truncate(40);
            Ok(json!({"rows":rows,"more":more}))
        }
        "read"=>Ok(db.query_row("SELECT t.title,d.title,d.markdown,d.revision,t.status FROM thoughts t JOIN documents d ON d.thought_id=t.id WHERE t.workspace_id=?1 AND d.id=?2",
            [w,input],|r|Ok(json!({"thought":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"text":r.get::<_,String>(2)?,"revision":r.get::<_,i64>(3)?,"status":r.get::<_,ThoughtStatus>(4)?.label()})))
            .optional()?.ok_or_else(invalid)?),
        "save"=>{
            let data:Value=serde_json::from_str(input).map_err(|_|invalid())?;
            let doc=data["id"].as_str().ok_or_else(invalid)?;
            let version=data["revision"].as_i64().ok_or_else(invalid)?;
            let text=data["text"].as_str().ok_or_else(invalid)?;
            let tx=db.transaction()?;
            if tx.execute("UPDATE documents SET markdown=?1,revision=revision+1,updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER)
                WHERE id=?2 AND revision=?3 AND thought_id IN (SELECT id FROM thoughts WHERE workspace_id=?4)",params![text,doc,version,w])?!=1{return Err(invalid())}
            tx.execute("UPDATE thoughts SET updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER) WHERE id=(SELECT thought_id FROM documents WHERE id=?1)",[doc])?;
            tx.commit()?;
            Ok(json!({"id":doc}))
        }
        "capture"=>{
            let title=input.lines().find(|s|!s.trim().is_empty()).ok_or_else(invalid)?.split_whitespace().collect::<Vec<_>>().join(" ");
            let thought=Uuid::new_v4().to_string();
            let document=Uuid::new_v4().to_string();
            let tx=db.transaction()?;
            tx.execute("INSERT INTO thoughts(id,workspace_id,title) VALUES(?1,?2,?3)",params![thought,w,title.chars().take(80).collect::<String>()])?;
            tx.execute("INSERT INTO documents(id,thought_id,title,markdown) VALUES(?1,?2,'Notes.md',?3)",params![document,thought,input])?;
            tx.execute("INSERT INTO thought_layouts(thought_id) VALUES(?1)",[&thought])?;
            tx.execute("INSERT INTO layout_panels(thought_id,slot,document_id) VALUES(?1,0,?2)",params![thought,document])?;
            tx.commit()?;
            Ok(json!({"id":document}))
        }
        _=>Err(invalid())
    }
}
#[test]
fn local_capture_search_read_edit_and_stale_guard() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = crate::repository::open(dir.path()).unwrap();
    let w = crate::workspace_service::load(&mut db).unwrap().active_id;
    let doc = perform(&mut db, "capture", &w, "Hello\n# Offline").unwrap();
    let id = doc["id"].as_str().unwrap();
    assert_eq!(
        perform(&mut db, "browse", &w, r#"{"query":"OFFLINE"}"#).unwrap()["rows"][0]["id"],
        id
    );
    let note = perform(&mut db, "read", &w, id).unwrap();
    let change = json!({"id":id,"revision":note["revision"],"text":"Changed"}).to_string();
    assert!(perform(&mut db, "save", "other", &change).is_err());
    perform(&mut db, "save", &w, &change).unwrap();
    assert!(perform(&mut db, "save", &w, &change).is_err());
    assert_eq!(perform(&mut db, "read", &w, id).unwrap()["text"], "Changed");
}
