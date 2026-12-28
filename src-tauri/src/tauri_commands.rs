use crate::{
    domain::{AppError, Result, WorkspaceState},
    repository, workspace_service,
};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

#[derive(Default, Clone)]
pub struct Database(Arc<Mutex<Option<Connection>>>);

// Lazily open on the blocking pool so the window can paint immediately. A failed
// open leaves the slot empty and a retry can run migrations again.
pub(crate) async fn with_db<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
) -> Result<T> {
    let database = app.state::<Database>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = database.0.lock().map_err(|_| {
            AppError::new("lock", "Please reopen Your Brain to reconnect to storage.")
        })?;
        let db = match &mut *slot {
            Some(db) => db,
            None => {
                let directory = app
                    .path()
                    .app_local_data_dir()
                    .map_err(|e| AppError::new("storage", e.to_string()))?;
                slot.insert(repository::open(&directory)?)
            }
        };
        let before = db.total_changes();
        let result = operation(db);
        if db.total_changes() != before {
            app.state::<crate::sync_host::Worker>().wake();
        }
        result
    })
    .await
    .map_err(|e| AppError::new("worker", e.to_string()))?
}

#[tauri::command]
pub async fn load_workspace(app: AppHandle) -> Result<WorkspaceState> {
    with_db(app, workspace_service::load).await
}

#[tauri::command]
pub async fn create_workspace(app: AppHandle, name: String) -> Result<WorkspaceState> {
    let folder = app.path().app_local_data_dir().map_err(|e| AppError::new("settings", e.to_string()))?;
    with_db(app, move |db| {
        crate::workspace_settings::ensure_room(db, crate::workspace_settings::read(&folder)?)?;
        workspace_service::create(db, &name)
    }).await
}

#[tauri::command]
pub async fn switch_workspace(app: AppHandle, id: String) -> Result<WorkspaceState> {
    with_db(app, move |db| workspace_service::switch(db, &id)).await
}

use crate::{
    domain::{DocumentSave, ThoughtList, ThoughtUpdate},
    editor_service,
};

#[tauri::command]
pub async fn create_thought(
    app: AppHandle,
    workspace: String,
    title: String,
) -> Result<WorkspaceState> {
    with_db(app, move |db| {
        editor_service::create(db, &workspace, &title)
    })
    .await
}

#[tauri::command]
pub async fn open_thought(app: AppHandle, workspace: String, id: String) -> Result<WorkspaceState> {
    with_db(app, move |db| {
        editor_service::open(db, &workspace, Some(&id))
    })
    .await
}

#[tauri::command]
pub async fn leave_thought(app: AppHandle, workspace: String) -> Result<WorkspaceState> {
    with_db(app, move |db| editor_service::open(db, &workspace, None)).await
}

#[tauri::command]
pub async fn prepare_conversion(app: AppHandle, workspace: String, source: String, document: Option<String>) -> Result<your_brain_core::conversion_service::Plan> {
    with_db(app, move |db| your_brain_core::conversion_service::prepare(db,&workspace,&source,document.as_deref())).await
}

#[tauri::command]
pub async fn convert_thought_document(app: AppHandle, workspace: String, source: String, document: Option<String>, target: Option<String>, title: String, stamp: String) -> Result<WorkspaceState> {
    with_db(app, move |db| your_brain_core::conversion_service::convert(db,&workspace,&source,document.as_deref(),target.as_deref(),&title,&stamp)).await
}

#[tauri::command]
pub async fn list_thoughts(
    app: AppHandle,
    workspace: String,
    query: String,
    show_completed: bool,
) -> Result<ThoughtList> {
    with_db(app, move |db| {
        crate::thought_service::list(db, &workspace, &query, show_completed)
    })
    .await
}

#[tauri::command]
pub async fn update_thought(app: AppHandle, workspace: String, edit: ThoughtUpdate) -> Result<()> {
    with_db(app, move |db| {
        crate::thought_service::update(db, &workspace, edit)
    })
    .await
}

#[tauri::command]
pub async fn set_thought_status(
    app: AppHandle,
    workspace: String,
    id: String,
    expected: crate::domain::ThoughtStatus,
    status: crate::domain::ThoughtStatus,
) -> Result<()> {
    with_db(app, move |db| {
        crate::thought_service::set_status(db, &workspace, &id, expected, status)
    })
    .await
}

#[tauri::command]
pub async fn save_document(app: AppHandle, edit: DocumentSave) -> Result<i64> {
    with_db(app, move |db| editor_service::save(db, &edit)).await
}

#[tauri::command]
pub async fn delete_thought(
    app: AppHandle,
    workspace: String,
    id: String,
) -> Result<WorkspaceState> {
    with_db(app, move |db| {
        crate::thought_service::delete(db, &workspace, &id)
    })
    .await
}

use crate::relationship_service::{self, Change, Relationships};

#[tauri::command]
pub async fn load_relationships(app: AppHandle, workspace: String) -> Result<Relationships> {
    with_db(app, move |db| relationship_service::load(db, &workspace)).await
}

#[tauri::command]
pub async fn change_relationship(
    app: AppHandle,
    workspace: String,
    source: String,
    target: String,
    change: Change,
) -> Result<Relationships> {
    with_db(app, move |db| {
        relationship_service::change(db, &workspace, &source, &target, change)
    })
    .await
}

use crate::layout_service::{self, DocumentChoice, PanelChange};

#[tauri::command]
pub async fn list_documents(app: AppHandle, thought: String) -> Result<Vec<DocumentChoice>> {
    with_db(app, move |db| layout_service::choices(db, &thought)).await
}

#[tauri::command]
pub async fn change_panel(
    app: AppHandle,
    thought: String,
    expected: Vec<String>,
    slot: usize,
    change: PanelChange,
) -> Result<WorkspaceState> {
    with_db(app, move |db| {
        layout_service::change(db, &thought, &expected, slot, change)
    })
    .await
}

#[tauri::command]
pub async fn save_splits(
    app: AppHandle,
    thought: String,
    expected: Vec<String>,
    x: f64,
    y: f64,
) -> Result<()> {
    with_db(app, move |db| {
        layout_service::save_splits(db, &thought, &expected, x, y)
    })
    .await
}
