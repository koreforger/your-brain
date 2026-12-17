use crate::domain::{AppError, Result};
use crate::export_service::{self, Destination, Mode, Preview, Receipt, Snapshot};
use crate::tauri_commands::with_db;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};
use tauri::{AppHandle, Manager, WebviewWindow};

#[derive(Default)]
pub struct Exports(Mutex<Option<Job>>);

struct Job {
    snapshot: Arc<Snapshot>,
    destination: Option<Destination>,
    written: Option<PathBuf>,
}

fn expired() -> AppError {
    AppError::new("expired", "This export has expired. Start another export.")
}
impl Exports {
    fn lock(&self) -> Result<MutexGuard<'_, Option<Job>>> {
        self.0.lock().map_err(|_| expired())
    }
    fn job<T>(&self, token: &str, run: impl FnOnce(&mut Job) -> Result<T>) -> Result<T> {
        let mut state = self.lock()?;
        let job = state
            .as_mut()
            .filter(|j| j.snapshot.token == token)
            .ok_or_else(expired)?;
        run(job)
    }
}

#[tauri::command]
pub async fn prepare_export(app: AppHandle, workspace: String, id: String) -> Result<Preview> {
    let snapshot = with_db(app.clone(), move |db| {
        export_service::snapshot(db, &workspace, &id)
    })
    .await?;
    let preview = snapshot.preview();
    *app.state::<Exports>().lock()? = Some(Job {
        snapshot: Arc::new(snapshot),
        destination: None,
        written: None,
    });
    Ok(preview)
}

// Only the native picker supplies paths. No arbitrary destination is accepted over IPC.
#[tauri::command]
pub async fn choose_export_folder(
    app: AppHandle,
    window: WebviewWindow,
    token: String,
) -> Result<Option<Destination>> {
    let snapshot = app
        .state::<Exports>()
        .job(&token, |j| Ok(j.snapshot.clone()))?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(parent) = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title("Choose a folder for the Markdown export")
            .pick_folder()
        else {
            return Ok(None);
        };
        let target = snapshot.destination(&parent)?;
        app.state::<Exports>().job(&token, |j| {
            j.destination = Some(target.clone());
            Ok(Some(target))
        })
    })
    .await
    .map_err(|e| AppError::new("picker", e.to_string()))?
}

#[tauri::command]
pub async fn export_thought(app: AppHandle, token: String, mode: Mode) -> Result<Receipt> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Exports>().job(&token, |j| {
            let destination = j.destination.take().ok_or_else(expired)?;
            let receipt = j.snapshot.publish(&destination, mode)?;
            j.written = Some(receipt.path.clone());
            Ok(receipt)
        })
    })
    .await
    .map_err(|e| AppError::new("write", e.to_string()))?
}

#[tauri::command]
pub fn show_export(app: AppHandle, token: String) -> Result<()> {
    let path = app
        .state::<Exports>()
        .job(&token, |j| j.written.clone().ok_or_else(expired))?;
    if !path.is_dir() {
        return Err(AppError::new(
            "missing",
            "This folder has moved or been removed.",
        ));
    }
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map_err(|e| AppError::new("open", e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub fn release_export(app: AppHandle, token: String) -> Result<()> {
    let jobs = app.state::<Exports>();
    let mut state = jobs.lock()?;
    if state.as_ref().is_some_and(|j| j.snapshot.token == token) {
        *state = None
    }
    Ok(())
}
