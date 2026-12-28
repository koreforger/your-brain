use crate::domain::{AppError, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize)]
pub struct Item {
    text: String,
    done: bool,
}

fn validate(day: &str, items: &[Item]) -> Result<()> {
    let valid = day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !valid || items.len() > 1000 || items.iter().any(|i| i.text.len() > 4000) {
        return Err(AppError::new(
            "checklist",
            "Invalid date or checklist is too large.",
        ));
    }
    Ok(())
}

fn access(db: &Connection, day: &str, items: Option<Vec<Item>>) -> Result<Vec<Item>> {
    validate(day, items.as_deref().unwrap_or_default())?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS days (day TEXT PRIMARY KEY, items TEXT NOT NULL) STRICT;",
    )?;
    if let Some(items) = items {
        let json =
            serde_json::to_string(&items).map_err(|e| AppError::new("checklist", e.to_string()))?;
        db.execute(
            "INSERT INTO days VALUES (?1,?2) ON CONFLICT(day) DO UPDATE SET items=excluded.items",
            params![day, json],
        )?;
        return Ok(items);
    }
    let json: Option<String> = db
        .query_row("SELECT items FROM days WHERE day=?1", [day], |r| r.get(0))
        .optional()?;
    serde_json::from_str(json.as_deref().unwrap_or("[]"))
        .map_err(|e| AppError::new("checklist", e.to_string()))
}

// A separate local database keeps the app scratchpad independent of workspace sync and deletion.
#[tauri::command]
pub async fn daily_checklist(
    app: AppHandle,
    day: String,
    items: Option<Vec<Item>>,
) -> Result<Vec<Item>> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app
            .path()
            .app_local_data_dir()
            .map_err(|e| AppError::new("storage", e.to_string()))?;
        std::fs::create_dir_all(&dir).map_err(|e| AppError::new("storage", e.to_string()))?;
        access(
            &Connection::open(dir.join("daily-checklist.sqlite3"))?,
            &day,
            items,
        )
    })
    .await
    .map_err(|e| AppError::new("worker", e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retains_days_and_completion_independently() {
        let db = Connection::open_in_memory().unwrap();
        access(
            &db,
            "2026-12-23",
            Some(vec![Item {
                text: "Call Sam".into(),
                done: true,
            }]),
        )
        .unwrap();
        assert!(access(&db, "2026-12-24", None).unwrap().is_empty());
        let old = access(&db, "2026-12-23", None).unwrap();
        assert_eq!(old[0].text, "Call Sam");
        assert!(old[0].done);
        access(&db, "2026-12-23", Some(vec![])).unwrap();
        assert!(access(&db, "2026-12-23", None).unwrap().is_empty());
        assert!(access(&db, "bad-date", None).is_err());
    }
}
