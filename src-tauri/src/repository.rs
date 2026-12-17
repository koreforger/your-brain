use crate::domain::{AppError, Result, Workspace, WorkspaceState};
use rusqlite::{params, Connection, TransactionBehavior};
use std::{path::Path, time::Duration};
use uuid::Uuid;

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_workspace.sql"),
    include_str!("../migrations/002_search.sql"),
    include_str!("../migrations/003_editor.sql"),
    include_str!("../migrations/004_panels.sql"),
    include_str!("../migrations/005_preferences.sql"),
    include_str!("../migrations/006_cloud.sql"),
    include_str!("../migrations/007_offline.sql"),
    include_str!("../migrations/008_status.sql"),
    include_str!("../migrations/009_workspaces.sql"),
];

pub fn open(directory: &Path) -> Result<Connection> {
    std::fs::create_dir_all(directory).map_err(|err| {
        AppError::new(
            "storage",
            format!("Cannot open the workspace folder. {err}"),
        )
    })?;
    let mut db = Connection::open(directory.join("your-brain.sqlite3"))?;
    db.busy_timeout(Duration::from_secs(3))?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > 0 && (version as usize) < MIGRATIONS.len() {
        // Capture a consistent snapshot, including committed WAL pages, before upgrading.
        let backup = directory.join(format!(
            "before-schema-{version}-{}.sqlite3",
            Uuid::new_v4()
        ));
        db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
            .map_err(|e| {
                AppError::new(
                    "storage",
                    format!("Could not back up the notes before upgrading. {e}"),
                )
            })?;
    }
    migrate_to(&mut db, MIGRATIONS)?;
    Ok(db)
}

#[cfg(test)]
pub(crate) fn legacy_sync_fixture(directory: &Path) -> Connection {
    let mut db = Connection::open(directory.join("your-brain.sqlite3")).unwrap();
    migrate_to(&mut db, &MIGRATIONS[..6]).unwrap();
    db
}

fn migrate_to(db: &mut Connection, migrations: &[&str]) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: u32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version as usize > migrations.len() {
        return Err(AppError::new(
            "newer_schema",
            "This workspace requires a newer version of Your Brain.",
        ));
    }
    for (index, sql) in migrations.iter().enumerate().skip(version as usize) {
        tx.execute_batch(sql)?;
        if index == 0 {
            let id = insert_workspace(&tx, "your-brain")?;
            tx.execute(
                "INSERT INTO session(singleton,workspace_id) VALUES(1,?1)",
                [id],
            )?;
        }
        tx.pragma_update(None, "user_version", index as u32 + 1)?;
    }
    tx.commit()?;
    Ok(())
}

#[test]
fn upgrades_v4_once_with_a_readable_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Connection::open(dir.path().join("your-brain.sqlite3")).unwrap();
    migrate_to(&mut db, &MIGRATIONS[..4]).unwrap();
    let id = insert_workspace(&db, "Prior notes").unwrap();
    drop(db);
    drop(open(dir.path()).unwrap());
    let db = open(dir.path()).unwrap();
    let copies: Vec<_> = dir
        .path()
        .read_dir()
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("before-schema-4-")
        })
        .collect();
    assert_eq!(copies.len(), 1);
    let old = Connection::open(copies[0].path()).unwrap();
    assert_eq!(
        old.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        4
    );
    for connection in [&old, &db] {
        assert_eq!(
            connection
                .query_row("SELECT name FROM workspaces WHERE id=?1", [&id], |r| r
                    .get::<_, String>(
                    0
                ))
                .unwrap(),
            "Prior notes"
        );
    }
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM thoughts WHERE remind_at IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

pub fn insert_workspace(db: &Connection, name: &str) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    let inserted = db.execute(
        "INSERT INTO workspaces(id,name) VALUES(?1,?2) ON CONFLICT(name) DO NOTHING",
        params![id, name],
    )?;
    if inserted == 0 {
        return Err(AppError::new(
            "duplicate",
            "A workspace with this name already exists.",
        ));
    }
    Ok(id)
}

