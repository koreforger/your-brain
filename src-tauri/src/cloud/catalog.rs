use super::*;
use crate::repository;
use rusqlite::OptionalExtension;
pub const KEEP: i64 = 30 * 86_400_000;

fn unique(db: &Connection, w: &str, base: &str) -> Result<String> {
    let mut title = base.to_string();
    for n in 2.. {
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id<>?1 AND name=?2)",
            [w, &title],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(title);
        }
        title = format!("{base} ({n})");
    }
    unreachable!()
}

fn move_off(db: &Connection, w: &str) -> Result<()> {
    if db.query_row("SELECT workspace_id FROM session", [], |r| {
        r.get::<_, String>(0)
    })? == w
    {
        let other = db
            .query_row(
                "SELECT id FROM workspaces WHERE id<>?1 AND archived IS NULL ORDER BY name LIMIT 1",
                [w],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let id = match other {
            Some(id) => id,
            None => repository::insert_workspace(db, &unique(db, "", "New workspace")?)?,
        };
        repository::activate(db, &id)?;
    }
    Ok(())
}
fn hide(db: &Connection, w: &str, title: &str, at: i64, rev: Option<i64>) -> Result<()> {
    let name = unique(db, w, &format!("{title}.deleted.{at}"))?;
    db.execute(
        "UPDATE workspaces SET name=?2,original=?3,archived=?4,deleted_rev=?5 WHERE id=?1",
        params![w, name, title, at, rev],
    )?;
    move_off(db, w)
}
fn reveal(db: &Connection, w: &str, title: &str) -> Result<()> {
    db.execute(
        "UPDATE workspaces SET name=?2,archived=NULL,original=NULL WHERE id=?1",
        params![w, unique(db, w, title)?],
    )?;
    Ok(())
}

pub(super) fn edit(db: &mut Connection, w: &str, action: &str, input: &str) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (name,archived,original,linked,busy,paused,operation):(String,Option<i64>,Option<String>,bool,bool,bool,Option<String>)=
        tx.query_row("SELECT w.name,w.archived,w.original,c.workspace IS NOT NULL,c.lease IS NOT NULL OR c.incoming IS NOT NULL OR w.remote IS NOT NULL,coalesce(c.paused,0)<>0,w.pending FROM workspaces w LEFT JOIN cloud_links c ON c.workspace=w.id WHERE w.id=?1",[w],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).optional()?.ok_or_else(||bad("This workspace is no longer available."))?;
    if linked {
        let d = Device::load(&tx)?.ok_or_else(|| bad("Reconnect this device first."))?;
        if paused || !super::linked(&tx, &d, false)?.iter().any(|id| id == w) {
            return Err(bad(
                "Resume this workspace’s connection before changing it on all devices.",
            ));
        }
        if busy {
            return Err(bad(
                "Updates are arriving. Close this window and try again in a moment.",
            ));
        }
    }
    let mut pending = action;
    match action {
        "rename" if archived.is_none() => {
            let title = input.trim();
            if title.is_empty() || title.chars().count() > 80 || title.chars().any(char::is_control)
            {
                return Err(bad("Enter a name of 1 to 80 characters."));
            }
            if unique(&tx, w, title)? != title {
                return Err(bad("A workspace already has this name."));
            }
            if operation.as_deref() == Some("restore") {
                return Err(bad("Wait for this workspace to finish restoring."));
            }
            tx.execute("UPDATE workspaces SET name=?2 WHERE id=?1", [w, title])?;
        }
        "delete" if archived.is_none() && name == input => {
            // A downloaded workspace may have a local suffix to avoid a collision.
            // Preserve its original shared title unless this device just renamed it.
            let observed: Option<String> =
                tx.query_row("SELECT observed FROM workspaces WHERE id=?1", [w], |r| {
                    r.get(0)
                })?;
            let title = if operation.as_deref() == Some("rename") {
                &name
            } else {
                observed.as_ref().unwrap_or(&name)
            };
            hide(&tx, w, title, now(), None)?;
        }
        "restore" if archived.is_some() => {
            if archived.unwrap() + KEEP <= now() && operation.as_deref() != Some("delete") {
                return Err(bad("The 30-day recovery period has ended."));
            }
            reveal(&tx, w, &original.ok_or_else(invalid)?)?;
            if operation.as_deref() == Some("delete") {
                pending = "rename"
            }
        }
        _ => {
            return Err(bad(
                "Workspace changed. Reopen the workspace list and try again.",
            ))
        }
    }
    if linked {
        tx.execute("UPDATE workspaces SET pending=?2 WHERE id=?1", [w, pending])?;
        tx.execute("UPDATE cloud_links SET manual=1,blocked=0,issue=NULL,retry_after=NULL WHERE workspace=?1",[w])?;
    }
    tx.commit()?;
    Ok(())
}

