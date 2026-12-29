use super::*;

use crate::{editor_service, workspace_service};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as URL, Engine};
use uuid::Uuid;

fn workspace() -> (tempfile::TempDir, Connection, String) {
    let dir = tempfile::tempdir().unwrap();
    let mut db = repository::open(dir.path()).unwrap();
    let id = workspace_service::load(&mut db).unwrap().active_id;
    (dir, db, id)
}
fn id(db: &Connection, w: &str) -> String {
    db.query_row("SELECT d.id FROM documents d JOIN thoughts t ON t.id=d.thought_id WHERE t.workspace_id=?1 ORDER BY d.search_id LIMIT 1",[w],|r|r.get(0)).unwrap()
}
fn write(db: &Connection, id: &str, text: &str) {
    assert_eq!(
        db.execute(
            "UPDATE documents SET markdown=?1,revision=revision+1 WHERE id=?2",
            [text, id]
        )
        .unwrap(),
        1
    )
}

#[test]
fn conversions_round_trip_to_existing_sync_peers_and_recover_concurrent_edits() {
    for promote in [true, false] {
        let (_dir, mut db, w) = workspace();
        let a = editor_service::create(&mut db, &w, "A")
            .unwrap()
            .editor
            .unwrap();
        let b = editor_service::create(&mut db, &w, "B")
            .unwrap()
            .editor
            .unwrap();
        let old = &a.panels[0].document_id;
        write(&db, old, "Original exact text");
        let base = Notes::read(&db, &w).unwrap();
        let plan = crate::conversion_service::prepare(
            &db,
            &w,
            &a.thought_id,
            if promote { Some(old) } else { None },
        )
        .unwrap();
        crate::conversion_service::convert(
            &mut db,
            &w,
            &a.thought_id,
            if promote { Some(old) } else { None },
            if promote {
                None
            } else {
                Some(b.thought_id.as_str())
            },
            "Promoted",
            &plan.stamp,
        )
        .unwrap();
        let converted = Notes::read(&db, &w).unwrap();
        let (merged, conflicts) = Notes::merge(&base, &converted, &base).unwrap();
        assert_eq!(conflicts, 0);
        assert_eq!(merged, converted);
        let (dir2, mut peer, _) = workspace();
        peer.execute("INSERT INTO workspaces(id,name) VALUES(?1,'Peer')", [&w])
            .unwrap();
        base.apply(&peer, &w, &Notes::default()).unwrap();
        write(&peer, old, "Concurrent remote work");
        let edited = Notes::read(&peer, &w).unwrap();
        let (combined, n) = Notes::merge(&base, &converted, &edited).unwrap();
        assert!(n > 0);
        let tx = peer.transaction().unwrap();
        combined.apply(&tx, &w, &edited).unwrap();
        assert_eq!(Notes::read(&tx, &w).unwrap(), combined);
        assert_eq!(tx.query_row("SELECT count(*) FROM documents WHERE markdown IN ('Original exact text','Concurrent remote work')",[],|r|r.get::<_,i64>(0)).unwrap(),2);
        tx.commit().unwrap();
        drop(peer);
        drop(dir2);
    }
}