pub fn activate(db: &Connection, id: &str) -> Result<()> {
    let sql="UPDATE session SET workspace_id=?1 WHERE singleton=1 AND EXISTS (SELECT 1 FROM workspaces WHERE id=?1 AND archived IS NULL)";
    #[cfg(test)]
    let sql = if db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? < 9 {
        "UPDATE session SET workspace_id=?1 WHERE singleton=1 AND EXISTS (SELECT 1 FROM workspaces WHERE id=?1)"
    } else {
        sql
    };
    let updated = db.execute(sql, [id])?;
    if updated == 0 {
        return Err(AppError::new(
            "missing",
            "This workspace is unavailable. Reopen the app to refresh the list.",
        ));
    }
    Ok(())
}

pub fn snapshot(db: &Connection) -> Result<WorkspaceState> {
    let editor = crate::layout_service::resume(db)?;
    let sql = "SELECT id, name FROM workspaces WHERE archived IS NULL ORDER BY name";
    #[cfg(test)]
    let sql = if db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? < 9 {
        "SELECT id,name FROM workspaces ORDER BY name"
    } else {
        sql
    };
    let mut statement = db.prepare(sql)?;
    let workspaces = statement
        .query_map([], |row| {
            Ok(Workspace {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(db.query_row(
        "SELECT s.workspace_id,
            (SELECT count(*) FROM thoughts WHERE workspace_id = s.workspace_id),
            (SELECT count(*) FROM documents d JOIN thoughts t ON d.thought_id = t.id WHERE t.workspace_id = s.workspace_id),
            (SELECT count(*) FROM dependencies WHERE workspace_id = s.workspace_id)
         FROM session s WHERE singleton = 1",
        [],
        |row| Ok(WorkspaceState {
            editor, workspaces, active_id: row.get(0)?, thoughts: row.get(1)?, documents: row.get(2)?, dependencies: row.get(3)?,
        }),
    )?)
}

#[test]
fn status_upgrade_keeps_ids_fts_links_and_journal() {
    use crate::{editor_service, workspace_service};
    let dir = tempfile::tempdir().unwrap();
    let mut db = Connection::open(dir.path().join("your-brain.sqlite3")).unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    migrate_to(&mut db, &MIGRATIONS[..7]).unwrap();
    let w = workspace_service::load(&mut db).unwrap().active_id;
    let mut add = |s| {
        editor_service::create(&mut db, &w, s)
            .unwrap()
            .editor
            .unwrap()
            .thought_id
    };
    let a = add("Alpine");
    let b = add("Berries");
    db.execute("UPDATE thoughts SET status='DONE' WHERE id=?1", [&b])
        .unwrap();
    db.execute("INSERT INTO dependencies VALUES(?1,?2,?3)", [&w, &a, &b])
        .unwrap();
    db.execute(
        "INSERT INTO cloud_links(workspace,project,group_id) VALUES(?1,'demo','test')",
        [&w],
    )
    .unwrap();
    drop(db);
    let db = open(dir.path()).unwrap();
    let state = |id: &str| {
        db.query_row("SELECT status FROM thoughts WHERE id=?1", [id], |r| {
            r.get::<_, String>(0)
        })
        .unwrap()
    };
    assert_eq!(state(&a), "IN_PROGRESS");
    assert_eq!(state(&b), "DONE");
    let count = |sql| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM sync_changes"), 0);
    assert_eq!(count("SELECT count(*) FROM dependencies"), 1);
    assert_eq!(count("SELECT count(*) FROM layout_panels"), 2);
    assert_eq!(
        count("SELECT count(*) FROM thoughts_fts WHERE thoughts_fts MATCH 'Alpine'"),
        1
    );
    assert_eq!(count("SELECT count(*) FROM pragma_foreign_key_check"), 0);
    db.execute("UPDATE thoughts SET status='ON_HOLD' WHERE id=?1", [&a])
        .unwrap();
    assert_eq!(count("SELECT count(*) FROM sync_changes"), 1);
    assert!(db
        .execute("UPDATE thoughts SET status='BOGUS'", [])
        .is_err());
}
