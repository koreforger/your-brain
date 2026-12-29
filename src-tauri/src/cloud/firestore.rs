use super::{
    auth::{field, network, result, Device, Session},
    bad, invalid,
    notes::{valid_id, Notes},
};
use crate::domain::Result;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use reqwest::blocking::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read};

#[cfg(test)]
thread_local! { pub static REQUESTS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)}; }

pub fn pack(notes: &Notes) -> Result<Vec<u8>> {
    let mut sink = ZlibEncoder::new(Vec::new(), Compression::fast());
    serde_json::to_writer(&mut sink, notes).map_err(|_| invalid())?;
    sink.finish().map_err(|_| invalid())
}
pub fn unpack(bytes: &[u8]) -> Result<Notes> {
    if bytes.is_empty() {
        return Ok(Notes::default());
    }
    unpack_limited(bytes, &mut (256usize * 1024 * 1024))
}
fn unpack_limited(bytes: &[u8], budget: &mut usize) -> Result<Notes> {
    let mut data = Vec::new();
    ZlibDecoder::new(bytes)
        .take(*budget as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| invalid())?;
    if data.len() > *budget {
        return Err(bad("Workspace exceeds the 256 MiB expanded sync limit."));
    }
    *budget -= data.len();
    serde_json::from_slice(&data).map_err(|_| invalid())
}

type Manifest = BTreeMap<String, String>;
type Blocks = BTreeMap<String, Vec<u8>>;
fn digest(data: &[u8]) -> String {
    B64.encode(Sha256::digest(data))
}
fn blocks(notes: &Notes) -> Result<Blocks> {
    let mut blocks = Blocks::new();
    for (i, bucket) in notes.partitions().iter().enumerate() {
        if bucket == &Notes::default() {
            continue;
        }
        for (j, chunk) in pack(bucket)?.chunks(384 * 1024 - 44).enumerate() {
            blocks.insert(format!("{i}-{j}"), chunk.to_vec());
        }
    }
    if blocks.len() > 400 {
        return Err(bad(
            "Too many blocks in this workspace. Split it before syncing.",
        ));
    }
    Ok(blocks)
}
struct Head {
    encrypted: bool,
    proof: Option<String>,
    deleted: Option<i64>,
    title: String,
    rev: i64,
    updated: String,
    manifest: Manifest,
}
impl Head {
    fn parse(doc: &Value) -> Result<Self> {
        let f = &doc["fields"];
        let deleted = if let Some(v) = f.get("deletedAt") {
            Some(
                (time::OffsetDateTime::parse(
                    field(v, "timestampValue")?,
                    &time::format_description::well_known::Rfc3339,
                )
                .map_err(|_| invalid())?
                .unix_timestamp_nanos()
                    / 1_000_000) as i64,
            )
        } else {
            None
        };
        let encrypted = f.get("format").is_some();
        if encrypted && f["format"]["integerValue"] != "3" {
            return Err(invalid());
        }
        if f.as_object().is_none_or(|m| {
            m.len() != (if deleted.is_some() { 5 } else { 3 }) + 2 * usize::from(encrypted)
        }) {
            return Err(bad(
                "Unknown workspace format. Upgrade Your Brain before syncing.",
            ));
        }
        let rev: i64 = field(&f["rev"], "integerValue")?
            .parse()
            .map_err(|_| invalid())?;
        if rev <= 0 || rev == i64::MAX {
            return Err(invalid());
        }
        let manifest: Manifest =
            serde_json::from_str(field(&f["manifest"], "stringValue")?).map_err(|_| invalid())?;
        if manifest.len() > 400
            || manifest.keys().any(|k| {
                k.split_once('-').is_none_or(|(a, b)| {
                    a.parse::<usize>().unwrap_or(16) >= 16
                        || b.parse::<usize>().unwrap_or(400) >= 400
                })
            })
        {
            return Err(invalid());
        }
        Ok(Self {
            encrypted,
            proof: if encrypted {
                Some(field(&f["proof"], "stringValue")?.into())
            } else {
                None
            },
            deleted,
            title: field(
                &f[if deleted.is_some() {
                    "original"
                } else {
                    "title"
                }],
                "stringValue",
            )?
            .into(),
            rev,
            updated: field(doc, "updateTime")?.into(),
            manifest,
        })
    }
}

