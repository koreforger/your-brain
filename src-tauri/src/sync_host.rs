use crate::{
    domain::{AppError, Result},
    repository,
};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use your_brain_core::cloud::{self as engine, Session};

#[cfg(windows)]
#[tauri::command]
pub async fn network_proxy(
    app: AppHandle,
    action: String,
    setting: Option<engine::proxy::Setting>,
) -> Result<Value> {
    let folder = app.path().app_local_data_dir().map_err(|_| stopped())?;
    tauri::async_runtime::spawn_blocking(move || match (action.as_str(), setting) {
        ("read", None) => Ok(serde_json::json!(engine::proxy::read(&folder)?)),
        ("check", None) => Ok(Value::String(engine::proxy::read(&folder)?.check()?)),
        ("test", Some(setting)) => Ok(Value::String(setting.check()?)),
        ("save", Some(setting)) => {
            setting.save(&folder)?;
            app.state::<Worker>()
                .0
                .online
                .store(false, Ordering::Release);
            Ok(Value::Null)
        }
        _ => Err(AppError::new("settings", "Choose a proxy setting.")),
    })
    .await
    .map_err(|_| stopped())?
}

#[derive(Default, Clone)]
pub struct Worker(Arc<Host>);
#[derive(Default)]
struct Host {
    sender: Mutex<Option<mpsc::Sender<Event>>>,
    online: AtomicBool,
}
enum Event {
    Wake,
    Open(String),
    Reset,
}
fn stopped() -> AppError {
    AppError::new("sync", "Sync worker stopped. Reopen Your Brain to retry.")
}
impl Worker {
    fn send(&self, event: Event) {
        if let Ok(slot) = self.0.sender.lock() {
            if let Some(tx) = slot.as_ref() {
                let _ = tx.send(event);
            }
        }
    }
    pub fn wake(&self) {
        self.send(Event::Wake)
    }
    fn start(&self, app: AppHandle, folder: PathBuf) -> Result<()> {
        let mut slot = self.0.sender.lock().map_err(|_| stopped())?;
        if slot.is_some() {
            return Ok(());
        }
        let mut db = repository::open(&folder)?;
        engine::recover(&mut db, engine::now())?;
        let (tx, rx) = mpsc::channel();
        let host = self.0.clone();
        std::thread::Builder::new()
            .name("workspace-sync".into())
            .spawn(move || {
                let mut session = Session::default();
                let notify = || {
                    let _ = app.emit("sync-state", ());
                };
                let mut wait = None;
                loop {
                    let event = match wait {
                        None => match rx.recv() {
                            Ok(v) => v,
                            Err(_) => break,
                        },
                        Some(delay) => match rx.recv_timeout(delay) {
                            Ok(v) => v,
                            Err(mpsc::RecvTimeoutError::Timeout) => Event::Wake,
                            Err(_) => break,
                        },
                    };
                    let mut opens = std::collections::BTreeSet::new();
                    for item in std::iter::once(event).chain(rx.try_iter()) {
                        match item {
                            Event::Open(id) => {
                                opens.insert(id);
                            }
                            Event::Reset => session = Session::default(),
                            Event::Wake => {}
                        }
                    }
                    if opens.is_empty() {
                        opens.insert(String::new());
                    }
                    let run = || -> Result<Option<i64>> {
                        for id in opens {
                            engine::pump(
                                &mut db,
                                &mut session,
                                host.online.load(Ordering::Acquire),
                                &id,
                                notify,
                            )?;
                        }
                        if host.online.load(Ordering::Acquire) {
                            engine::next_wake(&db, engine::now())
                        } else {
                            Ok(None)
                        }
                    };
                    wait = match run() {
                        Ok(next) => {
                            next.map(|t| Duration::from_millis((t - engine::now()).max(20) as u64))
                        }
                        Err(e) => {
                            let _ = app.emit("sync-error", e.message);
                            Some(Duration::from_secs(600))
                        }
                    };
                    notify();
                }
            })
            .map_err(|_| stopped())?;
        *slot = Some(tx);
        Ok(())
    }
}
#[tauri::command]
pub async fn cloud(
    app: AppHandle,
    action: String,
    id: Option<String>,
    token: Option<String>,
    online: Option<bool>,
) -> Result<Value> {
    let worker = app.state::<Worker>().inner().clone();
    let folder = app.path().app_local_data_dir().map_err(|_| stopped())?;
    tauri::async_runtime::spawn_blocking(move || {
        worker.start(app, folder.clone())?;
        let id = id.unwrap_or_default();
        if action == "opened" || action == "network" {
            worker
                .0
                .online
                .store(online == Some(true), Ordering::Release);
            worker.send(if action == "opened" && online == Some(true) {
                Event::Open(id)
            } else {
                Event::Wake
            });
            return Ok(Value::Null);
        }
        if !worker.0.online.load(Ordering::Acquire)
            && matches!(
                action.as_str(),
                "connect"
                    | "invite"
                    | "list"
                    | "join"
                    | "recover"
                    | "publish"
                    | "run"
                    | "all"
                    | "resume"
                    | "createGroup"
                    | "upgradeEncryption"
                    | "members"
                    | "recoveryKit"
                    | "revokeDevice"
                    | "revokeInvitation"
            )
        {
            return Err(AppError::new(
                "offline",
                "Sync is offline. Check the proxy settings and retry.",
            ));
        }
        let mut db = repository::open(&folder)?;
        if matches!(action.as_str(), "join" | "restore") {
            let active: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND archived IS NULL)",
                [&id],
                |r| r.get(0),
            )?;
            if !active {
                crate::workspace_settings::ensure_room(
                    &db,
                    crate::workspace_settings::read(&folder)?,
                )?;
            }
        }
        let result = engine::execute(
            &mut db,
            &mut Session::default(),
            &action,
            &id,
            token.as_deref().unwrap_or_default(),
        );
        if result.is_ok() && matches!(action.as_str(), "createGroup" | "upgradeEncryption") {
            if let Some(key) = crate::ai_credentials::read()? {
                if engine::secure::openrouter(&db)? == Some(None) {
                    engine::secure::save_openrouter(&db, Some(&key))?;
                }
                crate::ai_credentials::remove()?;
            }
        }
        match action.as_str() {
            "status" | "list" | "compare" | "invite" => {}
            "disconnect" | "connect" | "createGroup" => worker.send(Event::Reset),
            "resume" => worker.send(Event::Open(id)),
            _ => worker.wake(),
        }
        result
    })
    .await
    .map_err(|_| stopped())?
}
