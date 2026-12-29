//! Group secrets never enter SQLite or plaintext Firestore documents.
//! Firebase identities and refresh tokens remain unique to each installation.
use super::{
    auth::{self, field, network, result, Device, Session},
    bad,
    crypto::Secret,
    invalid,
};
use crate::domain::Result;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as URL, Engine};
use reqwest::blocking::Client;
use rusqlite::Connection;
use serde_json::{json, Value};

fn slot(d: &Device, suffix: &str) -> Device {
    let mut s = d.clone();
    s.uid = format!("{}-{suffix}", d.uid);
    s
}
pub(super) fn key(d: &Device) -> Result<Secret> {
    Secret::decode(&slot(d, "group-key").read().map_err(|_| {
        bad("This device needs an encrypted group invitation. Local notes have been retained.")
    })?)
}
pub(super) fn prepare_key(d: &Device) -> Result<Secret> {
    if let Ok(secret) = key(d) {
        return Ok(secret);
    }
    let secret = Secret::generate();
    slot(d, "group-key").store(&secret.encode())?;
    Ok(secret)
}
pub(super) fn check(d: &Device, secret: &Secret) -> Result<String> {
    secret.text(
        &format!("{}/check", root(d)),
        "Your Brain encrypted group v3",
    )
}
pub(super) fn verify(d: &Device, secret: &Secret, meta: &Value) -> Result<()> {
    if secret.plaintext(
        &format!("{}/check", root(d)),
        field(&meta["fields"]["check"], "stringValue")?,
    )? != "Your Brain encrypted group v3"
    {
        return Err(invalid());
    }
    Ok(())
}
pub(super) fn forget(d: &Device) -> Result<()> {
    slot(d, "group-key").forget()?;
    slot(d, "group-name").forget()?;
    slot(d, "group-ready").forget()?;
    slot(d, "group-ai").forget()
}
pub(super) fn ready(d: &Device) -> bool {
    key(d).is_ok() && slot(d, "group-ready").read().is_ok_and(|v| v == "3")
}
pub(super) fn mark_ready(d: &Device) -> Result<()> {
    slot(d, "group-ready").store("3")
}
pub(super) fn group_name(d: &Device) -> String {
    slot(d, "group-name")
        .read()
        .unwrap_or_else(|_| d.group.clone())
}
pub(super) fn register(s: &Session,d: &Device,http: &Client,token: &str,secret: &Secret) -> Result<()> {
    let name=format!("{}/devices/{}",root(d),d.uid);
    let label=secret.text(&format!("{name}/label"),&d.label)?;
    let response=http.get(url(s,d,&format!("/devices/{}",d.uid))).bearer_auth(token).send().map_err(network)?;
    let write=if response.status().as_u16()==404 {
        json!({"update":{"name":name,"fields":{"code":{"stringValue":"upgraded"},"label":{"stringValue":label}}},"currentDocument":{"exists":false}})
    } else {
        let doc=result(response)?;
        if doc["fields"].get("label").is_some() { return Ok(()) }
        json!({"update":{"name":name,"fields":{"label":{"stringValue":label}}},"updateMask":{"fieldPaths":["label"]},"currentDocument":{"exists":true}})
    };
    s.commit(http,&d.project,token,json!([write]))
}
pub(super) fn root(d: &Device) -> String {
    format!(
        "projects/{}/databases/(default)/documents/groups/{}",
        d.project, d.group
    )
}
pub(super) fn url(s: &Session, d: &Device, suffix: &str) -> String {
    format!("{}/v1/{}{suffix}", s.host("firestore"), root(d))
}
pub(super) fn metadata(
    s: &Session,
    d: &Device,
    http: &Client,
    token: &str,
) -> Result<Option<Value>> {
    let r = http
        .get(url(s, d, ""))
        .bearer_auth(token)
        .send()
        .map_err(network)?;
    if r.status().as_u16() == 404 {
        return Ok(None);
    }
    result(r).map(Some)
}
pub(super) fn encrypted(meta: &Option<Value>) -> bool {
    meta.as_ref()
        .is_some_and(|m| m["fields"]["format"]["integerValue"] == "3")
}
pub(super) fn create(db: &Connection, s: &mut Session, http: &Client, input: &str) -> Result<()> {
    if Device::load(db)?.is_some() {
        return Err(bad("Disconnect before creating a separate group. Upgrade an existing group to keep its links."));
    }
    let v: Value = serde_json::from_str(input).map_err(|_| invalid())?;
    let name = field(&v, "name")?.trim();
    if name.is_empty() || name.len() > 120 {
        return Err(bad("Give the group a name of up to 120 bytes."));
    }
    let defaults: Value = serde_json::from_str(
        include_str!("../../../src/firebase-config.json").trim_start_matches('\u{feff}'),
    )
    .map_err(|_| invalid())?;
    let project = v["project"]
        .as_str()
        .or_else(|| defaults["project"].as_str())
        .ok_or_else(invalid)?;
    let api = v["apiKey"]
        .as_str()
        .or_else(|| defaults["apiKey"].as_str())
        .ok_or_else(invalid)?;
    if !(6..=30).contains(&project.len())
        || !project
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || api.is_empty()
        || api.len() > 100
    {
        return Err(bad("Invalid Firebase configuration."));
    }
    let response = result(
        http.post(format!("{}/v1/accounts:signUp", s.host("identitytoolkit")))
            .query(&[("key", api)])
            .json(&json!({"returnSecureToken":true}))
            .send()
            .map_err(network)?,
    )?;
    let token = field(&response, "idToken")?;
    let claims = auth::segment(token)?;
    if claims["aud"] != project || claims["firebase"]["sign_in_provider"] != "anonymous" {
        return Err(invalid());
    }
    let uid = field(&claims, "sub")?;
    let d = Device {
        project: project.into(),
        key: api.into(),
        group: format!("e3-{}", uuid::Uuid::new_v4().simple()),
        uid: uid.into(),
        label: format!(
            "{} · {}",
            if cfg!(windows) { "Windows" } else { "Android" },
            &uid[..6.min(uid.len())]
        ),
        spaces: None,
    };
    let secret = Secret::generate();
    slot(&d, "group-key").store(&secret.encode())?;
    slot(&d, "group-name").store(name)?;
    let commit=s.commit(http,project,token,json!([
        {"update":{"name":root(&d),"fields":{"format":{"integerValue":"3"},"check":{"stringValue":check(&d,&secret)?},"creator":{"stringValue":uid},"name":{"stringValue":secret.text(&format!("{}/name",root(&d)),name)?}}},"currentDocument":{"exists":false}},
        {"update":{"name":format!("{}/devices/{uid}",root(&d)),"fields":{"code":{"stringValue":"bootstrap"},"label":{"stringValue":secret.text(&format!("{}/devices/{uid}/label",root(&d)),&d.label)?}}},"currentDocument":{"exists":false}}
    ]));
    if let Err(e) = commit {
        let _ = forget(&d);
        return Err(e);
    }
    mark_ready(&d)?;
    s.save_pairing(db, d, &response)
}
pub(super) fn invite(s: &mut Session, d: &Device, http: &Client, recovery: bool) -> Result<String> {
    if d.spaces.is_some() {
        return Err(bad("Full group access is required."));
    }
    let group_key = key(d)?;
    let bearer = s.token(d, http)?;
    let code = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let secret = Secret::generate();
    let context = format!("{}/invitations/{code}", root(d));
    let bundle = secret.text(
        &context,
        &json!({"key":group_key.encode(),"name":group_name(d)}).to_string(),
    )?;
    s.commit(http,&d.project,&bearer,json!([{"update":{"name":context,"fields":{
        "issuer":{"stringValue":d.uid},"bundle":{"stringValue":bundle},"recovery":{"booleanValue":recovery}}},
        "updateTransforms":[{"fieldPath":"created","setToServerValue":"REQUEST_TIME"}],"currentDocument":{"exists":false}}]))?;
    Ok(format!("yb3.{}",URL.encode(json!({"project":d.project,"apiKey":d.key,"group":d.group,"code":code,"secret":secret.encode()}).to_string())))
}
pub(super) fn accept_material(
    s: &Session,
    d: &Device,
    http: &Client,
    bundle: &Value,
    bearer: &str,
) -> Result<()> {
    let code = field(bundle, "code")?;
    let secret = Secret::decode(field(bundle, "secret")?)?;
    let invitation = result(
        http.get(url(s, d, &format!("/invitations/{code}")))
            .bearer_auth(bearer)
            .send()
            .map_err(network)?,
    )?;
    let plain = secret.plaintext(
        &format!("{}/invitations/{code}", root(d)),
        field(&invitation["fields"]["bundle"], "stringValue")?,
    )?;
    let material: Value = serde_json::from_str(&plain).map_err(|_| invalid())?;
    let group_key = Secret::decode(field(&material, "key")?)?;
    let meta = metadata(s, d, http, bearer)?.ok_or_else(invalid)?;
    verify(d, &group_key, &meta)?;
    slot(d, "group-key").store(&group_key.encode())?;
    if let Some(name) = material["name"]
        .as_str()
        .filter(|name| !name.is_empty() && name.len() <= 120)
    {
        slot(d, "group-name").store(name)?;
    }
    mark_ready(d)?;
    // A label is optional presentation metadata. Failure must not strand an
    // otherwise completed one-use pairing; the next device-list read retries it.
    let _=register(s,d,http,bearer,&group_key);
    // A missing shared AI key is valid; the group may configure it later.
    Ok(())
}
pub(super) fn members(s: &mut Session, d: &Device, http: &Client) -> Result<Value> {
    let token = s.token(d, http)?;
    let secret=key(d)?;
    register(s,d,http,&token,&secret)?;
    let mut page = String::new();
    let mut list = vec![];
    loop {
        let v = result(
            http.get(url(s, d, "/devices"))
                .bearer_auth(&token)
                .query(&[("pageSize", "100"), ("pageToken", &page)])
                .send()
                .map_err(network)?,
        )?;
        for doc in v["documents"].as_array().into_iter().flatten() {
            let uid = field(doc, "name")?.rsplit('/').next().ok_or_else(invalid)?;
            let response = http
                .get(url(s, d, &format!("/revoked/{uid}")))
                .bearer_auth(&token)
                .send()
                .map_err(network)?;
            if response.status().as_u16() == 404 {
                let label=doc["fields"]["label"]["stringValue"].as_str().and_then(|value|secret.plaintext(&format!("{}/devices/{uid}/label",root(d)),value).ok()).unwrap_or_else(||uid.to_string());
                list.push(json!({"uid":uid,"label":label,"thisDevice":uid==d.uid}));
            } else {
                result(response)?;
            }
        }
        page = v["nextPageToken"].as_str().unwrap_or_default().into();
        if page.is_empty() {
            break;
        }
    }
    Ok(json!(list))
}
pub(super) fn revoke(s: &mut Session, d: &Device, http: &Client, uid: &str) -> Result<()> {
    if uid == d.uid
        || uid.is_empty()
        || uid.len() > 128
        || !uid
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(bad("Choose another device ID."));
    }
    let token = s.token(d, http)?;
    s.commit(http,&d.project,&token,json!([{"update":{"name":format!("{}/revoked/{uid}",root(d)),"fields":{"revoked":{"booleanValue":true}}}}]))
}
pub(super) fn revoke_invitation(
    s: &mut Session,
    d: &Device,
    http: &Client,
    input: &str,
) -> Result<()> {
    let v = auth::decoded(
        input
            .trim()
            .strip_prefix("yb3.")
            .ok_or_else(|| bad("Paste the encrypted invitation or recovery kit."))?,
    )?;
    if v["group"] != d.group || v["project"] != d.project {
        return Err(bad("This kit belongs to a different group."));
    }
    let code = field(&v, "code")?;
    if code.len() != 64 || !code.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let token = s.token(d, http)?;
    s.commit(
        http,
        &d.project,
        &token,
        json!([{"delete":format!("{}/invitations/{code}",root(d))}]),
    )
}
// Returns None for a local/legacy installation; Some(None) means a connected
// encrypted group explicitly has no shared AI key. Never return credentials to UI.
pub fn openrouter(db: &Connection) -> Result<Option<Option<String>>> {
    read_openrouter(db, &mut Session::default())
}
pub(super) fn read_openrouter(db: &Connection, s: &mut Session) -> Result<Option<Option<String>>> {
    let Some(d) = Device::load(db)? else {
        return Ok(None);
    };
    let Ok(secret) = key(&d) else { return Ok(None) };
    let http = super::client_for(db, s)?;
    let token = s.token(&d, &http)?;
    let r = http
        .get(url(s, &d, "/settings/ai"))
        .bearer_auth(token)
        .send()
        .map_err(network)?;
    if r.status().as_u16() == 404 {
        return Ok(Some(None));
    }
    let doc = result(r)?;
    let value = secret.plaintext(
        &format!("{}/settings/ai", root(&d)),
        field(&doc["fields"]["body"], "stringValue")?,
    )?;
    let value: Value = serde_json::from_str(&value).map_err(|_| invalid())?;
    Ok(Some(
        value["key"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    ))
}
pub fn save_openrouter(db: &Connection, value: Option<&str>) -> Result<bool> {
    write_openrouter(db, &mut Session::default(), value)
}
pub(super) fn write_openrouter(
    db: &Connection,
    s: &mut Session,
    value: Option<&str>,
) -> Result<bool> {
    let Some(d) = Device::load(db)? else {
        return Ok(false);
    };
    let secret = key(&d)?;
    let http = super::client_for(db, s)?;
    let token = s.token(&d, &http)?;
    let body = secret.text(
        &format!("{}/settings/ai", root(&d)),
        &json!({"key":value}).to_string(),
    )?;
    s.commit(&http,&d.project,&token,json!([{"update":{"name":format!("{}/settings/ai",root(&d)),"fields":{"body":{"stringValue":body}}}}]))?;
    Ok(true)
}
