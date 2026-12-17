use super::*;
pub const WINDOW: i64 = 600_000;
#[derive(Default, Debug)]
pub(super) struct State {
    first: Option<i64>,
    last: Option<i64>,
    retry: Option<i64>,
    manual: bool,
    blocked: bool,
    lease: Option<i64>,
    incoming: bool,
    follow: Option<i64>,
    initial: bool,
    uncertain: bool,
}
impl State {
    pub(super) fn read(db: &Connection, w: &str) -> Result<Self> {
        Ok(db.query_row("SELECT CASE WHEN pending IS NOT NULL THEN 0 WHEN archived IS NULL THEN first_pending END,last_attempt,retry_after,manual,blocked OR paused<>0,lease_until,incoming IS NOT NULL OR remote IS NOT NULL,continuation,rev=0,outgoing IS NOT NULL FROM cloud_links JOIN workspaces ON workspace=id WHERE workspace=?1",[w],|r|Ok(Self{
            first:r.get(0)?,last:r.get(1)?,retry:r.get(2)?,manual:r.get(3)?,blocked:r.get(4)?,lease:r.get(5)?,incoming:r.get(6)?,follow:r.get(7)?,initial:r.get(8)?,uncertain:r.get(9)?
        }))?)
    }
    pub(super) fn deadline(&self, now: i64, opened: bool) -> Option<i64> {
        if self.blocked || self.incoming {
            return None;
        }
        if let Some(until) = self.lease.filter(|t| *t > now) {
            return Some(until);
        }
        if self.manual || self.follow.is_some_and(|v| v >= now) {
            return Some(now);
        }
        let gate = self
            .last
            .map(|v| v.saturating_add(WINDOW))
            .unwrap_or(0)
            .max(self.retry.unwrap_or(0));
        if self.initial || self.uncertain {
            return Some(gate);
        }
        if let Some(first) = self.first {
            return Some(gate.max(first.saturating_add(WINDOW)));
        }
        (opened && gate <= now).then_some(now)
    }
}
pub(super) fn baseline(data: &[u8]) -> Result<Notes> {
    if data.is_empty() {
        return Err(bad(
            "Missing sync baseline. Restore a backup or reconnect a clean copy.",
        ));
    }
    let n = unpack(data)?;
    n.check()?;
    Ok(n)
}
pub(super) fn rebuild(
    db: &Connection,
    w: &str,
    local: &Notes,
    base: &Notes,
    first: i64,
) -> Result<()> {
    let delta = local.diff(base);
    db.execute("DELETE FROM sync_changes WHERE workspace=?1", [w])?;
    db.execute("UPDATE cloud_links SET rebuild=0,generation=generation+1,first_pending=?2 WHERE workspace=?1",params![w,(!delta.is_empty()).then_some(first)])?;
    let mut stmt=db.prepare("INSERT INTO sync_changes SELECT workspace,?2,generation,?3,?4 FROM cloud_links WHERE workspace=?1")?;
    for (key, deleted) in delta {
        stmt.execute(params![w, key, first, deleted])?;
    }
    Ok(())
}
fn repair(db: &mut Connection, w: &str, t: i64) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let raw: Vec<u8> = tx.query_row(
        "SELECT base FROM cloud_links WHERE workspace=?1",
        [w],
        |r| r.get(0),
    )?;
    rebuild(&tx, w, &Notes::read(&tx, w)?, &baseline(&raw)?, t - WINDOW)?;
    tx.commit()?;
    Ok(())
}
/// Called once per process before dispatch. A work item that reached Firestore
/// but lost its receipt is still identifiable from the saved digest.
pub fn recover(db: &mut Connection, t: i64) -> Result<()> {
    // Local-only workspaces have no cloud sync. Reclaim expired local trash on open.
    catalog::expire_local(db)?;
    db.execute("UPDATE cloud_links SET first_pending=min(first_pending,?1),
        last_attempt=min(last_attempt,?1), retry_after=CASE WHEN last_attempt>?1 THEN ?1+600000 ELSE retry_after END,
        lease=NULL,lease_until=NULL,continuation=NULL,started_gen=NULL,after_start=NULL",[t])?;
    let links = db
        .prepare("SELECT workspace FROM cloud_links WHERE rebuild=1")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for w in links {
        if let Err(e) = repair(db, &w, t) {
            db.execute(
                "UPDATE cloud_links SET blocked=1,issue=?2 WHERE workspace=?1",
                params![w, e.message],
            )?;
        }
    }
    Ok(())
}
struct Attempt {
    pending: Option<String>,
    deleted_rev: Option<i64>,
    name: String,
    rev: i64,
    base: Notes,
    local: Notes,
    lease: String,
    previous: Option<(i64, String)>,
    follow: bool,
    dirty: bool,
}
fn claim(db: &mut Connection, w: &str, t: i64, opened: bool) -> Result<Option<Attempt>> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let s = State::read(&tx, w)?;
    if !s.deadline(t, opened).is_some_and(|v| v <= t) {
        return Ok(None);
    }
    let (name,rev,raw,sent,hash):(String,i64,Vec<u8>,Option<i64>,Option<String>)=tx.query_row(
        "SELECT coalesce(original,name),rev,base,sent_rev,outgoing_hash FROM cloud_links JOIN workspaces ON workspace=id WHERE workspace=?1",[w],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    let base = baseline(&raw)?;
    let local = if s.first.is_some() || rev == 0 || s.uncertain {
        Notes::read(&tx, w)?
    } else {
        base.clone()
    };
    let (pending, deleted_rev): (Option<String>, Option<i64>) = tx.query_row(
        "SELECT pending,deleted_rev FROM workspaces WHERE id=?1",
        [w],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let dirty = rev == 0 || local != base || pending.is_some();
    if !dirty && !s.uncertain && !s.manual && s.first.is_some() {
        rebuild(&tx, w, &local, &base, t)?;
        tx.execute(
            "UPDATE cloud_links SET continuation=NULL WHERE workspace=?1",
            [w],
        )?;
        tx.commit()?;
        return Ok(None);
    }
    let lease = uuid::Uuid::new_v4().to_string();
    let follow = s.follow.is_some_and(|v| v >= t) && !s.manual;
    tx.execute("UPDATE cloud_links SET lease=?2,lease_until=?3+180000,started_gen=generation,after_start=NULL,
        last_attempt=CASE WHEN ?4 THEN last_attempt ELSE ?3 END,manual=0,continuation=NULL,issue=NULL WHERE workspace=?1",params![w,lease,t,follow])?;
    tx.commit()?;
    Ok(Some(Attempt {
        pending,
        deleted_rev,
        name,
        rev,
        base,
        local,
        lease,
        previous: sent.zip(hash),
        follow,
        dirty,
    }))
}
fn record(db: &Connection, w: &str, a: &Attempt, hash: &str) -> Result<()> {
    if db.execute("UPDATE cloud_links SET outgoing=?3,outgoing_hash=?4,sent_rev=rev+1,capture_gen=started_gen,after_capture=after_start
        WHERE workspace=?1 AND lease=?2 AND paused=0 AND blocked=0",params![w,a.lease,pack(&a.local)?,hash])?!=1 {
        return Err(AppError::new("cancel","Sync paused."))
    }
    Ok(())
}
fn complete(db: &mut Connection, w: &str, a: &Attempt, result: Outcome, t: i64) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let held: bool = tx.query_row(
        "SELECT lease IS ?2 AND paused=0 FROM cloud_links WHERE workspace=?1",
        params![w, a.lease],
        |r| r.get(0),
    )?;
    if !held {
        return Ok(());
    }
    match result {
        Outcome::Archived(item) => {
            tx.execute("UPDATE workspaces SET remote=CASE WHEN ?3 OR archived IS NULL OR archived IS NOT ?4 OR pending IS NOT NULL THEN ?2 END,pending=NULL WHERE id=?1",params![w,item.to_string(),item["gone"]==true,item["deletedAt"].as_i64()])?;
            tx.execute(
                "UPDATE cloud_links SET checked=?2 WHERE workspace=?1",
                params![w, t],
            )?;
        }
        Outcome::Incoming(n, rev) => {
            tx.execute("UPDATE cloud_links SET incoming=?2,incoming_rev=?3,continuation=?4 WHERE workspace=?1",params![w,pack(&n)?,rev,(a.dirty && !a.follow).then_some(t+60_000)])?;
        }
        Outcome::Current => {
            tx.execute("DELETE FROM sync_changes WHERE workspace=?1 AND generation<=(SELECT started_gen FROM cloud_links WHERE workspace=?1)",[w])?;
            tx.execute(
                "UPDATE cloud_links SET first_pending=after_start,checked=?2 WHERE workspace=?1",
                params![w, t],
            )?;
        }
        Outcome::Recovered(rev) | Outcome::Acknowledged(rev) => {
            tx.execute("UPDATE workspaces SET pending=NULL,observed=CASE WHEN pending='rename' OR ?3=0 THEN coalesce(original,name) ELSE observed END,catalog_rev=?2,deleted_rev=CASE WHEN pending='delete' THEN ?2 END WHERE id=?1",params![w,rev,a.rev])?;
            tx.execute("DELETE FROM sync_changes WHERE workspace=?1 AND generation<=(SELECT capture_gen FROM cloud_links WHERE workspace=?1)",[w])?;
            if tx.execute("UPDATE cloud_links SET rev=?2,base=outgoing,first_pending=after_capture,checked=?3 WHERE workspace=?1 AND sent_rev=?2 AND outgoing IS NOT NULL",params![w,rev,t])?!=1{return Err(invalid())}
        }
    }
    tx.execute("UPDATE cloud_links SET failures=0,retry_after=NULL,lease=NULL,lease_until=NULL,started_gen=NULL,after_start=NULL,
        outgoing=NULL,outgoing_hash=NULL,sent_rev=NULL,capture_gen=NULL,after_capture=NULL,issue=NULL WHERE workspace=?1",[w])?;
    tx.commit()?;
    Ok(())
}
fn fail(db: &Connection, w: &str, lease: Option<&str>, e: AppError, t: i64) -> Result<()> {
    let transient = matches!(e.code, "network" | "database" | "quota");
    let count: i64 = db.query_row(
        "SELECT failures FROM cloud_links WHERE workspace=?1",
        [w],
        |r| r.get(0),
    )?;
    let jitter = (uuid::Uuid::new_v4().as_u128() % 20_000) as i64 + 1;
    let mins = if e.code == "quota" {
        60
    } else {
        [10, 20, 40, 60][count.clamp(0, 3) as usize]
    };
    let retry = t.saturating_add((mins * 60_000 + jitter).max(e.retry_ms.unwrap_or(0)));
    db.execute("UPDATE cloud_links SET lease=NULL,lease_until=NULL,started_gen=NULL,after_start=NULL,failures=failures+1,
        retry_after=?3,issue=?4,blocked=?5,continuation=NULL,manual=0 WHERE workspace=?1 AND lease IS ?2 AND paused=0",
        params![w,lease,transient.then_some(retry),e.message,!transient])?;
    Ok(())
}
/// No SQLite transaction spans a network request. The host owns wake-ups.
pub fn pump(
    db: &mut Connection,
    session: &mut Session,
    online: bool,
    opened: &str,
    signal: impl Fn(),
) -> Result<()> {
    pump_at(db, session, online, opened, signal, now)
}
pub(super) fn pump_at(
    db: &mut Connection,
    session: &mut Session,
    online: bool,
    opened: &str,
    signal: impl Fn(),
    clock: impl Fn() -> i64,
) -> Result<()> {
    if !online {
        return Ok(());
    }
    let Some(d) = Device::load(db)? else {
        return Ok(());
    };
    let mut ran = false;
    for w in linked(db, &d, false)? {
        let t = clock();
        if !State::read(db, &w)?
            .deadline(t, w == opened)
            .is_some_and(|v| v <= t)
        {
            continue;
        }
        let a = match claim(db, &w, t, w == opened) {
            Ok(Some(a)) => a,
            Ok(None) => continue,
            Err(e) => {
                fail(db, &w, None, e, t)?;
                continue;
            }
        };
        signal();
        let send = |session: &mut Session| -> Result<Outcome> {
            let http = client_for(db, session)?;
            let guard = || -> Result<()> {
                let held:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM cloud_links WHERE workspace=?1 AND lease=?2 AND paused=0)",params![w,a.lease],|r|r.get(0))?;
                if held {
                    Ok(())
                } else {
                    Err(AppError::new("cancel", "Sync paused."))
                }
            };
            guard()?;
            let mut cloud = Firestore::open(&d, session, &http)?;
            cloud.guard = Some(&guard);
            cloud.sync(
                &w,
                &a.name,
                a.rev,
                &a.base,
                &a.local,
                a.pending.as_deref(),
                a.deleted_rev,
                a.previous.as_ref().map(|(r, h)| (*r, h.as_str())),
                |hash| record(db, &w, &a, hash),
            )
        };
        let mut outcome = send(session);
        if matches!(&outcome,Err(e) if e.code=="expired") {
            session.expire();
            outcome = send(session);
        }
        if let Err(err) = outcome.and_then(|result| complete(db, &w, &a, result, clock())) {
            fail(db, &w, Some(&a.lease), err, clock())?;
        } else {
            ran = true;
        }
        signal();
    }
    if ran {
        catalog::expire_local(db)?;
        let http = client_for(db, session)?;
        let cloud = Firestore::open(&d, session, &http)?;
        let rows = cloud.list()?;
        catalog::stage(db, &d, &cloud, &rows)?;
        signal();
    }
    Ok(())
}
pub fn next_wake(db: &Connection, t: i64) -> Result<Option<i64>> {
    let Some(d) = Device::load(db)? else {
        return Ok(None);
    };
    let mut next: Option<i64> = None;
    for w in linked(db, &d, false)? {
        if let Some(at) = State::read(db, &w)?.deadline(t, false) {
            next = Some(next.map_or(at, |n| n.min(at)))
        }
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: i64 = 2_000_000_000_000;
    fn fixture() -> (tempfile::TempDir, Connection, String, String) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = repository::open(dir.path()).unwrap();
        let w = crate::workspace_service::load(&mut db).unwrap().active_id;
        crate::editor_service::create(&mut db, &w, "Schedule fixture").unwrap();
        let id = db
            .query_row("SELECT id FROM documents", [], |r| r.get(0))
            .unwrap();
        let base = pack(&Notes::read(&db, &w).unwrap()).unwrap();
        db.execute(
            "INSERT INTO cloud_device VALUES(1,'demo','k','g','id','phone','null')",
            [],
        )
        .unwrap();
        db.execute("INSERT INTO cloud_links(workspace,project,group_id,rev,base,last_attempt) VALUES(?1,'demo','g',1,?2,?3)",params![w,base,START]).unwrap();
        (dir, db, w, id)
    }
    fn edit(db: &Connection, id: &str, text: &str) {
        db.execute(
            "UPDATE documents SET markdown=?1,revision=revision+1 WHERE id=?2",
            [text, id],
        )
        .unwrap();
    }
    #[test]
    fn day_without_polling_and_foreground_gate() {
        let (_dir, mut db, w, _) = fixture();
        for minute in 0..=1440 {
            assert_eq!(next_wake(&db, START + minute * 60_000).unwrap(), None);
        }
        assert!(claim(&mut db, &w, START + 540_000, true).unwrap().is_none());
        let a = claim(&mut db, &w, START + WINDOW, true).unwrap().unwrap();
        assert!(claim(&mut db, &w, START + WINDOW, true).unwrap().is_none());
        complete(&mut db, &w, &a, Outcome::Current, START + WINDOW).unwrap();
        assert_eq!(next_wake(&db, START + 2 * WINDOW).unwrap(), None);
    }
    #[test]
    fn edits_journal_transactionally_fixed_deadline_and_undo() {
        let (_dir, mut db, w, id) = fixture();
        {
            let tx = db.transaction().unwrap();
            edit(&tx, &id, "rollback");
        }
        assert_eq!(next_wake(&db, START).unwrap(), None);
        db.execute("UPDATE thoughts SET last_opened_at=1", [])
            .unwrap();
        assert_eq!(next_wake(&db, START).unwrap(), None);
        edit(&db, &id, "first");
        db.execute("UPDATE cloud_links SET first_pending=?1", [START])
            .unwrap();
        edit(&db, &id, "nine minutes later");
        assert_eq!(status(&db).unwrap()["workspaces"][0]["changes"], 1);
        assert_eq!(
            next_wake(&db, START + 540_000).unwrap(),
            Some(START + WINDOW)
        );
        assert!(claim(&mut db, &w, START + WINDOW - 1, true)
            .unwrap()
            .is_none());
        edit(&db, &id, "");
        assert!(claim(&mut db, &w, START + WINDOW, false).unwrap().is_none());
        assert_eq!(next_wake(&db, START + WINDOW).unwrap(), None);
        db.execute("DELETE FROM thoughts", []).unwrap();
        assert!(
            claim(&mut db, &w, START + WINDOW, false)
                .unwrap()
                .unwrap()
                .dirty
        );
    }
    #[test]
    fn offline_manual_survives_restart_and_cancels() {
        let (dir, mut db, w, id) = fixture();
        let mut s = Session::default();
        execute(&mut db, &mut s, "run", &w, "").unwrap();
        pump(&mut db, &mut s, false, &w, || panic!("went online")).unwrap();
        drop(db);
        let mut db = repository::open(dir.path()).unwrap();
        recover(&mut db, START).unwrap();
        assert_eq!(next_wake(&db, START).unwrap(), Some(START));
        execute(&mut db, &mut s, "cancel", &w, "").unwrap();
        assert_eq!(next_wake(&db, START).unwrap(), None);
        edit(&db, &id, "saved");
        execute(&mut db, &mut s, "run", &w, "").unwrap();
        let a = claim(&mut db, &w, START + 1, false).unwrap().unwrap();
        execute(&mut db, &mut s, "pause", &w, "").unwrap();
        assert!(record(&db, &w, &a, "test").is_err());
        assert_eq!(next_wake(&db, START + WINDOW).unwrap(), None);
    }
    #[test]
    fn lost_receipt_restart_and_newer_edit_survive() {
        let (dir, mut db, w, id) = fixture();
        edit(&db, &id, "first");
        let a = claim(&mut db, &w, START + WINDOW, false).unwrap().unwrap();
        edit(&db, &id, "second");
        record(&db, &w, &a, "digest").unwrap();
        let after: i64 = db
            .query_row("SELECT after_capture FROM cloud_links", [], |r| r.get(0))
            .unwrap();
        drop(db);
        let mut db = repository::open(dir.path()).unwrap();
        let t = START + 2 * WINDOW;
        recover(&mut db, t).unwrap();
        let retry = claim(&mut db, &w, t, false).unwrap().unwrap();
        assert_eq!(retry.previous, Some((2, "digest".into())));
        complete(&mut db, &w, &retry, Outcome::Recovered(2), t).unwrap();
        assert_eq!(State::read(&db, &w).unwrap().first, Some(after));
        let raw: Vec<u8> = db
            .query_row("SELECT base FROM cloud_links", [], |r| r.get(0))
            .unwrap();
        assert_eq!(baseline(&raw).unwrap(), a.local);
        assert_eq!(Notes::read(&db, &w).unwrap(), retry.local);
        assert_ne!(retry.local, a.local);
        assert_eq!(status(&db).unwrap()["workspaces"][0]["changes"], 1);
    }
    #[test]
    fn old_unsent_edit_backoff_quota_and_block() {
        let (_dir, mut db, w, id) = fixture();
        edit(&db, &id, "offline");
        db.execute(
            "UPDATE cloud_links SET first_pending=NULL,last_attempt=NULL,rebuild=1",
            [],
        )
        .unwrap();
        recover(&mut db, START).unwrap();
        assert_eq!(next_wake(&db, START).unwrap(), Some(START));
        let a = claim(&mut db, &w, START, false).unwrap().unwrap();
        fail(
            &db,
            &w,
            Some(&a.lease),
            AppError::new("network", "offline"),
            START,
        )
        .unwrap();
        let t = next_wake(&db, START).unwrap().unwrap();
        assert!((START + WINDOW + 1..=START + WINDOW + 20_000).contains(&t));
        let mut quota = AppError::new("quota", "quota");
        quota.retry_ms = Some(7_200_000);
        fail(&db, &w, None, quota, t).unwrap();
        assert_eq!(next_wake(&db, t).unwrap(), Some(t + 7_200_000));
        fail(&db, &w, None, bad("revoked"), t).unwrap();
        assert_eq!(next_wake(&db, t + 8_000_000).unwrap(), None);
        assert_eq!(status(&db).unwrap()["workspaces"][0]["changes"], 1);
    }
    #[test]
    fn conflict_replay_is_stable_and_resolution_checks_versions() {
        let (_dir, mut db, w, id) = fixture();
        let base = Notes::read(&db, &w).unwrap();
        edit(&db, &id, "other");
        let remote = Notes::read(&db, &w).unwrap();
        edit(&db, &id, "ours");
        let ours = Notes::read(&db, &w).unwrap();
        let (merged, copies) = Notes::reconcile(&base, &ours, &remote).unwrap();
        assert_eq!(
            (merged.clone(), copies.clone()),
            Notes::reconcile(&base, &ours, &remote).unwrap()
        );
        db.execute(
            "UPDATE cloud_links SET incoming=?1,incoming_rev=2",
            [pack(&remote).unwrap()],
        )
        .unwrap();
        let mut s = Session::default();
        execute(&mut db, &mut s, "apply", "", "").unwrap();
        assert_eq!(Notes::read(&db, &w).unwrap(), merged);
        let copy = &copies[0].0;
        let result = execute(
            &mut db,
            &mut s,
            "compare",
            &w,
            &json!({"id":copy}).to_string(),
        )
        .unwrap();
        assert_eq!(result["detail"]["text"], "ours");
        assert_eq!(result["detail"]["original"], "other");
        edit(&db, &id, "new revision");
        assert!(execute(
            &mut db,
            &mut s,
            "original",
            &w,
            &result["detail"].to_string()
        )
        .is_err());
        let current = execute(
            &mut db,
            &mut s,
            "compare",
            &w,
            &json!({"id":copy}).to_string(),
        )
        .unwrap();
        execute(&mut db, &mut s, "copy", &w, &current["detail"].to_string()).unwrap();
        assert_eq!(Notes::read(&db, &w).unwrap(), ours);
    }
}