// A catalog read may happen during typing. Only stage it here. The hosts
// flush editors before applying a change that could switch workspaces.
pub(super) fn stage(db: &Connection, d: &Device, cloud: &Firestore, rows: &[Value]) -> Result<()> {
    // A different device may already have cleaned up the head. Absence alone
    // is never evidence of deletion. Require its immutable retirement record.
    for w in linked(db, d, false)? {
        if rows.iter().any(|item| item["id"] == w) {
            continue;
        }
        let published:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM cloud_links WHERE workspace=?1 AND rev>0 AND lease IS NULL)",[&w],|r|r.get(0))?;
        if published && cloud.retired(&w)? {
            db.execute("UPDATE workspaces SET remote=?2,pending=NULL WHERE id=?1 AND EXISTS(SELECT 1 FROM cloud_links WHERE workspace=?1 AND project=?3 AND group_id=?4 AND paused=0 AND lease IS NULL)",
                params![w,json!({"gone":true,"id":w}).to_string(),d.project,d.group])?;
        }
    }
    for item in rows {
        let id = item["id"].as_str().ok_or_else(invalid)?;
        let rev = item["rev"].as_i64().ok_or_else(invalid)?;
        let title = item["name"].as_str().ok_or_else(invalid)?;
        let archived = item["deletedAt"].as_i64();
        db.execute("UPDATE workspaces SET remote=?2 WHERE id=?1 AND pending IS NULL AND catalog_rev<=?3
          AND (observed IS NOT ?4 OR archived IS NOT ?5 OR ?6)
          AND EXISTS(SELECT 1 FROM cloud_links WHERE workspace=?1 AND project=?7 AND group_id=?8 AND paused=0 AND lease IS NULL AND rev<=?3)",
          params![id,item.to_string(),rev,title,archived,item["gone"]==true,d.project,d.group])?;
    }
    Ok(())
}
pub(super) fn apply(db: &Connection, w: &str) -> Result<bool> {
    let raw: Option<String> =
        db.query_row("SELECT remote FROM workspaces WHERE id=?1", [w], |r| {
            r.get(0)
        })?;
    let Some(raw) = raw else { return Ok(false) };
    let item: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
    if item["gone"] == true {
        move_off(db, w)?;
        db.execute("DELETE FROM cloud_links WHERE workspace=?1", [w])?;
        db.execute("DELETE FROM workspaces WHERE id=?1", [w])?;
        return Ok(true);
    }
    let title = item["name"].as_str().ok_or_else(invalid)?;
    let rev = item["rev"].as_i64().ok_or_else(invalid)?;
    if let Some(at) = item["deletedAt"].as_i64() {
        hide(db, w, title, at, Some(rev))?;
    } else {
        let was_deleted: bool = db.query_row(
            "SELECT archived IS NOT NULL FROM workspaces WHERE id=?1",
            [w],
            |r| r.get(0),
        )?;
        reveal(db, w, title)?;
        if was_deleted {
            db.execute("UPDATE cloud_links SET manual=1 WHERE workspace=?1", [w])?;
        }
    }
    db.execute(
        "UPDATE workspaces SET observed=?2,catalog_rev=?3,remote=NULL WHERE id=?1",
        params![w, title, rev],
    )?;
    Ok(true)
}
pub(super) fn expire_local(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM workspaces WHERE archived<=?1 AND NOT EXISTS (SELECT 1 FROM cloud_links WHERE workspace=workspaces.id)",[now()-KEEP])?;
    Ok(())
}