#[test]
fn edit_delete_recovery_and_stable_fts() {
    let (_dir, mut db, w) = workspace();
    let t = editor_service::create(&mut db, &w, "Sample")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let doc = id(&db, &w);
    let base = Notes::read(&db, &w).unwrap();
    write(&db, &doc, "Irreplaceable");
    let local = Notes::read(&db, &w).unwrap();
    for (l, r) in [(&local, &Notes::default()), (&Notes::default(), &local)] {
        let (merged, n) = Notes::merge(&base, l, r).unwrap();
        assert_eq!(n, 1);
        let tx = db.transaction().unwrap();
        merged.apply(&tx, &w, &local).unwrap();
        assert_eq!(Notes::read(&tx, &w).unwrap(), merged);
        assert_eq!(
            tx.query_row(
                "SELECT count(*) FROM documents_fts WHERE documents_fts MATCH 'Irreplaceable'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            tx.query_row("SELECT count(*) FROM thoughts WHERE id=?1", [&t], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
#[test]
fn independent_fields_and_cycle_on_merge() {
    let (_dir, mut db, w) = workspace();
    let a = editor_service::create(&mut db, &w, "Sample")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let b = editor_service::create(&mut db, &w, "B")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let base = Notes::read(&db, &w).unwrap();
    db.execute("UPDATE thoughts SET pin_position=0 WHERE id=?1", [&a])
        .unwrap();
    db.execute("INSERT INTO dependencies VALUES(?1,?2,?3)", [&w, &a, &b])
        .unwrap();
    let local = Notes::read(&db, &w).unwrap();
    db.execute(
        "UPDATE thoughts SET pin_position=NULL,colour='Crimson' WHERE id=?1",
        [&a],
    )
    .unwrap();
    db.execute("DELETE FROM dependencies", []).unwrap();
    db.execute("INSERT INTO dependencies VALUES(?1,?2,?3)", [&w, &b, &a])
        .unwrap();
    let remote = Notes::read(&db, &w).unwrap();
    let (merged, n) = Notes::merge(&base, &local, &remote).unwrap();
    assert_eq!(n, 1);
    merged.apply(&db, &w, &remote).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM thoughts WHERE colour='Crimson' AND pin_position=0",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM dependencies", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
fn fake_token(group: &str, allowed: Option<Vec<String>>) -> String {
    let enc = |v: Value| URL.encode(serde_json::to_vec(&v).unwrap());
    let issuer = "test@demo-your-brain.iam.gserviceaccount.com";
    let header = enc(json!({"alg":"none","typ":"JWT"}));
    let payload = enc(
        json!({"iss":issuer,"sub":issuer,"aud":"https://identitytoolkit.googleapis.com/google.identity.identitytoolkit.v1.IdentityToolkit","iat":now()/1000,"exp":now()/1000+3000,"uid":format!("yb-{}",Uuid::new_v4().simple()),"claims":{"yb_group":group,"yb_name":"Demo","yb_all":allowed.is_none(),"yb_spaces":allowed.unwrap_or_default()}}),
    );
    format!(
        "yb1.{}",
        enc(
            json!({"project":"demo-your-brain","apiKey":"demo-key","token":format!("{header}.{payload}.")})
        )
    )
}
struct TestPc {
    _dir: tempfile::TempDir,
    db: Connection,
    session: Session,
}
impl Drop for TestPc {
    fn drop(&mut self) {
        if let Ok(Some(d)) = Device::load(&self.db) {
            let _ = d.forget();
            let _ = secure::forget(&d);
        }
    }
}

#[test]
#[ignore = "requires local demo-your-brain emulators"]
fn emulator_encrypted_group_pairing_recovery_shared_ai_and_revocation() {
    let (dir, db, w) = workspace();
    let mut home = TestPc {
        _dir: dir,
        db,
        session: Session::default(),
    };
    home.session.emulator = true;
    execute(
        &mut home.db,
        &mut home.session,
        "createGroup",
        "",
        &json!({"name":"Private group","project":"demo-your-brain","apiKey":"demo-key"})
            .to_string(),
    )
    .unwrap();
    editor_service::create(&mut home.db, &w, "Private thought title").unwrap();
    let doc = id(&home.db, &w);
    write(&home.db, &doc, "Private exact markdown");
    home.call("publish", &w);
    let device = Device::load(&home.db).unwrap().unwrap();
    let http = client().unwrap();
    let base = format!("http://127.0.0.1:18089/v1/{}", secure::root(&device));
    let head: Value = http
        .get(format!("{base}/spaces/{w}"))
        .bearer_auth("owner")
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(head["fields"]["format"]["integerValue"], "3");
    assert!(head["fields"]["title"]["stringValue"]
        .as_str()
        .unwrap()
        .starts_with("yb3:"));
    let manifest: std::collections::BTreeMap<String, String> =
        serde_json::from_str(head["fields"]["manifest"]["stringValue"].as_str().unwrap()).unwrap();
    for block in manifest.keys() {
        let body: Value = http
            .get(format!("{base}/spaces/{w}/blocks/{block}"))
            .bearer_auth("owner")
            .send()
            .unwrap()
            .json()
            .unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(body["fields"]["body"]["bytesValue"].as_str().unwrap())
            .unwrap();
        assert!(bytes.starts_with(b"YB3\0"));
    }
    secure::write_openrouter(
        &home.db,
        &mut home.session,
        Some("synthetic-test-key-never-use"),
    )
    .unwrap();
    let ai: Value = http
        .get(format!("{base}/settings/ai"))
        .bearer_auth("owner")
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert!(!ai.to_string().contains("synthetic-test-key"));
    let invitation = home.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_string();
    let mut peer = TestPc::new(&invitation, true);
    assert_eq!(
        secure::read_openrouter(&peer.db, &mut peer.session)
            .unwrap()
            .unwrap()
            .as_deref(),
        Some("synthetic-test-key-never-use")
    );
    peer.call("join", &w);
    assert_eq!(
        Notes::read(&home.db, &w).unwrap(),
        Notes::read(&peer.db, &w).unwrap()
    );
    let (_dir, mut extra, _) = workspace();
    let mut s = Session::default();
    s.emulator = true;
    assert!(execute(&mut extra, &mut s, "connect", "", &invitation).is_err());
    // A joined peer has exactly the same invitation and credential rights.
    let onward = peer.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_string();
    let mut third = TestPc::new(&onward, true);
    third.call("join", &w);
    secure::write_openrouter(
        &peer.db,
        &mut peer.session,
        Some("replacement-synthetic-key"),
    )
    .unwrap();
    assert_eq!(
        secure::read_openrouter(&home.db, &mut home.session)
            .unwrap()
            .unwrap()
            .as_deref(),
        Some("replacement-synthetic-key")
    );
    secure::write_openrouter(&third.db, &mut third.session, None).unwrap();
    assert!(secure::read_openrouter(&home.db, &mut home.session).unwrap() == Some(None));
    let kit = peer.call("recoveryKit", "")["invitation"]
        .as_str()
        .unwrap()
        .to_string();
    let mut recovered = TestPc::new(&kit, true);
    recovered.call("join", &w);
    let mut recovered2 = TestPc::new(&kit, true);
    recovered2.call("join", &w);
    execute(
        &mut peer.db,
        &mut peer.session,
        "revokeInvitation",
        "",
        &kit,
    )
    .unwrap();
    assert!(execute(&mut extra, &mut s, "connect", "", &kit).is_err());
    let peer_id = Device::load(&peer.db).unwrap().unwrap().uid;
    let poisoned = peer.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_string();
    execute(
        &mut home.db,
        &mut home.session,
        "revokeDevice",
        "",
        &peer_id,
    )
    .unwrap();
    assert!(execute(&mut peer.db, &mut peer.session, "list", "", "").is_err());
    assert!(secure::read_openrouter(&peer.db, &mut peer.session).is_err());
    assert!(execute(&mut extra, &mut s, "connect", "", &poisoned).is_err());
    // Manifest/revision tampering is detected before content is accepted.
    let mut forged = head.clone();
    forged["fields"]["rev"]["integerValue"] = json!("123");
    http.patch(format!("{base}/spaces/{w}"))
        .bearer_auth("owner")
        .json(&json!({"fields":forged["fields"]}))
        .send()
        .unwrap()
        .error_for_status()
        .unwrap();
    assert!(execute(&mut home.db, &mut home.session, "list", "", "").is_err());
}

#[test]
#[ignore = "requires local demo-your-brain emulators"]
fn emulator_encryption_upgrade_preserves_notes_and_blocks_legacy_writers() {
    let group = format!("upgrade-{}", Uuid::new_v4().simple());
    let mut home = TestPc::new(&fake_token(&group, None), true);
    let mut old = TestPc::new(&fake_token(&group, None), true);
    let w = workspace_service::load(&mut home.db).unwrap().active_id;
    editor_service::create(&mut home.db, &w, "Before upgrade").unwrap();
    write(&home.db, &id(&home.db, &w), "Keep this exact text");
    home.call("publish", &w);
    old.call("join", &w);
    let expected = Notes::read(&home.db, &w).unwrap();
    home.call("upgradeEncryption", "");
    home.call("upgradeEncryption", ""); // resume/retry is idempotent
    let membership=home.call("members","");
    assert!(membership["members"].as_array().unwrap().iter().any(|v|v["thisDevice"]==true));
    home.sync();
    assert_eq!(Notes::read(&home.db, &w).unwrap(), expected);
    assert!(execute(&mut old.db, &mut old.session, "list", "", "").is_err());
    let d = Device::load(&old.db).unwrap().unwrap();
    let http = client().unwrap();
    let token = old.session.token(&d, &http).unwrap();
    let path = format!("{}/spaces/{w}", secure::root(&d));
    let commit=http.post(format!("http://127.0.0.1:18089/v1/projects/{}/databases/(default)/documents:commit",d.project)).bearer_auth(token)
        .json(&json!({"writes":[{"update":{"name":path,"fields":{"title":{"stringValue":"plaintext must fail"},"rev":{"integerValue":"3"},"manifest":{"stringValue":"{}"}}}}]})).send().unwrap();
    assert_eq!(commit.status().as_u16(), 403);
    let invite = home.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_string();
    let mut joined = TestPc::new(&invite, true);
    joined.call("join", &w);
    assert_eq!(Notes::read(&joined.db, &w).unwrap(), expected);
}

#[test]
#[ignore = "requires local demo-your-brain emulators"]
fn emulator_encryption_resume_deleted_workspaces_and_wrong_keys() {
    let group=format!("resume-{}",Uuid::new_v4().simple());
    let mut home=TestPc::new(&fake_token(&group,None),true);
    let w=workspace_service::create(&mut home.db,"Archived secret").unwrap().active_id;
    editor_service::create(&mut home.db,&w,"Keep archived content").unwrap();
    home.call("publish",&w);
    execute(&mut home.db,&mut home.session,"delete",&w,"Archived secret").unwrap();
    home.call("run",&w);
    let d=Device::load(&home.db).unwrap().unwrap(); let http=client().unwrap();
    let bearer=home.session.token(&d,&http).unwrap();
    let secret=secure::prepare_key(&d).unwrap();
    // Simulate a process stopping just after the durable encryption checkpoint.
    home.session.commit(&http,&d.project,&bearer,json!([{"update":{"name":secure::root(&d),"fields":{"format":{"integerValue":"3"},"check":{"stringValue":secure::check(&d,&secret).unwrap()}}},"currentDocument":{"exists":false}}])).unwrap();
    assert!(!status(&home.db).unwrap()["encrypted"].as_bool().unwrap());
    home.call("upgradeEncryption","");
    assert!(status(&home.db).unwrap()["encrypted"].as_bool().unwrap());
    let list=home.call("list","");
    let deleted=list["available"].as_array().unwrap().iter().find(|v|v["id"]==w).unwrap();
    assert_eq!(deleted["name"],"Archived secret"); assert!(deleted["deletedAt"].is_i64());
    execute(&mut home.db,&mut home.session,"recover",&w,&deleted["rev"].as_i64().unwrap().to_string()).unwrap();
    let token=home.call("invite","")["invitation"].as_str().unwrap().to_string();
    let mut peer=TestPc::new(&token,true);peer.call("join",&w);
    assert_eq!(peer.db.query_row("SELECT count(*) FROM thoughts WHERE workspace_id=?1 AND title='Keep archived content'",[&w],|r|r.get::<_,i64>(0)).unwrap(),1);
    // Losing/replacing a local secret must fail closed, never upload plaintext.
    let mut vault=d.clone();vault.uid=format!("{}-group-key",d.uid);
    vault.store(&crypto::Secret::generate().encode()).unwrap();
    assert!(execute(&mut home.db,&mut home.session,"list","","").is_err());
    vault.store(&secret.encode()).unwrap();home.call("list","");
}
impl TestPc {
    fn new(token: &str, emulator: bool) -> Self {
        let (dir, db, _) = workspace();
        let mut session = Session::default();
        session.emulator = emulator;
        let mut pc = Self {
            _dir: dir,
            db,
            session,
        };
        execute(&mut pc.db, &mut pc.session, "connect", "", token).unwrap();
        pc
    }
    fn call(&mut self, action: &str, w: &str) -> Value {
        let mut state = execute(&mut self.db, &mut self.session, action, w, "").unwrap();
        if matches!(action, "publish" | "all" | "run") {
            pump(&mut self.db, &mut self.session, true, "", || {}).unwrap();
            state = status(&self.db).unwrap();
        }
        for ws in state["workspaces"].as_array().unwrap() {
            assert!(ws["issue"].is_null(), "{}", ws["issue"]);
        }
        state
    }
    fn sync(&mut self) {
        self.call("all", "");
        self.call("apply", "");
        self.call("all", "");
    }
}
fn exercise(tokens: &[String], emulator: bool) {
    let mut pcs: Vec<_> = tokens
        .iter()
        .map(|token| TestPc::new(token, emulator))
        .collect();
    let (home, others) = pcs.split_first_mut().unwrap();
    let w = workspace_service::load(&mut home.db).unwrap().active_id;
    editor_service::create(&mut home.db, &w, "Shared fixture").unwrap();
    let doc = id(&home.db, &w);
    write(&home.db, &doc, "Initial");
    home.call("publish", &w);
    for pc in others.iter_mut() {
        let list = pc.call("list", "");
        assert!(list["available"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == w));
        pc.call("join", &w);
        assert_eq!(id(&pc.db, &w), doc);
    }
    home.session = Session::default();
    home.session.emulator = emulator;
    home.call("list", "");
    for (n, pc) in others.iter_mut().enumerate() {
        write(&pc.db, &doc, &format!("Offline edit {n}"));
        editor_service::create(&mut pc.db, &w, &format!("New node {n}")).unwrap();
    }
    home.db
        .execute(
            "UPDATE thoughts SET status='ON_HOLD' WHERE workspace_id=?1",
            [&w],
        )
        .unwrap();
    write(&home.db, &doc, "Home edit");
    home.sync();
    for pc in others.iter_mut() {
        pc.sync()
    }
    for pc in others.iter_mut() {
        pc.sync()
    }
    home.sync();
    let expected = Notes::read(&home.db, &w).unwrap();
    for pc in others.iter_mut() {
        assert_eq!(Notes::read(&pc.db, &w).unwrap(), expected)
    }
    assert_eq!(
        home.db
            .query_row(
                "SELECT count(*) FROM documents WHERE markdown<>''",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        tokens.len() as i64
    );
    others[0].call("pause", &w);
    home.db
        .execute("DELETE FROM thoughts WHERE workspace_id=?1", [&w])
        .unwrap();
    home.sync();
    others[0].sync();
    assert_eq!(Notes::read(&others[0].db, &w).unwrap(), expected);
    others[0].call("resume", &w);
    for pc in others.iter_mut() {
        pc.sync();
        assert_eq!(Notes::read(&pc.db, &w).unwrap(), Notes::default())
    }
    if emulator {
        let d = Device::load(&home.db).unwrap().unwrap();
        let mut outsider = TestPc::new(&fake_token("outside", None), true);
        assert_eq!(outsider.call("list", "")["available"], json!([]));
        let mut restricted = TestPc::new(&fake_token(&d.group, Some(vec![w.clone()])), true);
        assert_eq!(
            restricted.call("list", "")["available"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let http = client().unwrap();
        let device = Device::load(&restricted.db).unwrap().unwrap();
        let token = restricted.session.token(&device, &http).unwrap();
        let url=format!("http://127.0.0.1:18089/v1/projects/demo-your-brain/databases/(default)/documents/groups/{}/spaces",d.group);
        for path in [format!("{url}/{}", Uuid::new_v4()), url.clone()] {
            assert_eq!(
                http.get(path)
                    .bearer_auth(&token)
                    .send()
                    .unwrap()
                    .status()
                    .as_u16(),
                403
            )
        }
        assert_eq!(
            http.get(format!("{url}/{w}"))
                .send()
                .unwrap()
                .status()
                .as_u16(),
            403
        );
    }
}

#[test]
#[ignore = "requires local demo-your-brain emulators"]
fn emulator_invitations() {
    let group = format!("test-{}", Uuid::new_v4().simple());
    let mut home = TestPc::new(&fake_token(&group, None), true);
    let w = workspace_service::load(&mut home.db).unwrap().active_id;
    editor_service::create(&mut home.db, &w, "Home").unwrap();
    home.call("publish", &w);
    let token = home.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut phone = TestPc::new(&token, true);
    let http = client().unwrap();
    let identity = Device::load(&phone.db).unwrap().unwrap();
    let auth = phone.session.token(&identity, &http).unwrap();
    let root = "http://127.0.0.1:18089/v1/projects/demo-your-brain/databases/(default)/documents";
    for path in [
        format!("groups/{group}/invitations"),
        "groups/other/spaces".to_string(),
    ] {
        assert_eq!(
            http.get(format!("{root}/{path}"))
                .bearer_auth(&auth)
                .send()
                .unwrap()
                .status(),
            403
        );
    }
    let forged = format!("{root}/groups/other/devices/{}", identity.uid);
    assert_eq!(
        http.patch(forged)
            .bearer_auth(&auth)
            .json(&json!({"fields":{"code":{"stringValue":"a".repeat(64)}}}))
            .send()
            .unwrap()
            .status(),
        403
    );
    phone.session.expire();
    phone.call("join", &w);
    let next = phone.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut laptop = TestPc::new(&next, true);
    laptop.call("join", &w);
    write(&phone.db, &id(&phone.db, &w), "Updated on phone");
    phone.call("run", &w);
    laptop.sync();
    assert_eq!(
        laptop
            .db
            .query_row(
                "SELECT markdown FROM documents WHERE id=?1",
                [id(&phone.db, &w)],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "Updated on phone"
    );
    let (_tmp, mut db, _) = workspace();
    let mut session = Session::default();
    session.emulator = true;
    assert!(execute(&mut db, &mut session, "connect", "", &token).is_err());
    assert!(Device::load(&db).unwrap().is_none());
    let old = phone.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_owned();
    let data = auth::decoded(&old[4..]).unwrap();
    let code = data["code"].as_str().unwrap();
    assert!(http
        .patch(format!(
            "{root}/groups/{group}/invitations/{code}?updateMask.fieldPaths=created"
        ))
        .bearer_auth("owner")
        .json(&json!({"fields":{"created":{"timestampValue":"2001-01-01T00:00:00Z"}}}))
        .send()
        .unwrap()
        .status()
        .is_success());
    assert!(execute(&mut db, &mut session, "connect", "", &old).is_err());
    let revoked = phone.call("invite", "")["invitation"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(http
        .patch(format!("{root}/blocked/{}", identity.uid))
        .bearer_auth("owner")
        .json(&json!({"fields":{}}))
        .send()
        .unwrap()
        .status()
        .is_success());
    assert!(execute(&mut db, &mut session, "connect", "", &revoked).is_err());
    assert!(execute(&mut phone.db, &mut phone.session, "list", "", "").is_err());
    let mut limited = TestPc::new(&fake_token(&group, Some(vec![w])), true);
    assert!(execute(&mut limited.db, &mut limited.session, "invite", "", "").is_err());
}

#[test]
fn local_workspace_recovery() {
    let (_dir, mut db, w) = workspace();
    editor_service::create(&mut db, &w, "Local").unwrap();
    catalog::edit(&mut db, &w, "rename", "Drafts").unwrap();
    assert!(catalog::edit(&mut db, &w, "delete", "Old").is_err());
    catalog::edit(&mut db, &w, "delete", "Drafts").unwrap();
    assert!(workspace_service::switch(&mut db, &w).is_err());
    workspace_service::create(&mut db, "Drafts").unwrap();
    catalog::edit(&mut db, &w, "restore", "").unwrap();
    let state = workspace_service::switch(&mut db, &w).unwrap();
    assert_eq!(state.documents, 1);
    assert!(state.workspaces.iter().any(|i| i.name == "Drafts (2)"));
}

#[test]
#[ignore = "requires local demo emulators"]
fn emulator_lifecycle() {
    use rusqlite::OptionalExtension;
    let g = format!("test-{}", Uuid::new_v4().simple());
    let mut a = TestPc::new(&fake_token(&g, None), true);
    let mut b = TestPc::new(&fake_token(&g, None), true);
    let mut c = TestPc::new(&fake_token(&g, None), true);
    let w = workspace_service::load(&mut a.db).unwrap().active_id;
    editor_service::create(&mut a.db, &w, "Plan").unwrap();
    let doc = id(&a.db, &w);
    write(&a.db, &doc, "Before");
    a.call("publish", &w);
    b.call("join", &w);
    c.call("join", &w);
    catalog::edit(&mut a.db, &w, "rename", "New name").unwrap();
    a.sync();
    b.sync();
    let name = |pc: &TestPc| {
        pc.db
            .query_row(
                "SELECT coalesce(original,name),archived IS NOT NULL FROM workspaces WHERE id=?1",
                [&w],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)),
            )
            .optional()
            .unwrap()
    };
    assert_eq!(name(&b), Some(("New name".into(), false)));
    catalog::edit(&mut b.db, &w, "delete", "New name").unwrap();
    b.sync();
    a.sync();
    assert_eq!(name(&a), Some(("New name".into(), true)));
    write(&c.db, &doc, "Offline");
    c.sync();
    assert!(name(&c).unwrap().1);
    catalog::edit(&mut a.db, &w, "restore", "").unwrap();
    a.sync();
    b.sync();
    c.sync();
    c.sync();
    a.sync();
    assert!(!name(&b).unwrap().1);
    assert_eq!(
        a.db.query_row("SELECT markdown FROM documents WHERE id=?1", [&doc], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "Offline"
    );
    catalog::edit(&mut a.db, &w, "delete", "New name").unwrap();
    a.sync();
    let root=format!("http://127.0.0.1:18089/v1/projects/demo-your-brain/databases/(default)/documents/groups/{g}/spaces/{w}");
    let http = client().unwrap();
    let head = http
        .get(&root)
        .bearer_auth("owner")
        .send()
        .unwrap()
        .json::<Value>()
        .unwrap();
    assert!(head["fields"]["title"]["stringValue"]
        .as_str()
        .unwrap()
        .starts_with("New name.deleted."));
    let device = Device::load(&a.db).unwrap().unwrap();
    let token = a.session.token(&device, &http).unwrap();
    assert_eq!(
        http.delete(&root)
            .bearer_auth(&token)
            .send()
            .unwrap()
            .status(),
        403
    );
    let rev = head["fields"]["rev"]["integerValue"]
        .as_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    let cloud = Firestore::open(&device, &mut a.session, &http).unwrap();
    assert!(cloud.recover_remote(&w, rev - 1).is_err());
    // A new install can recover without a cached local copy.
    let mut fresh = TestPc::new(&fake_token(&g, None), true);
    execute(
        &mut fresh.db,
        &mut fresh.session,
        "recover",
        &w,
        &rev.to_string(),
    )
    .unwrap();
    fresh.call("join", &w);
    assert!(name(&fresh).is_some_and(|s| !s.1));
    // A stale cleanup cannot erase a workspace restored from another device.
    assert!(!http
        .delete(&root)
        .query(&[(
            "currentDocument.updateTime",
            head["updateTime"].as_str().unwrap()
        )])
        .bearer_auth(&token)
        .send()
        .unwrap()
        .status()
        .is_success());
    catalog::edit(&mut fresh.db, &w, "delete", "New name").unwrap();
    fresh.sync();
    assert!(http
        .patch(format!("{root}?updateMask.fieldPaths=deletedAt"))
        .bearer_auth("owner")
        .json(&json!({"fields":{"deletedAt":{"timestampValue":"2001-01-01T00:00:00Z"}}}))
        .send()
        .unwrap()
        .status()
        .is_success());
    let stale = http
        .get(&root)
        .bearer_auth("owner")
        .send()
        .unwrap()
        .json::<Value>()
        .unwrap();
    let mut denied = stale["fields"].clone();
    denied.as_object_mut().unwrap().remove("original");
    denied.as_object_mut().unwrap().remove("deletedAt");
    denied["title"]["stringValue"] = json!("New name");
    denied["rev"]["integerValue"] = json!((rev + 3).to_string());
    assert_eq!(
        http.patch(&root)
            .bearer_auth(&token)
            .json(&json!({"fields":denied}))
            .send()
            .unwrap()
            .status(),
        403
    );
    b.sync();
    a.sync();
    c.sync();
    assert!(name(&b).is_none() && name(&a).is_none() && name(&c).is_none());
    assert_eq!(
        http.get(&root)
            .bearer_auth("owner")
            .send()
            .unwrap()
            .status(),
        404
    );
    assert!(http
        .get(format!("{root}/blocks"))
        .bearer_auth("owner")
        .send()
        .unwrap()
        .json::<Value>()
        .unwrap()["documents"]
        .as_array()
        .is_none_or(Vec::is_empty));
}

#[test]
#[ignore = "requires the local demo-your-brain emulators"]
fn emulator_n_way() {
    let group = format!("test-{}", Uuid::new_v4().simple());
    exercise(
        &(0..3).map(|_| fake_token(&group, None)).collect::<Vec<_>>(),
        true,
    );
}

#[test]
#[ignore = "requires local demo-your-brain emulators"]
fn emulator_concurrent_writes_and_large_document() {
    let group = format!("test-{}", Uuid::new_v4().simple());
    let mut a = TestPc::new(&fake_token(&group, None), true);
    let mut b = TestPc::new(&fake_token(&group, None), true);
    let w = workspace_service::load(&mut a.db).unwrap().active_id;
    editor_service::create(&mut a.db, &w, "Source").unwrap();
    let doc = id(&a.db, &w);
    let big = (0..33000)
        .map(|_| Uuid::new_v4().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    write(&a.db, &doc, &big);
    a.call("publish", &w);
    b.call("join", &w);
    assert!(Notes::read(&a.db, &w).unwrap() == Notes::read(&b.db, &w).unwrap());
    write(&a.db, &doc, "Concurrent A");
    write(&b.db, &doc, "Concurrent B");
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for pc in [&mut a, &mut b] {
            let start = &barrier;
            scope.spawn(move || {
                start.wait();
                execute(&mut pc.db, &mut pc.session, "all", "", "").unwrap();
                pump(&mut pc.db, &mut pc.session, true, "", || {}).unwrap();
            });
        }
    });
    for pc in [&mut a, &mut b] {
        execute(&mut pc.db, &mut pc.session, "apply", "", "").unwrap();
        pc.sync();
    }
    a.sync();
    b.sync();
    assert!(Notes::read(&a.db, &w).unwrap() == Notes::read(&b.db, &w).unwrap());
    assert_eq!(
        a.db.query_row(
            "SELECT count(DISTINCT markdown) FROM documents WHERE markdown LIKE 'Concurrent %'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    let d = Device::load(&a.db).unwrap().unwrap();
    let http = client().unwrap();
    let block=format!("http://127.0.0.1:18089/v1/projects/demo-your-brain/databases/(default)/documents/blocked/{}",d.uid);
    assert!(http
        .patch(&block)
        .bearer_auth("owner")
        .json(&json!({"fields":{"disabled":{"booleanValue":true}}}))
        .send()
        .unwrap()
        .status()
        .is_success());
    assert!(execute(&mut a.db, &mut a.session, "list", "", "").is_err());
    b.call("list", "");
}

#[test]
#[ignore = "explicitly provision three dedicated device identities before running this live check"]
fn live_spark_group() {
    exercise_protected_file(false)
}

#[test]
#[ignore = "requires demo emulators and a synthetic signed token bundle"]
fn emulator_signed() {
    exercise_protected_file(true)
}

fn exercise_protected_file(emulator: bool) {
    // Only redeem the utility's protected test bundle. No admin key is read by this test.
    let powershell = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let output=std::process::Command::new(powershell).env_remove("PSModulePath").args(["-NoProfile","-NonInteractive","-Command",
       r#"$ErrorActionPreference='Stop'; $path=Join-Path $env:LOCALAPPDATA 'YourBrainAdmin\test-devices.dpapi'; $s=ConvertTo-SecureString -String ([IO.File]::ReadAllText($path)); [Console]::OutputEncoding=[Text.Encoding]::UTF8; [Console]::Write([Net.NetworkCredential]::new('', $s).Password)"#]).output().unwrap();
    assert!(
        output.status.success(),
        "Protected test bundle missing or unavailable."
    );
    let bundle: Value = serde_json::from_slice(&output.stdout).expect("Unreadable test bundle");
    if emulator {
        assert!(bundle["project"] == "demo-your-brain");
    }
    let group = bundle["group"].as_str().unwrap();
    assert!(group.starts_with("test-") && group.len() == 37);
    let tokens: Vec<String> = bundle["devices"]
        .as_array()
        .unwrap()
        .iter()
        .take(3)
        .map(|device| {
            let token = device["pairing"].as_str().unwrap();
            let inner = auth::decoded(token.strip_prefix("yb1.").unwrap()).unwrap();
            assert!(inner["project"] == bundle["project"]);
            let claims =
                auth::decoded(inner["token"].as_str().unwrap().split('.').nth(1).unwrap()).unwrap();
            assert!(
                claims["claims"]["yb_group"] == group
                    && claims["exp"].as_i64().unwrap() > now() / 1000
            );
            token.to_string()
        })
        .collect();
    assert_eq!(tokens.len(), 3);
    exercise(&tokens, emulator);
}

#[test]
fn upgrade_linked_12_workspace_preserves_queued_differences() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = repository::legacy_sync_fixture(dir.path());
    let w = workspace_service::load(&mut db).unwrap().active_id;
    editor_service::create(&mut db, &w, "Upgrade").unwrap();
    let doc = id(&db, &w);
    // The 1.2 compressed payload, as saved prior to the new journal.
    let raw = pack(&Notes::read(&db, &w).unwrap()).unwrap();
    db.execute(
        "INSERT INTO cloud_device VALUES(1,'test','k','g','uid','local','null')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO cloud_links(workspace,project,group_id,rev,base) VALUES(?1,'test','g',4,?2)",
        params![w, raw],
    )
    .unwrap();
    write(&db, &doc, "Unsent from version 1.2");
    let before = Notes::read(&db, &w).unwrap();
    drop(db);
    let mut db = repository::open(dir.path()).unwrap();
    let t = now();
    recover(&mut db, t).unwrap();
    assert_eq!(next_wake(&db, t).unwrap(), Some(t));
    assert_eq!(status(&db).unwrap()["workspaces"][0]["changes"], 1);
    assert_eq!(Notes::read(&db, &w).unwrap(), before);
    assert!(std::fs::read_dir(dir.path()).unwrap().any(|f| f
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with("before-schema-6-")));
}

#[test]
#[ignore = "requires local demo-your-brain emulators"]
fn emulator_counted_deadlines_and_late_join() {
    let group = format!("test-{}", Uuid::new_v4().simple());
    let mut pc = TestPc::new(&fake_token(&group, None), true);
    let w = workspace_service::load(&mut pc.db).unwrap().active_id;
    editor_service::create(&mut pc.db, &w, "Counts").unwrap();
    let doc = id(&pc.db, &w);
    pc.call("publish", &w);
    let t: i64 = pc
        .db
        .query_row("SELECT last_attempt FROM cloud_links", [], |r| r.get(0))
        .unwrap();
    let run = |pc: &mut TestPc, at: i64, opened: &str, online: bool| {
        firestore::REQUESTS.with(|v| v.set(0));
        schedule::pump_at(&mut pc.db, &mut pc.session, online, opened, || {}, || at).unwrap();
        firestore::REQUESTS.with(|v| v.get())
    };
    assert_eq!(run(&mut pc, t + 540_000, &w, true), 0);
    assert_eq!(run(&mut pc, t + 600_000, &w, true), 1);
    assert_eq!(run(&mut pc, t + 86_400_000, "", true), 0);
    assert_eq!(run(&mut pc, t + 86_400_000, "another", true), 0);
    let first = t + 86_400_001;
    write(&pc.db, &doc, "first");
    pc.db
        .execute("UPDATE cloud_links SET first_pending=?1", [first])
        .unwrap();
    write(&pc.db, &doc, "second");
    assert_eq!(run(&mut pc, first + 599_999, &w, true), 0);
    assert_eq!(run(&mut pc, first + 600_000, "", false), 0);
    assert_eq!(run(&mut pc, first + 10_800_000, "", true), 2);
    assert_eq!(run(&mut pc, first + 10_800_001, &w, true), 0);
    execute(&mut pc.db, &mut pc.session, "run", &w, "").unwrap();
    assert_eq!(run(&mut pc, first + 10_800_002, "", true), 1);
    let mut late = TestPc::new(&fake_token(&group, None), true);
    late.call("join", &w);
    assert_eq!(
        Notes::read(&pc.db, &w).unwrap(),
        Notes::read(&late.db, &w).unwrap()
    );
}

#[test]
fn status_round_trip_and_three_way_merge() {
    let (_dir, mut db, w) = workspace();
    let id = editor_service::create(&mut db, &w, "An idea")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let read = || Notes::read(&db, &w).unwrap();
    let base = read();
    for (status, value) in [
        ("IDEA", json!("IDEA")),
        ("IN_PROGRESS", json!(false)),
        ("DONE", json!(true)),
        ("ON_HOLD", json!("ON_HOLD")),
    ] {
        db.execute("UPDATE thoughts SET status=?1 WHERE id=?2", [status, &id])
            .unwrap();
        let notes = read();
        assert_eq!(
            serde_json::to_value(&notes).unwrap()["thoughts"][&id]["done"],
            value
        );
        assert_eq!(unpack(&pack(&notes).unwrap()).unwrap(), notes);
    }
    let local = read();
    db.execute(
        "UPDATE thoughts SET status='IDEA',title='Renamed' WHERE id=?1",
        [&id],
    )
    .unwrap();
    let remote = read();
    let (combined, copies) = Notes::merge(&base, &local, &remote).unwrap();
    assert_eq!(copies, 0);
    combined.apply(&db, &w, &remote).unwrap();
    assert_eq!(read(), combined);
    let status: String = db
        .query_row(
            "SELECT status FROM thoughts WHERE title='Renamed'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "ON_HOLD");
    let mut unknown = serde_json::to_value(&combined).unwrap();
    unknown["thoughts"][&id]["done"] = json!("FUTURE");
    assert!(serde_json::from_value::<Notes>(unknown).is_err());
}
