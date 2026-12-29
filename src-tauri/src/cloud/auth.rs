use super::{bad, invalid, now};
use crate::domain::AppError;
use crate::domain::Result;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as URL, Engine};
use reqwest::blocking::{Client, Response};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Serialize, Deserialize)]
pub struct Device {
    pub project: String,
    #[serde(skip_serializing, default)]
    pub(super) key: String,
    pub group: String,
    pub uid: String,
    pub label: String,
    pub spaces: Option<Vec<String>>,
}
impl Device {
    pub fn load(db: &Connection) -> Result<Option<Self>> {
        let row = db
            .query_row(
                "SELECT project,api_key,group_id,uid,label,scope FROM cloud_device",
                [],
                |r| {
                    Ok((
                        Self {
                            project: r.get(0)?,
                            key: r.get(1)?,
                            group: r.get(2)?,
                            uid: r.get(3)?,
                            label: r.get(4)?,
                            spaces: None,
                        },
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()?;
        if let Some((mut device, scope)) = row {
            device.spaces = serde_json::from_str(&scope).map_err(|_| invalid())?;
            Ok(Some(device))
        } else {
            Ok(None)
        }
    }
    pub fn allows(&self, w: &str) -> bool {
        self.spaces
            .as_ref()
            .is_none_or(|v| v.iter().any(|id| id == w))
    }
}
pub fn decoded(s: &str) -> Result<Value> {
    let bytes = URL
        .decode(s)
        .map_err(|_| bad("Check your pairing token."))?;
    serde_json::from_slice(&bytes).map_err(|_| bad("Check your pairing token."))
}
pub(super) fn segment(jwt: &str) -> Result<Value> {
    decoded(jwt.split('.').nth(1).ok_or_else(invalid)?)
}
pub fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(invalid)
}
pub fn network(_error: reqwest::Error) -> crate::domain::AppError {
    #[cfg(windows)]
    if _error.is_connect() || _error.is_timeout() {
        use std::error::Error;
        let mut cause = _error.source();
        while let Some(err) = cause {
            if err.to_string().contains("proxy authorization required") {
                return AppError::new(
                    "network",
                    "The proxy requires authentication. Ask IT for an approved route for this app.",
                );
            }
            cause = err.source();
        }
        return AppError::new(
            "network",
            "Cannot reach the service. Check the connection and proxy settings on this PC.",
        );
    }
    AppError::new(
        "network",
        "Firebase is unreachable. Local changes are safe. Sync will retry.",
    )
}
pub fn result(r: Response) -> Result<Value> {
    let status = r.status();
    if !status.is_success() {
        let code = match status.as_u16() {
            401 => "expired",
            429 => "quota",
            407 | 408 | 409 | 412 | 500..=599 => "network",
            _ => "sync",
        };
        let mut err=AppError::new(code,match status.as_u16(){
            401=>"Device access expired. Reconnect with a fresh pairing token.",
            403=>"Access denied. Check the device grant, Firebase API settings and Firestore rules.",
            407=>"The proxy requires authentication. Check with your network administrator.",
            409|412=>"Another computer updated this workspace. Sync again to merge changes.",
            429=>"Firebase quota or rate limit reached. Changes stay local until the next retry.",
            400=>"Firebase rejected the request. Check the token, clock, API key and project settings.",
            404=>"Firebase database or workspace was not found. Check the project and default database.",
            _=>"Firebase is temporarily unavailable. Changes stay local.",
        });
        err.retry_ms = r
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| {
                v.parse::<i64>()
                    .ok()
                    .map(|s| s.saturating_mul(1000))
                    .or_else(|| {
                        httpdate::parse_http_date(v)
                            .ok()?
                            .duration_since(std::time::SystemTime::now())
                            .ok()
                            .map(|d| d.as_millis() as i64)
                    })
            });
        return Err(err);
    }
    r.json().map_err(|e| {
        if e.is_timeout() || e.is_body() {
            network(e)
        } else {
            invalid()
        }
    })
}
#[derive(Default)]
pub struct Session {
    uid: String,
    id: String,
    expires: i64,
    #[cfg(test)]
    pub emulator: bool,
}
impl Session {
    pub fn host(&self, service: &str) -> String {
        #[cfg(test)]
        if self.emulator {
            let port = if service == "firestore" { 18089 } else { 19099 };
            return format!("http://127.0.0.1:{port}/{service}.googleapis.com")
                .trim_end_matches("/firestore.googleapis.com")
                .to_string();
        }
        format!("https://{service}.googleapis.com")
    }
    pub(super) fn commit(
        &self,
        http: &Client,
        project: &str,
        bearer: &str,
        writes: Value,
    ) -> Result<()> {
        result(
            http.post(format!(
                "{}/v1/projects/{project}/databases/(default)/documents:commit",
                self.host("firestore")
            ))
            .bearer_auth(bearer)
            .json(&json!({"writes":writes}))
            .send()
            .map_err(network)?,
        )?;
        Ok(())
    }
    pub fn invite(&mut self, device: &Device, http: &Client) -> Result<String> {
        if super::secure::key(device).is_ok() {
            return super::secure::invite(self, device, http, false);
        }
        if device.spaces.is_some() {
            return Err(bad("Only full-access devices can invite another device."));
        }
        let bearer = self.token(device, http)?;
        let code = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let name = format!(
            "projects/{}/databases/(default)/documents/groups/{}/invitations/{code}",
            device.project, device.group
        );
        self.commit(
            http,
            &device.project,
            &bearer,
            json!([{
                "update":{"name":name,"fields":{"issuer":{"stringValue":device.uid}}},
                "updateTransforms":[{"fieldPath":"created","setToServerValue":"REQUEST_TIME"}],
                "currentDocument":{"exists":false}
            }]),
        )?;
        let payload =
            json!({"project":device.project,"apiKey":device.key,"group":device.group,"code":code});
        Ok(format!("yb2.{}", URL.encode(payload.to_string())))
    }
    pub(super) fn accept(&mut self, db: &Connection, http: &Client, bundle: &Value) -> Result<()> {
        let key = field(bundle, "apiKey")?;
        let project = field(bundle, "project")?;
        let group = field(bundle, "group")?;
        let code = field(bundle, "code")?;
        if !(6..=30).contains(&project.len())
            || !project
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || key.is_empty()
            || key.len() > 100
            || group.is_empty()
            || group.len() > 40
            || !group
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            || code.len() != 64
            || !code.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(bad("Invalid invitation."));
        }
        let response = result(
            http.post(format!(
                "{}/v1/accounts:signUp",
                self.host("identitytoolkit")
            ))
            .query(&[("key", key)])
            .json(&json!({"returnSecureToken":true}))
            .send()
            .map_err(network)?,
        )?;
        let id = field(&response, "idToken")?;
        let claims = segment(id)?;
        let uid = field(&claims, "sub")?;
        if claims["aud"] != project
            || claims["firebase"]["sign_in_provider"] != "anonymous"
            || uid.is_empty()
            || !uid
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err(invalid());
        }
        let root = format!("projects/{project}/databases/(default)/documents/groups/{group}");
        let device = Device {
            uid: uid.into(),
            project: project.into(),
            key: key.into(),
            group: group.into(),
            label: format!(
                "{} · {}",
                if cfg!(windows) { "Windows" } else { "Android" },
                &uid[..6.min(uid.len())]
            ),
            spaces: None,
        };
        let writes = json!([
            {"update":{"name":format!("{root}/invitations/{code}"),"fields":{"claimed":{"stringValue":uid}}},
             "updateMask":{"fieldPaths":["claimed"]},"currentDocument":{"exists":true}},
            {"update":{"name":format!("{root}/devices/{uid}"),"fields":{"code":{"stringValue":code}}},"currentDocument":{"exists":false}}
        ]);
        if let Err(e) = self.commit(http, project, id, writes) {
            if e.code == "sync" {
                // Clean up this just-created, unpaired account after a definitive rejection.
                let _ = http
                    .post(format!(
                        "{}/v1/accounts:delete",
                        self.host("identitytoolkit")
                    ))
                    .query(&[("key", key)])
                    .json(&json!({"idToken":id}))
                    .send();
                return Err(bad(
                    "Invitation invalid, expired or already used. Request a new invitation.",
                ));
            }
            return Err(e);
        }
        if bundle.get("secret").is_some() {
            super::secure::accept_material(self, &device, http, bundle, id)?;
        }
        self.save_pairing(db, device, &response)
    }
    pub fn pair(&mut self, db: &Connection, http: &Client, input: &str) -> Result<()> {
        if Device::load(db)?.is_some() {
            return Err(bad("Disconnect this device before pairing again."));
        }
        if let Some(data) = input.trim().strip_prefix("yb3.") {
            let bundle=decoded(data)?;
            super::crypto::Secret::decode(field(&bundle,"secret")?)?;
            return self.accept(db, http, &bundle);
        }
        if let Some(data) = input.trim().strip_prefix("yb2.") {
            return self.accept(db, http, &decoded(data)?);
        }
        let bundle = decoded(
            input
                .trim()
                .strip_prefix("yb1.")
                .ok_or_else(|| bad("Paste a Your Brain token beginning with yb1. or yb2."))?,
        )?;
        let key = field(&bundle, "apiKey")?;
        let project = field(&bundle, "project")?;
        let jwt = field(&bundle, "token")?;
        if !project
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || project.len() > 30
            || project.len() < 6
            || key.is_empty()
            || key.len() > 100
        {
            return Err(invalid());
        }
        if segment(jwt)?["exp"].as_i64().unwrap_or(0) <= now() / 1000 {
            return Err(bad("Pairing token expired. Generate a fresh one."));
        }
        let response = result(
            http.post(format!(
                "{}/v1/accounts:signInWithCustomToken",
                self.host("identitytoolkit")
            ))
            .query(&[("key", key)])
            .json(&json!({"token":jwt,"returnSecureToken":true}))
            .send()
            .map_err(network)?,
        )?;
        let id = field(&response, "idToken")?;
        // Trust claims only from the Firebase HTTPS response, never the pasted package.
        let claims = segment(id)?;
        let uid = field(&claims, "sub")?;
        let group = field(&claims, "yb_group")?;
        if field(&claims, "aud")? != project
            || !uid.starts_with("yb-")
            || uid.len() != 35
            || !uid[3..].bytes().all(|c| c.is_ascii_hexdigit())
            || group.is_empty()
            || group.len() > 40
            || !group
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err(bad("Token is for a different project or device."));
        }
        let spaces = if claims["yb_all"] == true {
            None
        } else {
            Some(
                serde_json::from_value::<Vec<String>>(claims["yb_spaces"].clone())
                    .map_err(|_| invalid())?,
            )
        };
        if spaces.iter().flatten().any(|s| !super::notes::valid_id(s)) {
            return Err(invalid());
        }
        let device = Device {
            project: project.into(),
            key: key.into(),
            uid: uid.into(),
            label: field(&claims, "yb_name")?.into(),
            group: group.into(),
            spaces,
        };
        self.save_pairing(db, device, &response)
    }
    pub(super) fn save_pairing(
        &mut self,
        db: &Connection,
        device: Device,
        response: &Value,
    ) -> Result<()> {
        let id = field(response, "idToken")?;
        device.store(field(response, "refreshToken")?)?;
        if let Err(e) = db.execute(
            "INSERT INTO cloud_device VALUES(1,?1,?2,?3,?4,?5,?6)",
            params![
                device.project,
                device.key,
                device.group,
                device.uid,
                device.label,
                serde_json::to_string(&device.spaces).map_err(|_| invalid())?
            ],
        ) {
            let _ = device.forget();
            return Err(e.into());
        }
        self.uid = device.uid;
        self.id = id.into();
        self.expires = now() + 3000000;
        Ok(())
    }
    pub fn expire(&mut self) {
        self.expires = 0;
    }
    pub fn token(&mut self, device: &Device, http: &Client) -> Result<String> {
        if self.uid == device.uid && self.expires > now() {
            return Ok(self.id.clone());
        }
        let secret = device.read()?;
        let res = result(
            http.post(format!("{}/v1/token", self.host("securetoken")))
                .query(&[("key", &device.key)])
                .form(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", secret.as_str()),
                ])
                .send()
                .map_err(network)?,
        )?;
        let id = field(&res, "id_token")?;
        let claims = segment(id)?;
        if claims["sub"] != device.uid
            || claims["aud"] != device.project
            || (claims["yb_group"] != device.group
                && claims["firebase"]["sign_in_provider"] != "anonymous")
        {
            return Err(bad("Device access changed. Reconnect with a fresh token."));
        }
        if let Some(refresh) = res["refresh_token"].as_str().filter(|s| *s != secret) {
            device.store(refresh)?
        }
        self.uid = device.uid.clone();
        self.id = id.to_string();
        self.expires = now() + 3000000;
        Ok(self.id.clone())
    }
}
