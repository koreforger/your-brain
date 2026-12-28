use crate::domain::{AppError, Result};
use rusqlite::Connection;
use std::path::Path;
use tauri::{AppHandle, Manager};

pub fn read(folder: &Path) -> Result<usize> {
    match std::fs::read(folder.join("workspace-limit.json")) {
        Ok(bytes) => {
            let value = serde_json::from_slice(&bytes)
                .map_err(|e| AppError::new("settings", e.to_string()))?;
            validate(value)?;
            Ok(value)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(5),
        Err(e) => Err(AppError::new("settings", e.to_string())),
    }
}

fn validate(value: usize) -> Result<()> {
    if value == 0 || value > 100 {
        return Err(AppError::new(
            "settings",
            "Choose a workspace limit from 1 to 100.",
        ));
    }
    Ok(())
}

fn write(folder: &Path, value: usize) -> Result<()> {
    use std::io::Write;
    validate(value)?;
    std::fs::create_dir_all(folder).map_err(|e| AppError::new("settings", e.to_string()))?;
    let mut file = tempfile::NamedTempFile::new_in(folder)
        .map_err(|e| AppError::new("settings", e.to_string()))?;
    file.write_all(value.to_string().as_bytes())
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| AppError::new("settings", e.to_string()))?;
    file.persist(folder.join("workspace-limit.json"))
        .map_err(|e| AppError::new("settings", e.to_string()))?;
    Ok(())
}

pub fn ensure_room(db: &Connection, limit: usize) -> Result<()> {
    let count: i64 = db.query_row(
        "SELECT count(*) FROM workspaces WHERE archived IS NULL",
        [],
        |r| r.get(0),
    )?;
    if count >= limit as i64 {
        return Err(AppError::new("workspace_limit", format!("Workspace limit reached ({limit}). Increase it in Application settings → Workspaces.")));
    }
    Ok(())
}

#[tauri::command]
pub async fn workspace_limit(app: AppHandle, value: Option<usize>) -> Result<usize> {
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|e| AppError::new("settings", e.to_string()))?;
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(value) = value {
            write(&folder, value)?;
        }
        read(&folder)
    })
    .await
    .map_err(|e| AppError::new("settings", e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_to_five_and_persists_valid_changes() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()).unwrap(), 5);
        write(dir.path(), 8).unwrap();
        assert_eq!(read(dir.path()).unwrap(), 8);
        assert!(write(dir.path(), 0).is_err());
        assert_eq!(read(dir.path()).unwrap(), 8);
        write(dir.path(), 3).unwrap();
        assert_eq!(read(dir.path()).unwrap(), 3);
    }
    #[test]
    fn counts_active_workspaces_and_keeps_existing_ones() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE workspaces (archived INTEGER); INSERT INTO workspaces VALUES (NULL),(NULL),(NULL),(NULL),(NULL),(1);").unwrap();
        assert!(ensure_room(&db, 5).is_err());
        assert!(ensure_room(&db, 6).is_ok());
        assert!(ensure_room(&db, 3).is_err());
        assert_eq!(
            db.query_row("SELECT count(*) FROM workspaces", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            6
        );
    }
}