pub struct Firestore<'a> {
    key: Option<super::crypto::Secret>,
    http: &'a Client,
    token: String,
    root: String,
    path: String,
    device: &'a Device,
    pub guard: Option<&'a dyn Fn() -> Result<()>>,
}
pub enum Outcome {
    Archived(Value),
    Incoming(Notes, i64),
    Acknowledged(i64),
    Current,
    Recovered(i64),
}
impl<'a> Firestore<'a> {
    pub fn open(device: &'a Device, session: &mut Session, http: &'a Client) -> Result<Self> {
        Self::open_mode(device, session, http, false)
    }
    fn open_mode(
        device: &'a Device,
        session: &mut Session,
        http: &'a Client,
        upgrading: bool,
    ) -> Result<Self> {
        let token = session.token(device, http)?;
        let meta = super::secure::metadata(session, device, http, &token)?;
        let encrypted = super::secure::encrypted(&meta);
        #[cfg(test)]
        let upgrading = upgrading || (session.emulator && !encrypted);
        if !encrypted && !upgrading {
            return Err(bad("This group still uses the old unencrypted cloud format. Choose Upgrade cloud encryption in Devices before syncing."));
        }
        let key = if encrypted {
            Some(super::secure::key(device)?)
        } else {
            None
        };
        if let Some(secret) = &key {
            super::secure::verify(device, secret, meta.as_ref().ok_or_else(invalid)?)?;
        }
        let root = format!(
            "{}/v1/projects/{}/databases/(default)/documents",
            session.host("firestore"),
            device.project
        );
        Ok(Self {
            key,
            device,
            guard: None,
            http,
            root,
            path: format!("groups/{}/spaces", device.group),
            token,
        })
    }
    fn context(&self, w: &str, kind: &str) -> String {
        format!("{}/spaces/{w}/{kind}", super::secure::root(self.device))
    }
    fn title(&self, w: &str, h: &Head) -> Result<String> {
        if h.encrypted {
            self.key
                .as_ref()
                .ok_or_else(|| bad("An encrypted group key is required."))?
                .plaintext(&self.context(w, "title"), &h.title)
        } else if self.key.is_some() {
            Err(bad(
                "This workspace needs encryption. Finish upgrading the group in Devices.",
            ))
        } else {
            Ok(h.title.clone())
        }
    }
    fn head_context(
        &self,
        w: &str,
        rev: i64,
        title: &str,
        manifest: &Manifest,
        deleted: bool,
    ) -> Result<String> {
        Ok(format!(
            "{}:{}",
            self.context(w, "head"),
            serde_json::to_string(&json!([rev, title, manifest, deleted])).map_err(|_| invalid())?
        ))
    }
    fn proof(
        &self,
        w: &str,
        rev: i64,
        title: &str,
        manifest: &Manifest,
        deleted: bool,
    ) -> Result<String> {
        self.key
            .as_ref()
            .ok_or_else(invalid)?
            .text(&self.head_context(w, rev, title, manifest, deleted)?, "")
    }
    fn verify_head(&self, w: &str, h: &Head) -> Result<()> {
        if h.encrypted {
            self.key.as_ref().ok_or_else(invalid)?.plaintext(
                &self.head_context(w, h.rev, &h.title, &h.manifest, h.deleted.is_some())?,
                h.proof.as_deref().ok_or_else(invalid)?,
            )?;
        } else if self.key.is_some() {
            return Err(bad(
                "Finish upgrading this group's cloud encryption in Devices.",
            ));
        }
        Ok(())
    }
    /// Resumable, compare-and-swap migration. The group is locked against old
    /// plaintext writers before the first workspace is rewritten.
    pub fn upgrade(device: &'a Device, session: &mut Session, http: &'a Client) -> Result<()> {
        if device.spaces.is_some() {
            return Err(bad("A full-access device must upgrade this group."));
        }
        let mut cloud = Self::open_mode(device, session, http, true)?;
        if cloud.key.is_none() {
            let secret = super::secure::prepare_key(device)?;
            session.commit(http,&device.project,&cloud.token,json!([{"update":{"name":super::secure::root(device),"fields":{"format":{"integerValue":"3"},"check":{"stringValue":super::secure::check(device,&secret)?}}},"currentDocument":{"exists":false}}]))?;
            cloud.key = Some(secret);
        }
        super::secure::register(session,device,http,&cloud.token,cloud.key.as_ref().ok_or_else(invalid)?)?;
        let mut page = String::new();
        loop {
            let response = result(
                http.get(format!("{}/{}", cloud.root, cloud.path))
                    .bearer_auth(&cloud.token)
                    .query(&[("pageSize", "100"), ("pageToken", &page)])
                    .send()
                    .map_err(network)?,
            )?;
            for doc in response["documents"].as_array().into_iter().flatten() {
                let w = field(doc, "name")?.rsplit('/').next().ok_or_else(invalid)?;
                let h = Head::parse(doc)?;
                if h.encrypted {
                    cloud.verify_head(w, &h)?;
                    continue;
                }
                if !valid_id(w) {
                    return Err(invalid());
                }
                // Read the legacy snapshot only inside this explicit migration.
                let secret = cloud.key.take().ok_or_else(invalid)?;
                let notes = cloud.download(w, &h, &Notes::default());
                cloud.key = Some(secret);
                let notes = notes?;
                let secret = cloud.key.as_ref().unwrap();
                let mut writes = vec![];
                let mut manifest = Manifest::new();
                for (id, bytes) in blocks(&notes)? {
                    let body = secret.seal(&cloud.context(w, &format!("block/{id}")), &bytes)?;
                    manifest.insert(id.clone(), digest(&body));
                    writes.push(json!({"update":{"name":format!("{}/blocks/{id}",cloud.path_for(w)),"fields":{"body":{"bytesValue":B64.encode(body)}}}}));
                }
                for id in h.manifest.keys().filter(|id| !manifest.contains_key(*id)) {
                    writes.push(json!({"delete":format!("{}/blocks/{id}",cloud.path_for(w))}));
                }
                let title = secret.text(&cloud.context(w, "title"), &h.title)?;
                let mut fields = json!({"format":{"integerValue":"3"},"rev":{"integerValue":(h.rev+1).to_string()},"title":{"stringValue":title},"manifest":{"stringValue":serde_json::to_string(&manifest).map_err(|_|invalid())?}});
                fields["proof"] = json!({"stringValue":cloud.proof(w,h.rev+1,&title,&manifest,h.deleted.is_some())?});
                if h.deleted.is_some() {
                    fields["original"] = json!({"stringValue":title});
                    let old = field(&doc["fields"]["title"], "stringValue")?;
                    let day = old.rsplit('.').next().ok_or_else(invalid)?;
                    fields["title"] = json!({"stringValue":format!("{title}.deleted.{day}")});
                    fields["deletedAt"] = doc["fields"]["deletedAt"].clone();
                }
                writes.push(json!({"update":{"name":cloud.path_for(w),"fields":fields},"currentDocument":{"updateTime":h.updated}}));
                let size = serde_json::to_vec(&writes).map_err(|_| invalid())?.len();
                if size > 9 * 1024 * 1024 {
                    return Err(bad("An existing workspace exceeds the 9 MiB upgrade batch limit. Split it locally and retry. The group remains locked against plaintext writes."));
                }
                cloud.commit(writes)?;
            }
            page = response["nextPageToken"]
                .as_str()
                .unwrap_or_default()
                .into();
            if page.is_empty() {
                break;
            }
        }
        super::secure::mark_ready(device)?;
        Ok(())
    }
    fn get(&self, suffix: &str) -> Result<Option<Value>> {
        if let Some(guard) = self.guard {
            guard()?;
        }
        #[cfg(test)]
        REQUESTS.with(|v| v.set(v.get() + 1));
        let response = self
            .http
            .get(format!("{}/{}{}", self.root, self.path, suffix))
            .bearer_auth(&self.token)
            .send()
            .map_err(network)?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        result(response).map(Some)
    }
    fn head(&self, w: &str) -> Result<Option<Head>> {
        if !valid_id(w) || !self.device.allows(w) {
            return Err(bad("This device has no permission for this workspace."));
        }
        let head = self
            .get(&format!("/{w}"))?
            .as_ref()
            .map(Head::parse)
            .transpose()?;
        if let Some(h) = &head {
            self.verify_head(w, h)?;
        }
        Ok(head)
    }
    fn path_for(&self, w: &str) -> String {
        format!(
            "projects/{}/databases/(default)/documents/{}/{w}",
            self.device.project, self.path
        )
    }
    fn commit(&self, writes: Vec<Value>) -> Result<()> {
        if let Some(guard) = self.guard {
            guard()?;
        }
        result(
            self.http
                .post(format!("{}:commit", self.root))
                .bearer_auth(&self.token)
                .json(&json!({"writes":writes}))
                .send()
                .map_err(network)?,
        )?;
        Ok(())
    }
    fn entry(&self, id: &str, h: &Head) -> Result<Value> {
        self.verify_head(id, h)?;
        let mut row = json!({"id":id,"name":self.title(id,h)?,"rev":h.rev,"deletedAt":h.deleted});
        if h.deleted
            .is_some_and(|at| at + super::catalog::KEEP <= super::now())
        {
            let path = self.path_for(id);
            let marker = format!(
                "projects/{}/databases/(default)/documents/groups/{}/expired/{id}",
                self.device.project, self.device.group
            );
            let mut writes: Vec<_> = h
                .manifest
                .keys()
                .map(|key| json!({"delete":format!("{path}/blocks/{key}")}))
                .collect();
            writes.push(json!({"delete":path,"currentDocument":{"updateTime":h.updated}}));
            writes.push(json!({"update":{"name":marker,"fields":{"rev":{"integerValue":h.rev.to_string()}}},"currentDocument":{"exists":false}}));
            // All blocks, the head and an ID-only retirement record change together.
            // Server time and updateTime guard both expiry and concurrent restores.
            self.commit(writes)?;
            row["gone"] = json!(true);
        }
        Ok(row)
    }
    pub(super) fn retired(&self, id: &str) -> Result<bool> {
        let response = self
            .http
            .get(format!(
                "{}/groups/{}/expired/{id}",
                self.root, self.device.group
            ))
            .bearer_auth(&self.token)
            .send()
            .map_err(network)?;
        if response.status().as_u16() == 404 {
            return Ok(false);
        }
        result(response)?;
        Ok(true)
    }
    fn recover_head(&self, id: &str, h: &Head) -> Result<()> {
        if h.deleted
            .is_none_or(|at| at + super::catalog::KEEP <= super::now())
        {
            return Err(bad("This workspace is no longer recoverable."));
        }
        let mut fields = json!({"title":{"stringValue":h.title},"manifest":{"stringValue":serde_json::to_string(&h.manifest).map_err(|_|invalid())?},"rev":{"integerValue":(h.rev+1).to_string()}});
        if h.encrypted {
            fields["format"] = json!({"integerValue":"3"});
            fields["proof"] =
                json!({"stringValue":self.proof(id,h.rev+1,&h.title,&h.manifest,false)?});
        }
        self.commit(vec![json!({"currentDocument":{"updateTime":h.updated},"update":{"name":self.path_for(id),"fields":fields}})])
    }
    pub fn recover_remote(&self, id: &str, expected: i64) -> Result<()> {
        let h = self
            .head(id)?
            .ok_or_else(|| bad("Workspace no longer available."))?;
        if h.rev != expected {
            return Err(bad("Workspace changed. Refresh the list before restoring."));
        }
        self.recover_head(id, &h)
    }
    pub fn list(&self) -> Result<Vec<Value>> {
        let mut spaces = vec![];
        if let Some(ids) = &self.device.spaces {
            for w in ids {
                if let Some(h) = self.head(w)? {
                    spaces.push(self.entry(w, &h)?)
                }
            }
        } else {
            let mut page = String::new();
            loop {
                let response = result(
                    self.http
                        .get(format!("{}/{}", self.root, self.path))
                        .query(&[("pageSize", "100"), ("pageToken", &page)])
                        .bearer_auth(&self.token)
                        .send()
                        .map_err(network)?,
                )?;
                for doc in response["documents"].as_array().into_iter().flatten() {
                    let id = field(doc, "name")?.rsplit('/').next().ok_or_else(invalid)?;
                    let h = Head::parse(doc)?;
                    if valid_id(id) {
                        spaces.push(self.entry(id, &h)?);
                    }
                }
                page = response["nextPageToken"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                if page.is_empty() {
                    break;
                }
            }
        }
        Ok(spaces)
    }
    fn download(&self, w: &str, head: &Head, base: &Notes) -> Result<Notes> {
        self.verify_head(w, head)?;
        let mut cache = blocks(base)?;
        let mut notes = Notes::default();
        let mut remaining = head.manifest.len();
        let mut budget = 256usize * 1024 * 1024;
        // Keep only one incoming bucket in memory. Validate every chunk
        // before decoding and enforce the expansion limit across all buckets.
        for bucket in 0..16 {
            let mut bytes = Vec::new();
            for index in 0..400 {
                let key = format!("{bucket}-{index}");
                let Some(hash) = head.manifest.get(&key) else {
                    break;
                };
                let chunk = if let Some(b) = cache.remove(&key).filter(|b| digest(b) == *hash) {
                    b
                } else {
                    let data = self
                        .get(&format!("/{w}/blocks/{key}"))?
                        .ok_or_else(invalid)?;
                    let b = B64
                        .decode(field(&data["fields"]["body"], "bytesValue")?)
                        .map_err(|_| invalid())?;
                    if digest(&b) != *hash {
                        return Err(crate::domain::AppError::new(
                            "network",
                            "Workspace changed during download. Retry to get a consistent copy.",
                        ));
                    }
                    b
                };
                if chunk.is_empty() || chunk.len() > 384 * 1024 {
                    return Err(invalid());
                }
                remaining -= 1;
                let chunk = if head.encrypted {
                    self.key
                        .as_ref()
                        .ok_or_else(|| bad("An encrypted group key is required."))?
                        .open(&self.context(w, &format!("block/{key}")), &chunk)?
                } else if self.key.is_some() {
                    return Err(bad("Finish upgrading this group's cloud encryption."));
                } else {
                    chunk
                };
                bytes.extend(chunk);
            }
            if !bytes.is_empty() {
                notes.extend(unpack_limited(&bytes, &mut budget)?)?
            }
        }
        if remaining != 0 {
            return Err(invalid());
        }
        notes.check()?;
        Ok(notes)
    }
    pub fn join(&self, w: &str) -> Result<(String, Notes, i64)> {
        let h = self
            .head(w)?
            .ok_or_else(|| bad("Workspace is no longer available."))?;
        if h.deleted.is_some() {
            return Err(bad("Restore the workspace before opening it."));
        }
        Ok((
            self.title(w, &h)?,
            self.download(w, &h, &Notes::default())?,
            h.rev,
        ))
    }
    pub fn sync(
        &self,
        w: &str,
        name: &str,
        rev: i64,
        base: &Notes,
        local: &Notes,
        pending: Option<&str>,
        deleted_rev: Option<i64>,
        previous: Option<(i64, &str)>,
        before_send: impl FnOnce(&str) -> Result<()>,
    ) -> Result<Outcome> {
        let mut head = self.head(w)?;
        if let Some(h) = head.as_ref().filter(|h| h.deleted.is_some()) {
            if pending == Some("restore")
                && deleted_rev == Some(h.rev)
                && h.deleted.unwrap() + super::catalog::KEEP > super::now()
            {
                self.recover_head(w, h)?;
                head = self.head(w)?;
            }
        }
        if let Some(h) = &head {
            if h.deleted.is_some() {
                return Ok(Outcome::Archived(self.entry(w, h)?));
            }
            if let Some((sent, hash)) = previous {
                if sent == h.rev
                    && pending.is_none()
                    && hash == digest(&serde_json::to_vec(&h.manifest).map_err(|_| invalid())?)
                {
                    return Ok(Outcome::Recovered(sent));
                }
            }
            if rev == 0 {
                if h.rev == 1 && self.download(w, h, base)? == *base {
                    return Ok(Outcome::Incoming(base.clone(), 1));
                }
                return Err(bad(
                    "This ID is already published. Reconnect its existing local copy.",
                ));
            }
            if h.rev > rev {
                return Ok(Outcome::Incoming(self.download(w, h, base)?, h.rev));
            }
            if h.rev < rev {
                return Err(bad(
                    "The cloud revision went backwards. Your local copy is unchanged.",
                ));
            }
            if base == local && pending.is_none() {
                return Ok(Outcome::Current);
            }
        } else if rev != 0 {
            if self.retired(w)? {
                return Ok(Outcome::Archived(json!({"id":w,"gone":true})));
            }
            return Err(bad("Cloud workspace missing. Retaining this local copy."));
        }
        local.check()?;
        let next = rev + 1;
        let path = format!(
            "projects/{}/databases/(default)/documents/{}/{w}",
            self.device.project, self.path
        );
        let mut writes = vec![];
        let mut manifest = Manifest::new();
        let new_blocks = blocks(local)?;
        let mut base_blocks = blocks(base)?;
        for (key, chunk) in new_blocks {
            if self.key.is_some() && base_blocks.remove(&key).as_ref() == Some(&chunk) {
                if let Some(hash) = head.as_ref().and_then(|h| h.manifest.get(&key)) {
                    manifest.insert(key, hash.clone());
                    continue;
                }
            }
            let chunk = if let Some(secret) = &self.key {
                secret.seal(&self.context(w, &format!("block/{key}")), &chunk)?
            } else {
                chunk
            };
            let hash = digest(&chunk);
            if head.as_ref().and_then(|h| h.manifest.get(&key)) != Some(&hash) {
                writes.push(json!({"update":{"name":format!("{path}/blocks/{key}"),"fields":{"body":{"bytesValue":B64.encode(chunk)}}}}));
            }
            manifest.insert(key, hash);
        }
        if let Some(h) = &head {
            for key in h.manifest.keys().filter(|k| !manifest.contains_key(*k)) {
                writes.push(json!({"delete":format!("{path}/blocks/{key}")}));
            }
        }
        let condition = match &head {
            Some(h) => json!({"updateTime":h.updated}),
            None => json!({"exists":false}),
        };
        let title = if pending == Some("rename") || pending == Some("delete") {
            name.to_string()
        } else {
            head.as_ref()
                .map(|h| self.title(w, h))
                .transpose()?
                .unwrap_or_else(|| name.to_string())
        };
        let title = if let Some(secret) = &self.key {
            secret.text(&self.context(w, "title"), &title)?
        } else {
            title
        };
        writes.push(
            json!({"currentDocument":condition,"update":{"name":path,"fields":{
                "title":{"stringValue":title},"rev":{"integerValue":next.to_string()},
                "manifest":{"stringValue":serde_json::to_string(&manifest).map_err(|_|invalid())?}
            }}}),
        );
        if self.key.is_some() {
            let f = &mut writes.last_mut().unwrap()["update"]["fields"];
            f["format"] = json!({"integerValue":"3"});
            f["proof"] =
                json!({"stringValue":self.proof(w,next,&title,&manifest,pending==Some("delete"))?});
        }
        if pending == Some("delete") {
            let write = writes.last_mut().unwrap();
            let day = time::OffsetDateTime::now_utc().date();
            write["update"]["fields"]["title"] =
                json!({"stringValue":format!("{title}.deleted.{day}")});
            write["update"]["fields"]["original"] = json!({"stringValue":title});
            write["updateTransforms"] =
                json!([{"fieldPath":"deletedAt","setToServerValue":"REQUEST_TIME"}]);
        }
        let body = serde_json::to_vec(&json!({"writes":writes})).map_err(|_| invalid())?;
        if body.len() > 9 * 1024 * 1024 {
            return Err(bad("This batch exceeds 9 MiB encoded. Split the workspace or large notes before syncing. Your local copy is safe."));
        }
        before_send(&digest(
            &serde_json::to_vec(&manifest).map_err(|_| invalid())?,
        ))?;
        #[cfg(test)]
        REQUESTS.with(|v| v.set(v.get() + 1));
        // No SQLite lock is held while waiting for this compare-and-swap.
        result(
            self.http
                .post(format!("{}:commit", self.root))
                .bearer_auth(&self.token)
                .header("content-type", "application/json")
                .body(body)
                .send()
                .map_err(network)?,
        )?;
        Ok(Outcome::Acknowledged(next))
    }
}
