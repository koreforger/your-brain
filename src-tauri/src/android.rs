//! Rust always reconciles the complete workspace, including desktop-only fields.
use crate::{
    cloud::{self, Device, Session},
    domain::{AppError, Result},
    repository,
};
use jni::{
    objects::{GlobalRef, JObject, JString, JValue},
    sys::jstring,
    JNIEnv, JavaVM,
};
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};

static HOST: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static SESSION: OnceLock<Mutex<Session>> = OnceLock::new();
static READY: Mutex<bool> = Mutex::new(false);
fn error() -> AppError {
    AppError::new(
        "android",
        "Android secure storage or native bridge unavailable.",
    )
}
impl Device {
    fn vault(&self, action: &str, secret: &str) -> Result<String> {
        let (vm, obj) = HOST.get().ok_or_else(error)?;
        let mut env = vm.attach_current_thread().map_err(|_| error())?;
        let op = env.new_string(action).map_err(|_| error())?;
        let key = env
            .new_string(format!("{}-{}", self.project, self.uid))
            .map_err(|_| error())?;
        let text = env.new_string(secret).map_err(|_| error())?;
        let result = env
            .call_method(
                obj.as_obj(),
                "vault",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[
                    JValue::Object(&op),
                    JValue::Object(&key),
                    JValue::Object(&text),
                ],
            )
            .map_err(|_| error())?
            .l()
            .map_err(|_| error())?;
        if result.is_null() {
            return Err(error());
        }
        let value = JString::from(result);
        let result: String = env.get_string(&value).map_err(|_| error())?.into();
        Ok(result)
    }
    pub(crate) fn store(&self, secret: &str) -> Result<()> {
        if secret.is_empty() || secret.len() > 2560 {
            return Err(error());
        }
        self.vault("store", secret).map(|_| ())
    }
    pub(crate) fn read(&self) -> Result<String> {
        self.vault("read", "")
    }
    pub(crate) fn forget(&self) -> Result<()> {
        self.vault("forget", "").map(|_| ())
    }
}
fn run(folder: &str, req: &Value) -> Result<Value> {
    let mut db = repository::open(std::path::Path::new(folder))?;
    {
        let mut ready = READY.lock().map_err(|_| error())?;
        if !*ready {
            cloud::recover(&mut db, cloud::now())?;
            *ready = true;
        }
    }
    let action = req["action"].as_str().ok_or_else(error)?;
    let id = req["id"].as_str().unwrap_or_default();
    let input = req["input"].as_str().unwrap_or_default();
    let state = match action {
        "newWorkspace" => {
            let created = crate::workspace_service::create(&mut db, input)?;
            let mut status = cloud::status(&db)?;
            status["created"] = json!(created.active_id);
            status
        }
        "capture" | "browse" | "save" | "read" => {
            crate::mobile::perform(&mut db, action, id, input)?
        }
        "work" | "open" => {
            let mut session = SESSION
                .get_or_init(Default::default)
                .lock()
                .map_err(|_| error())?;
            if Device::load(&db)?.is_some() {
                for step in 0..2 {
                    cloud::execute(&mut db, &mut session, "apply", "", "")?;
                    let open = if step == 0 && action == "open" {
                        id
                    } else {
                        ""
                    };
                    cloud::pump(&mut db, &mut session, req["online"] == true, open, || {})?;
                }
                cloud::execute(&mut db, &mut session, "apply", "", "")?;
            }
            cloud::status(&db)?
        }
        "connect" | "disconnect" | "join" | "list" | "invite" | "recover" | "createGroup"
        | "upgradeEncryption" | "members" | "revokeDevice" | "recoveryKit" | "revokeInvitation"
        | "groupAiStatus" | "saveGroupAi" => {
            let mut session = SESSION
                .get_or_init(Default::default)
                .lock()
                .map_err(|_| error())?;
            cloud::execute(&mut db, &mut session, action, id, input)?
        }
        _ => cloud::execute(&mut db, &mut Session::default(), action, id, input)?,
    };
    Ok(state)
}
#[no_mangle]
pub extern "system" fn Java_app_yourbrain_proof_Bridge_native(
    mut env: JNIEnv,
    host: JObject,
    folder: JString,
    request: JString,
) -> jstring {
    let call = || -> Result<Value> {
        if HOST.get().is_none() {
            let _ = HOST.set((
                env.get_java_vm().map_err(|_| error())?,
                env.new_global_ref(host).map_err(|_| error())?,
            ));
        }
        let path: String = env.get_string(&folder).map_err(|_| error())?.into();
        let args: String = env.get_string(&request).map_err(|_| error())?.into();
        run(&path, &serde_json::from_str(&args).map_err(|_| error())?)
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(call))
        .unwrap_or_else(|_| Err(error()))
        .unwrap_or_else(|e| json!({"error":e.message}));
    env.new_string(result.to_string())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
