use crate::{
    domain::{AppError, Result},
    tauri_commands::with_db,
};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preference {
    pub id: String,
    pub workspace: String,
    pub title: String,
    pub pin: Option<i64>,
    pub colour: Option<String>,
    pub remind_at: Option<i64>,
    pub reminder: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Edit {
    Pin {
        pinned: bool,
    },
    Move {
        target: String,
        after: bool,
    },
    Colour {
        colour: Option<String>,
    },
    Reminder {
        at: Option<i64>,
        note: String,
        #[serde(rename = "expectedAt")]
        expected_at: Option<i64>,
        #[serde(rename = "expectedNote")]
        expected_note: String,
    },
}

pub fn read(db: &Connection) -> Result<Vec<Preference>> {
    let mut stmt = db.prepare_cached(
        "SELECT id,workspace_id,title,pin_position,colour,remind_at,reminder FROM thoughts
         WHERE workspace_id IN (SELECT id FROM workspaces WHERE archived IS NULL)
           AND (pin_position IS NOT NULL OR colour IS NOT NULL OR remind_at IS NOT NULL)",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Preference {
            id: r.get(0)?,
            workspace: r.get(1)?,
            title: r.get(2)?,
            pin: r.get(3)?,
            colour: r.get(4)?,
            remind_at: r.get(5)?,
            reminder: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn update(
    db: &mut Connection,
    workspace: &str,
    id: &str,
    edit: Edit,
) -> Result<Vec<Preference>> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let missing = || AppError::new("missing", "This thought is no longer available.");
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM thoughts WHERE workspace_id=?1 AND id=?2)",
        [workspace, id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(missing());
    }
    match edit {
        Edit::Pin { pinned } => {
            tx.execute(
                "UPDATE thoughts SET pin_position=CASE WHEN ?3 THEN coalesce(pin_position,
                (SELECT coalesce(max(pin_position),-1)+1 FROM thoughts WHERE workspace_id=?1)) END
                WHERE workspace_id=?1 AND id=?2",
                params![workspace, id, pinned],
            )?;
        }
        Edit::Move { target, after } => {
            let mut stmt=tx.prepare("SELECT id FROM thoughts WHERE workspace_id=?1 AND pin_position IS NOT NULL ORDER BY pin_position,id")?;
            let mut order = stmt
                .query_map([workspace], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let src = order.iter().position(|i| i == id).ok_or_else(missing)?;
            let moved = order.remove(src);
            let dst = order
                .iter()
                .position(|i| i == &target)
                .ok_or_else(missing)?;
            order.insert(dst + usize::from(after), moved);
            let mut renumber = tx.prepare("UPDATE thoughts SET pin_position=?1 WHERE id=?2")?;
            for (index, item) in order.iter().enumerate() {
                renumber.execute(params![index as i64, item])?;
            }
        }
        Edit::Colour { colour } => {
            if let Some(c) = colour.as_deref() {
                if !matches!(
                    c,
                    "Aurora" | "Lagoon" | "Orchid" | "Sunset" | "Crimson" | "Forest"
                ) {
                    return Err(AppError::new(
                        "colour",
                        "Choose one of the available colours.",
                    ));
                }
            }
            tx.execute(
                "UPDATE thoughts SET colour=?1 WHERE id=?2",
                params![colour, id],
            )?;
        }
        Edit::Reminder {
            at,
            note,
            expected_at,
            expected_note,
        } => {
            // A queued click from an old alarm must not dismiss a newer synced reminder.
            if !tx.query_row(
                "SELECT remind_at IS ?2 AND reminder=?3 FROM thoughts WHERE id=?1",
                params![id, expected_at, expected_note],
                |row| row.get::<_, bool>(0),
            )? {
                return Err(AppError::new(
                    "reminder_changed",
                    "This reminder changed. Reopen it to see the latest time and message.",
                ));
            }
            if at.is_some_and(|t| !(1..=253402300799999).contains(&t)) {
                return Err(AppError::new("time", "Choose a valid reminder time."));
            }
            tx.execute(
                "UPDATE thoughts SET remind_at=?1,reminder=?2 WHERE id=?3",
                params![at, if at.is_some() { note.trim() } else { "" }, id],
            )?;
        }
    }
    let data = read(&tx)?;
    tx.commit()?;
    Ok(data)
}

#[tauri::command]
pub async fn read_preferences(app: AppHandle) -> Result<Vec<Preference>> {
    with_db(app, |db| read(db)).await
}

#[tauri::command]
pub async fn edit_preference(
    app: AppHandle,
    workspace: String,
    id: String,
    edit: Edit,
) -> Result<Vec<Preference>> {
    with_db(app, move |db| update(db, &workspace, &id, edit)).await
}

struct Hotkey(bool);
#[tauri::command]
pub fn hotkey_available(app: AppHandle) -> bool {
    app.state::<Hotkey>().0
}

pub fn due(db: &Connection, now: i64) -> Result<Vec<(String, i64, String, String)>> {
    let mut stmt = db.prepare_cached(
        "SELECT id,remind_at,title,reminder FROM thoughts WHERE remind_at<=?1 AND workspace_id IN (SELECT id FROM workspaces WHERE archived IS NULL) ORDER BY remind_at",
    )?;
    let rows = stmt.query_map([now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn setup(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyZ);
    let registered = app
        .global_shortcut()
        .on_shortcut(shortcut, |app, _, ev| {
            if ev.state == ShortcutState::Pressed {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                    let _ = window.emit("summoned", ());
                }
            }
        })
        .is_ok();
    app.manage(Hotkey(registered));
    // Keep alarms independent of WebView timer throttling while minimised.
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let mut shown = std::collections::HashSet::new();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            let Ok(items) =
                tauri::async_runtime::block_on(with_db(handle.clone(), move |db| due(db, now)))
            else {
                continue;
            };
            let mut current = std::collections::HashSet::new();
            for (id, at, title, note) in items {
                let key = (id, at);
                if !shown.contains(&key) {
                    let _ = handle.emit("reminder-due", ());
                    if let Some(window) = handle.get_webview_window("main") {
                        let _ = window
                            .request_user_attention(Some(tauri::UserAttentionType::Informational));
                    }
                    let body = if note.is_empty() {
                        "Thought reminder".to_string()
                    } else {
                        note
                    };
                    let _ = handle
                        .notification()
                        .builder()
                        .title(title)
                        .body(body)
                        .show();
                }
                current.insert(key);
            }
            shown = current;
        }
    });
    Ok(())
}
