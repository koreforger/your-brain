mod auth;
mod catalog;
mod crypto;
#[cfg(windows)]
pub mod proxy;
mod schedule;
pub mod secure;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "android")]
pub(crate) use auth::Device;
#[cfg(not(target_os = "android"))]
use auth::Device;
pub use auth::Session;
pub use schedule::{next_wake, pump, recover};
mod firestore;
mod notes;
#[cfg(test)]
mod tests;
use crate::domain::{AppError, Result};
#[cfg(test)]
use crate::repository;

use firestore::{pack, unpack, Firestore, Outcome};
use notes::Notes;
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn bad(s: &str) -> AppError {
    AppError::new("sync", s)
}
fn invalid() -> AppError {
    bad("Unexpected or incomplete sync data. Local notes have been retained.")
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn linked(db: &Connection, d: &Device, all: bool) -> Result<Vec<String>> {
    let mut q = db.prepare(
        "SELECT workspace FROM cloud_links WHERE project=?1 AND group_id=?2 AND (?3 OR paused=0)",
    )?;
    let items = q
        .query_map(params![d.project, d.group, all], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(items.into_iter().filter(|id| d.allows(id)).collect())
}
pub fn status(db: &Connection) -> Result<Value> {
    let device = Device::load(db)?;
    let mut list = vec![];
    let mut q=db.prepare("SELECT w.id,coalesce(w.original,w.name),c.project,c.group_id,c.paused,c.rev,c.checked,c.issue,c.incoming IS NOT NULL OR w.remote IS NOT NULL,c.conflicts,(SELECT count(*) FROM sync_changes WHERE workspace=w.id),c.manual,c.blocked,c.lease IS NOT NULL,w.archived,w.pending,(SELECT count(*) FROM thoughts WHERE workspace_id=w.id),(SELECT count(*) FROM documents d JOIN thoughts t ON d.thought_id=t.id WHERE t.workspace_id=w.id)
        FROM workspaces w LEFT JOIN cloud_links c ON c.workspace=w.id ORDER BY w.name")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let project: Option<String> = row.get(2)?;
        let group: Option<String> = row.get(3)?;
        let ours = device.as_ref().is_some_and(|d| {
            project.as_ref() == Some(&d.project)
                && group.as_ref() == Some(&d.group)
                && d.allows(&id)
        });
        let changes = if ours { row.get::<_, i64>(10)? } else { 0 };
        let due = if ours {
            schedule::State::read(db, &id)?.deadline(now(), false)
        } else {
            None
        };
        let mut reviews = vec![];
        if ours {
            let mut stmt=db.prepare("SELECT c.document,d.title FROM sync_conflicts c JOIN documents d ON d.id=c.document WHERE c.workspace=?1")?;
            for v in stmt.query_map([&id], |r| {
                Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?}))
            })? {
                reviews.push(v?)
            }
        }
        list.push(json!({"id":id,"name":row.get::<_,String>(1)?,"linked":ours,"foreign":!ours&&project.is_some(),"detached":row.get::<_,Option<i64>>(4)?==Some(2),
            "deletedAt":row.get::<_,Option<i64>>(14)?,"pending":row.get::<_,Option<String>>(15)?,"thoughts":row.get::<_,i64>(16)?,"documents":row.get::<_,i64>(17)?,
            "paused":row.get::<_,Option<bool>>(4)?.unwrap_or_default(),"rev":row.get::<_,Option<i64>>(5)?,
            "checked":row.get::<_,Option<i64>>(6)?,"issue":row.get::<_,Option<String>>(7)?,
            "incoming":row.get::<_,bool>(8)?,"conflicts":row.get::<_,Option<i64>>(9)?.unwrap_or_default(),"changes":changes,"reviews":reviews,"due":due,"manual":row.get::<_,Option<bool>>(11)?.unwrap_or_default(),"blocked":row.get::<_,Option<bool>>(12)?.unwrap_or_default(),"running":row.get::<_,Option<bool>>(13)?.unwrap_or_default()}));
    }
    let encrypted = device.as_ref().is_some_and(secure::ready);
    let group_name = device.as_ref().map(secure::group_name);
    Ok(json!({"device":device,"encrypted":encrypted,"groupName":group_name,"workspaces":list}))
}
fn apply_pending(db: &mut Connection, d: &Device) -> Result<Vec<String>> {
    let mut changed = vec![];
    for w in linked(db, d, false)? {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if catalog::apply(&tx, &w)? {
            changed.push(w.clone());
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND archived IS NULL)",
                [&w],
                |r| r.get::<_, bool>(0),
            )? {
                tx.commit()?;
                continue;
            }
        }
        let (ready,first):(bool,Option<i64>)=tx.query_row("SELECT incoming IS NOT NULL AND paused=0 AND blocked=0,first_pending FROM cloud_links WHERE workspace=?1",[&w],|r|Ok((r.get(0)?,r.get(1)?)))?;
        if !ready {
            tx.commit()?;
            continue;
        }
        let apply = || -> Result<bool> {
            let (prev, data): (Vec<u8>, Vec<u8>) = tx.query_row(
                "SELECT base,incoming FROM cloud_links WHERE workspace=?1",
                [&w],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let remote = schedule::baseline(&data)?;
            let local = Notes::read(&tx, &w)?;
            let (merged, copies) = Notes::reconcile(&schedule::baseline(&prev)?, &local, &remote)?;
            tx.execute("UPDATE cloud_links SET applying=1 WHERE workspace=?1", [&w])?;
            merged.apply(&tx, &w, &local)?;
            for (copy, original) in &copies {
                tx.execute(
                    "INSERT OR IGNORE INTO sync_conflicts VALUES(?1,?2,?3)",
                    params![w, copy, original],
                )?;
            }
            schedule::rebuild(&tx, &w, &merged, &remote, first.unwrap_or_else(now))?;
            tx.execute("UPDATE workspaces SET pending=NULL,deleted_rev=NULL WHERE id=?1 AND pending='restore'",[&w])?;
            tx.execute("UPDATE cloud_links SET applying=0,base=incoming,rev=incoming_rev,incoming=NULL,incoming_rev=NULL,
                manual=manual OR EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND pending IS NOT NULL),
                continuation=CASE WHEN first_pending IS NOT NULL THEN continuation END,
                checked=?2,issue=NULL,conflicts=conflicts+?3 WHERE workspace=?1",params![w,now(),copies.len() as i64])?;
            Ok(merged != local)
        };
        match apply() {
            Ok(updated) => {
                tx.commit()?;
                if updated {
                    changed.push(w)
                }
            }
            Err(e) => {
                tx.rollback()?;
                db.execute(
                    "UPDATE cloud_links SET issue=?2,blocked=1 WHERE workspace=?1",
                    params![w, e.message],
                )?;
            }
        }
    }
    Ok(changed)
}
fn review(db: &mut Connection, w: &str, action: &str, input: &str) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let request: Value = serde_json::from_str(input).map_err(|_| invalid())?;
    let id = request["id"].as_str().ok_or_else(invalid)?;
    let detail=tx.query_row("SELECT d.title,d.markdown,d.revision,o.title,o.markdown,o.revision,o.id,d.thought_id
        FROM sync_conflicts c JOIN documents d ON c.document=d.id LEFT JOIN documents o ON o.id=c.original AND d.thought_id=o.thought_id
        WHERE c.workspace=?1 AND c.document=?2",params![w,id],|r|Ok(json!({"id":id,"title":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?,"revision":r.get::<_,i64>(2)?,
        "originalTitle":r.get::<_,Option<String>>(3)?,"original":r.get::<_,Option<String>>(4)?,"originalRevision":r.get::<_,Option<i64>>(5)?,"originalId":r.get::<_,Option<String>>(6)?,"thought":r.get::<_,String>(7)?})))?;
    if action == "compare" {
        return Ok(detail);
    }
    if request["revision"] != detail["revision"]
        || request["originalRevision"] != detail["originalRevision"]
    {
        return Err(bad("This document changed. Compare the versions again."));
    }
    if action != "both" {
        let original = detail["originalId"].as_str().ok_or_else(invalid)?;
        if action == "copy" {
            tx.execute(
                "UPDATE documents SET markdown=?2,revision=revision+1,updated_at=?3 WHERE id=?1",
                params![original, detail["text"].as_str(), now()],
            )?;
        }
        let thought = detail["thought"].as_str().ok_or_else(invalid)?;
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM layout_panels WHERE thought_id=?1 AND slot=0 AND document_id=?2)",[thought,id],|r|r.get::<_,bool>(0))?{
            crate::layout_service::remove_primary(&tx,thought,id,true)?;
        }
        tx.execute("DELETE FROM documents WHERE id=?1", [id])?;
    }
    tx.execute("DELETE FROM sync_conflicts WHERE document=?1", [id])?;
    tx.execute(
        "UPDATE cloud_links SET conflicts=max(0,conflicts-1) WHERE workspace=?1",
        [w],
    )?;
    tx.commit()?;
    Ok(Value::Null)
}
fn import(db: &mut Connection, cloud: &Firestore, d: &Device, w: &str) -> Result<()> {
    let (title, notes, rev) = cloud.join(w)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1)",
        [w],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(bad(
            "That workspace already exists on this computer. Resume its link instead.",
        ));
    }
    let mut name = title.clone();
    let mut i = 1;
    while tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspaces WHERE name=?1)",
        [&name],
        |r| r.get::<_, bool>(0),
    )? {
        name = format!("{title} ({i})");
        i += 1;
    }
    tx.execute("INSERT INTO workspaces(id,name) VALUES(?1,?2)", [w, &name])?;
    tx.execute(
        "UPDATE workspaces SET observed=?2,catalog_rev=?3 WHERE id=?1",
        params![w, title, rev],
    )?;
    notes.apply(&tx, w, &Notes::default())?;
    tx.execute("INSERT INTO cloud_links(workspace,project,group_id,rev,base,checked,last_attempt) VALUES(?1,?2,?3,?4,?5,?6,?6)",params![w,d.project,d.group,rev,pack(&notes)?,now()])?;
    tx.commit()?;
    Ok(())
}
fn client_builder() -> reqwest::blocking::ClientBuilder {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
}
#[cfg(test)]
fn client() -> Result<reqwest::blocking::Client> {
    client_builder().no_proxy().build().map_err(auth::network)
}
fn client_for(_db: &Connection, _session: &Session) -> Result<reqwest::blocking::Client> {
    #[cfg(test)]
    if _session.emulator {
        return client();
    }
    #[cfg(windows)]
    {
        let folder = _db
            .path()
            .and_then(|p| std::path::Path::new(p).parent())
            .ok_or_else(|| bad("Cannot locate the sync settings on this PC."))?;
        proxy::read(folder)?.client()
    }
    #[cfg(not(windows))]
    client_builder().build().map_err(auth::network)
}
pub fn execute(
    db: &mut Connection,
    session: &mut Session,
    action: &str,
    id: &str,
    input: &str,
) -> Result<Value> {
    let mut changed = vec![];
    let mut available = None;
    let mut detail = Value::Null;
    let mut invitation = None;
    match action {
        "status" => {}
        "rename" | "delete" | "restore" => {
            catalog::edit(db, id, action, input)?;
            changed.push(id.to_string());
        }
        "connect" => session.pair(db, &client_for(db, session)?, input)?,
        "createGroup" => secure::create(db, session, &client_for(db, session)?, input)?,
        "disconnect" => {
            if let Some(device) = Device::load(db)? {
                device.forget()?;
                secure::forget(&device)?;
            }
            let tx = db.transaction()?;
            tx.execute("UPDATE cloud_links SET paused=1,manual=0,lease=NULL,lease_until=NULL,continuation=NULL WHERE paused=0", [])?;
            tx.execute("DELETE FROM cloud_device", [])?;
            tx.commit()?;
            *session = Session::default();
        }
        _ => {
            let device = Device::load(db)?.ok_or_else(|| bad("Connect this computer first."))?;
            if !id.is_empty() && (!notes::valid_id(id) || !device.allows(id)) {
                return Err(bad("Workspace unavailable on this device."));
            }
            match action {
                "detachForeign" => {
                    let tx = db.transaction()?;
                    let removed=tx.execute("DELETE FROM cloud_links WHERE workspace=?1 AND (project<>?2 OR group_id<>?3)",params![id,device.project,device.group])?;
                    if removed != 1 {
                        return Err(bad("This workspace has no link to another group."));
                    }
                    tx.execute("UPDATE workspaces SET pending=NULL,deleted_rev=NULL,observed=NULL,remote=NULL,catalog_rev=0 WHERE id=?1 AND archived IS NULL",[id])?;
                    tx.commit()?;
                }
                "upgradeEncryption" => {
                    Firestore::upgrade(&device, session, &client_for(db, session)?)?;
                    // Ciphertext migration is a revision update. Existing baselines
                    // still merge normally when the next sync downloads it.
                    db.execute("UPDATE cloud_links SET blocked=0,issue=NULL,manual=1 WHERE project=?1 AND group_id=?2 AND paused=0",params![device.project,device.group])?;
                }
                "recoveryKit" => {
                    invitation = Some(secure::invite(
                        session,
                        &device,
                        &client_for(db, session)?,
                        true,
                    )?)
                }
                "members" => detail = secure::members(session, &device, &client_for(db, session)?)?,
                "revokeDevice" => {
                    secure::revoke(session, &device, &client_for(db, session)?, input)?
                }
                "revokeInvitation" => {
                    secure::revoke_invitation(session, &device, &client_for(db, session)?, input)?
                }
                "groupAiStatus" => {
                    detail = json!({"hasKey":secure::openrouter(db)?.flatten().is_some()})
                }
                "saveGroupAi" => {
                    if input.len() > 2560
                        || input.chars().any(|c| c.is_whitespace() || c.is_control())
                    {
                        return Err(bad("Enter a valid OpenRouter key without spaces."));
                    }
                    secure::save_openrouter(db, if input.is_empty() { None } else { Some(input) })?;
                }
                "invite" => invitation = Some(session.invite(&device, &client_for(db, session)?)?),
                "compare" | "original" | "copy" | "both" => {
                    if !linked(db, &device, true)?.contains(&id.to_string()) {
                        return Err(invalid());
                    }
                    detail = review(db, id, action, input)?;
                    if matches!(action, "original" | "copy") {
                        changed.push(id.to_string())
                    }
                }
                "apply" => changed = apply_pending(db, &device)?,
                "pause" | "resume" | "acknowledge" | "unlink" => {
                    if !linked(db, &device, true)?.iter().any(|w| w == id) {
                        return Err(invalid());
                    }
                    if action == "unlink" {
                        db.execute("UPDATE cloud_links SET paused=2,manual=0,lease=NULL,lease_until=NULL,continuation=NULL,incoming=NULL,incoming_rev=NULL,issue=NULL WHERE workspace=?1", [id])?;
                    } else if action == "acknowledge" {
                        db.execute(
                            "UPDATE cloud_links SET conflicts=0 WHERE workspace=?1",
                            [id],
                        )?;
                    } else {
                        db.execute(
                            "UPDATE cloud_links SET paused=?1,manual=0,lease=NULL,lease_until=NULL,continuation=NULL,blocked=0,issue=NULL WHERE workspace=?2",
                            params![action == "pause", id],
                        )?;
                    }
                }
                "list" | "join" | "recover" => {
                    let http = client_for(db, session)?;
                    let cloud = Firestore::open(&device, session, &http)?;
                    if action == "recover" {
                        cloud.recover_remote(id, input.parse().map_err(|_| invalid())?)?;
                        available = Some(
                            cloud
                                .list()?
                                .into_iter()
                                .filter(|r| r["gone"] != true)
                                .collect::<Vec<_>>(),
                        );
                    } else if action == "join" {
                        import(db, &cloud, &device, id)?;
                        changed.push(id.to_string());
                    } else {
                        let rows = cloud.list()?;
                        catalog::expire_local(db)?;
                        catalog::stage(db, &device, &cloud, &rows)?;
                        available = Some(
                            rows.into_iter()
                                .filter(|r| r["gone"] != true)
                                .collect::<Vec<_>>(),
                        );
                    }
                }
                "publish" | "run" | "all" | "cancel" => {
                    if action == "publish" {
                        if !db.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND archived IS NULL)",[id],|r|r.get::<_,bool>(0))?{return Err(bad("Workspace unavailable."))}
                        if device.spaces.is_some() || id.is_empty() {
                            return Err(bad(
                                "A workspace-limited device cannot publish new workspaces.",
                            ));
                        }
                        // Save the baseline before sending. An interrupted first publish can
                        // be recognised on retry without assuming another workspace is ours.
                        let tx = db.transaction()?;
                        let local = Notes::read(&tx, id)?;
                        tx.execute("INSERT INTO cloud_links(workspace,project,group_id,base,manual) VALUES(?1,?2,?3,?4,1)",params![id,device.project,device.group,pack(&local)?])?;
                        tx.commit()?;
                    }
                    if action != "all" && id.is_empty() {
                        return Err(invalid());
                    }
                    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
                    for w in linked(&tx, &device, false)? {
                        if action == "publish" || (action != "all" && w != id) {
                            continue;
                        }
                        if action == "cancel" {
                            tx.execute("UPDATE cloud_links SET manual=0,paused=CASE WHEN rev=0 AND sent_rev IS NULL THEN 1 ELSE paused END WHERE workspace=?1", [w])?;
                        } else {
                            tx.execute("UPDATE cloud_links SET manual=(lease IS NULL OR generation>started_gen),blocked=0,issue=NULL WHERE workspace=?1",[w])?;
                        }
                    }
                    tx.commit()?;
                }
                _ => return Err(invalid()),
            }
        }
    }
    let mut data = status(db)?;
    data["detail"] = detail;
    if action == "members" {
        data["members"] = data["detail"].take();
    }
    data["invitation"] = json!(invitation);
    data["recovery"] = json!(action == "recoveryKit");
    data["changed"] = json!(changed);
    data["available"] = json!(available);
    Ok(data)
}
