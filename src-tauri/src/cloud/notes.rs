use super::{bad, invalid};
use crate::domain::{Result, ThoughtStatus};

// Old clients require a boolean here. Preserve their bytes for both old states.
// A named value makes an older reader fail closed before it can erase a new state.
mod status_wire {
    use super::ThoughtStatus;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(status: &ThoughtStatus, s: S) -> Result<S::Ok, S::Error> {
        match status {
            ThoughtStatus::Done => s.serialize_bool(true),
            ThoughtStatus::InProgress => s.serialize_bool(false),
            ThoughtStatus::Idea => s.serialize_str("IDEA"),
            ThoughtStatus::OnHold => s.serialize_str("ON_HOLD"),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<ThoughtStatus, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Legacy(bool),
            Named(ThoughtStatus),
        }
        Ok(match Value::deserialize(d)? {
            Value::Legacy(true) => ThoughtStatus::Done,
            Value::Legacy(false) => ThoughtStatus::InProgress,
            Value::Named(s) => s,
        })
    }
}
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

type Map<T> = BTreeMap<String, T>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Notes {
    thoughts: Map<Thought>,
    documents: Map<Document>,
    links: Map<Link>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Thought {
    title: String,
    description: String,
    #[serde(rename = "done", with = "status_wire")]
    status: ThoughtStatus,
    created: i64,
    flags: Vec<String>,
    colour: Option<String>,
    pin: Option<i64>,
    reminder: (Option<i64>, String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Document {
    owner: String,
    title: String,
    text: String,
    created: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Link {
    from: String,
    to: String,
    reason: Option<String>, // None marks a dependency, including when the relevant reason is empty.
}

fn stable(key: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_OID, key.as_bytes()).to_string()
}
fn uuid() -> String {
    Uuid::new_v4().to_string()
}
pub fn valid_id(id: &str) -> bool {
    Uuid::parse_str(id).is_ok_and(|v| v.to_string() == id)
}

impl Notes {
    pub fn read(db: &Connection, workspace: &str) -> Result<Self> {
        let mut notes = Self::default();
        let mut q=db.prepare("SELECT id,title,description,status,created_at,colour,pin_position,remind_at,reminder FROM thoughts WHERE workspace_id=?1")?;
        for row in q.query_map([workspace], |r| {
            Ok((
                r.get(0)?,
                Thought {
                    title: r.get(1)?,
                    description: r.get(2)?,
                    status: r.get(3)?,
                    created: r.get(4)?,
                    flags: vec![],
                    colour: r.get(5)?,
                    pin: r.get(6)?,
                    reminder: (r.get(7)?, r.get(8)?),
                },
            ))
        })? {
            let (id, t) = row?;
            notes.thoughts.insert(id, t);
        }
        let mut q=db.prepare("SELECT a.thought_id,f.name FROM thought_flags a JOIN flags f ON f.id=a.flag_id WHERE a.workspace_id=?1 ORDER BY f.name")?;
        for row in q.query_map([workspace], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (id, name) = row?;
            notes
                .thoughts
                .get_mut(&id)
                .ok_or_else(invalid)?
                .flags
                .push(name);
        }
        let mut q=db.prepare("SELECT d.id,d.thought_id,d.title,d.markdown,d.created_at FROM documents d JOIN thoughts t ON t.id=d.thought_id WHERE t.workspace_id=?1")?;
        for row in q.query_map([workspace], |r| {
            Ok((
                r.get(0)?,
                Document {
                    owner: r.get(1)?,
                    title: r.get(2)?,
                    text: r.get(3)?,
                    created: r.get(4)?,
                },
            ))
        })? {
            let (id, d) = row?;
            notes.documents.insert(id, d);
        }
        let mut q=db.prepare("SELECT thought_id,depends_on_thought_id,NULL FROM dependencies WHERE workspace_id=?1
            UNION ALL SELECT thought_id,relevant_thought_id,coalesce(reason,'') FROM relevants WHERE workspace_id=?1")?;
        for row in q.query_map([workspace], |r| {
            Ok(Link {
                from: r.get(0)?,
                to: r.get(1)?,
                reason: r.get(2)?,
            })
        })? {
            let link = row?;
            notes.links.insert(link.key(), link);
        }
        Ok(notes)
    }

    pub fn check(&self) -> Result<()> {
        let owners: BTreeSet<_> = self.documents.values().map(|d| d.owner.as_str()).collect();
        if self.thoughts.iter().any(|(id, t)| {
            !valid_id(id) || t.title.trim().is_empty() || !owners.contains(id.as_str())
        }) || self.documents.iter().any(|(id, d)| {
            !valid_id(id) || d.title.trim().is_empty() || !self.thoughts.contains_key(&d.owner)
        }) || self.links.iter().any(|(key, l)| {
            *key != l.key()
                || l.from == l.to
                || !self.thoughts.contains_key(&l.from)
                || !self.thoughts.contains_key(&l.to)
        }) {
            return Err(invalid());
        }
        Ok(())
    }

    pub fn diff(&self, base: &Self) -> Vec<(String, bool)> {
        let mut out = vec![];
        macro_rules! collect {
            ($field:ident,$prefix:expr) => {
                for key in self
                    .$field
                    .keys()
                    .chain(base.$field.keys())
                    .collect::<BTreeSet<_>>()
                {
                    if self.$field.get(key) != base.$field.get(key) {
                        out.push((
                            format!("{}{}", $prefix, key),
                            !self.$field.contains_key(key),
                        ));
                    }
                }
            };
        }
        collect!(thoughts, "t:");
        collect!(documents, "d:");
        for key in self
            .links
            .keys()
            .chain(base.links.keys())
            .collect::<BTreeSet<_>>()
        {
            if self.links.get(key) != base.links.get(key) {
                let l = self.links.get(key).unwrap_or_else(|| &base.links[key]);
                out.push((
                    format!(
                        "{}:{}:{}",
                        if l.reason.is_some() { "r" } else { "p" },
                        l.from,
                        l.to
                    ),
                    !self.links.contains_key(key),
                ));
            }
        }
        out
    }

    // Each device compares with its own last acknowledged snapshot. Absence after a known
    // revision is a deletion. New records have globally unique IDs, independent of the clock.
    #[cfg(test)]
    pub fn merge(base: &Self, local: &Self, remote: &Self) -> Result<(Self, usize)> {
        Self::reconcile(base, local, remote).map(|(m, c)| (m, c.len()))
    }
    pub fn reconcile(
        base: &Self,
        local: &Self,
        remote: &Self,
    ) -> Result<(Self, Vec<(String, Option<String>)>)> {
        remote.check()?;
        let mut merged = remote.clone();
        let mut conflicts = vec![];
        let mut copies = Vec::new();
        let mut sources = BTreeMap::new();
        for id in base
            .thoughts
            .keys()
            .chain(local.thoughts.keys())
            .collect::<BTreeSet<_>>()
        {
            let (b, l, r) = (
                base.thoughts.get(id),
                local.thoughts.get(id),
                remote.thoughts.get(id),
            );
            if l == b || l == r {
                continue;
            }
            if r == b {
                if let Some(t) = l {
                    merged.thoughts.insert(id.clone(), t.clone());
                } else {
                    merged.thoughts.remove(id);
                }
            } else if let (Some(old), Some(ours), Some(theirs)) = (b, l, r) {
                let mut combined = theirs.clone();
                let mut divergent = false;
                macro_rules! field { ($($key:ident),*) => { $(
                    if ours.$key!=old.$key {
                        if theirs.$key==old.$key {combined.$key=ours.$key.clone();}
                        else if ours.$key!=theirs.$key {divergent=true;}
                    }
                )* } }
                field!(title, description, status, flags, colour, pin, reminder);
                merged.thoughts.insert(id.clone(), combined);
                if divergent {
                    copies.push(Document {
                        owner: id.clone(),
                        title: "Conflicting thought details.md".into(),
                        text: serde_json::to_string_pretty(ours).map_err(|_| invalid())?,
                        created: ours.created,
                    });
                }
            } else if let Some(edited) = l.or(r) {
                merged.thoughts.remove(id);
                copies.push(Document {
                    owner: id.clone(),
                    title: "Recovered details.md".into(),
                    text: serde_json::to_string_pretty(edited).map_err(|_| invalid())?,
                    created: edited.created,
                });
            }
        }
        for id in base
            .documents
            .keys()
            .chain(local.documents.keys())
            .collect::<BTreeSet<_>>()
        {
            let (b, l, r) = (
                base.documents.get(id),
                local.documents.get(id),
                remote.documents.get(id),
            );
            if l == b || l == r {
                continue;
            }
            if r == b {
                if let Some(d) = l {
                    merged.documents.insert(id.clone(), d.clone());
                } else {
                    merged.documents.remove(id);
                }
            } else if let (Some(old), Some(ours), Some(theirs)) = (b, l, r) {
                if (ours.text == old.text || theirs.text == old.text || theirs.text == ours.text)
                    && (ours.title == old.title
                        || theirs.title == old.title
                        || theirs.title == ours.title)
                {
                    let mut doc = theirs.clone();
                    if ours.text != old.text {
                        doc.text = ours.text.clone();
                    }
                    if ours.title != old.title {
                        doc.title = ours.title.clone();
                    }
                    merged.documents.insert(id.clone(), doc);
                } else {
                    sources.insert(copies.len(), id.clone());
                    copies.push(ours.clone());
                }
            } else if let Some(edited) = l.or(r) {
                merged.documents.remove(id);
                sources.insert(copies.len(), id.clone());
                copies.push(edited.clone());
            }
        }
        merged.documents.retain(|key, d| {
            if merged.thoughts.contains_key(&d.owner) {
                true
            } else {
                sources.insert(copies.len(), key.clone());
                copies.push(d.clone());
                false
            }
        });
        for id in base
            .links
            .keys()
            .chain(local.links.keys())
            .collect::<BTreeSet<_>>()
        {
            let (b, l, r) = (
                base.links.get(id),
                local.links.get(id),
                remote.links.get(id),
            );
            if l == b || l == r {
                continue;
            }
            if r == b {
                if let Some(link) = l {
                    merged.links.insert(id.clone(), link.clone());
                } else {
                    merged.links.remove(id);
                }
            } else if let Some(link) = l.or(r) {
                copies.push(Document {
                    owner: link.from.clone(),
                    title: "Conflicting relationship.md".into(),
                    text: format!(
                        "Linked thought {}\n\n{}",
                        link.to,
                        link.reason.as_deref().unwrap_or_default()
                    ),
                    created: 0,
                });
            }
        }
        merged.links.retain(|_, l| {
            merged.thoughts.contains_key(&l.from) && merged.thoughts.contains_key(&l.to)
        });
        // Preserve remote edges. A new local edge completing a cycle becomes a recoverable note.
        let mut accepted = BTreeMap::<String, Vec<String>>::new();
        let mut rejected = vec![];
        for existing in [true, false] {
            for (key, link) in &merged.links {
                if link.reason.is_some() || remote.links.contains_key(key) != existing {
                    continue;
                }
                let mut seen = BTreeSet::new();
                let mut stack = vec![link.to.clone()];
                while let Some(n) = stack.pop() {
                    if n == link.from {
                        rejected.push(key.clone());
                        break;
                    }
                    if seen.insert(n.clone()) {
                        if let Some(children) = accepted.get(&n) {
                            stack.extend(children.iter().cloned())
                        }
                    }
                }
                if rejected.last() != Some(key) {
                    accepted
                        .entry(link.from.clone())
                        .or_default()
                        .push(link.to.clone());
                }
            }
        }
        for key in rejected {
            if let Some(l) = merged.links.remove(&key) {
                copies.push(Document {
                    owner: l.from,
                    title: "Dependency conflict.md".into(),
                    text: format!(
                        "Adding a dependency on {} would create a cycle.",
                        merged.thoughts[&l.to].title
                    ),
                    created: 0,
                });
            }
        }
        let mut recovered = Map::new();
        for (index, mut doc) in copies.into_iter().enumerate() {
            let origin = sources.get(&index);
            let copy = stable(
                &serde_json::to_string(&(
                    "conflict",
                    origin,
                    &doc,
                    origin.and_then(|id| remote.documents.get(id)),
                ))
                .map_err(|_| invalid())?,
            );
            if merged.documents.contains_key(&copy) {
                continue;
            }
            conflicts.push((
                copy.clone(),
                origin
                    .filter(|id| merged.documents.contains_key(*id))
                    .cloned(),
            ));
            if !merged.thoughts.contains_key(&doc.owner) {
                let t = local
                    .thoughts
                    .get(&doc.owner)
                    .or_else(|| remote.thoughts.get(&doc.owner))
                    .or_else(|| base.thoughts.get(&doc.owner))
                    .ok_or_else(invalid)?;
                let new_id = recovered
                    .entry(doc.owner.clone())
                    .or_insert_with(|| stable(&format!("recover:{}", doc.owner)));
                merged.thoughts.entry(new_id.clone()).or_insert(Thought {
                    title: format!("Recovered · {}", t.title),
                    status: ThoughtStatus::Idea,
                    reminder: (None, String::new()),
                    pin: None,
                    ..t.clone()
                });
                doc.owner = new_id.clone();
            }
            doc.title = format!(
                "{} · conflict {}.md",
                doc.title.trim_end_matches(".md"),
                &copy[..6]
            );
            merged.documents.insert(copy, doc);
        }
        let owners: BTreeSet<_> = merged.documents.values().map(|d| d.owner.clone()).collect();
        for (id, t) in &merged.thoughts {
            if !owners.contains(id) {
                merged.documents.insert(
                    stable(&format!("blank:{id}")),
                    Document {
                        owner: id.clone(),
                        title: "Notes.md".into(),
                        text: String::new(),
                        created: t.created,
                    },
                );
            }
        }
        merged.check()?;
        Ok((merged, conflicts))
    }

    // Caller owns a transaction. Never replace workspaces or local layout state wholesale.
    pub fn apply(&self, db: &Connection, w: &str, old: &Self) -> Result<()> {
        self.check()?;
        if old == self {
            return Ok(());
        }
        for (id, t) in &self.thoughts {
            if old.thoughts.get(id) == Some(t) {
                continue;
            }
            if !old.thoughts.contains_key(id) {
                db.execute(
                    "INSERT INTO thoughts(id,workspace_id,title,created_at) VALUES(?1,?2,?3,?4)",
                    params![id, w, t.title, t.created],
                )?;
                db.execute("INSERT INTO thought_layouts(thought_id) VALUES(?1)", [id])?;
            }
            db.execute("UPDATE thoughts SET title=?2,description=?3,status=?4,
                colour=?5,pin_position=?6,remind_at=?7,reminder=?8,updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER)
                WHERE id=?1 AND workspace_id=?9",params![id,t.title,t.description,t.status,t.colour,t.pin,t.reminder.0,t.reminder.1,w])?;
            db.execute("DELETE FROM thought_flags WHERE thought_id=?1", [id])?;
            for flag in &t.flags {
                db.execute("INSERT INTO flags(id,workspace_id,name) VALUES(?1,?2,?3) ON CONFLICT(workspace_id,name) DO NOTHING",params![uuid(),w,flag])?;
                db.execute("INSERT INTO thought_flags(workspace_id,thought_id,flag_id) SELECT ?1,?2,id FROM flags WHERE workspace_id=?1 AND name=?3 COLLATE NOCASE",params![w,id,flag])?;
            }
        }
        for (id, d) in &self.documents {
            if let Some(previous) = old.documents.get(id) {
                if previous == d {
                    continue;
                }
                if previous.owner != d.owner {
                    return Err(bad("The owner of a synced document changed unexpectedly."));
                }
                db.execute("UPDATE documents SET title=?2,markdown=?3,revision=revision+1,updated_at=CAST(unixepoch('subsec')*1000 AS INTEGER) WHERE id=?1",params![id,d.title,d.text])?;
            } else {
                db.execute("INSERT INTO documents(id,thought_id,title,markdown,created_at) VALUES(?1,?2,?3,?4,?5)",params![id,d.owner,d.title,d.text,d.created])?;
            }
        }
        for id in old
            .documents
            .keys()
            .filter(|id| !self.documents.contains_key(*id))
        {
            db.execute("DELETE FROM documents WHERE id=?1", [id])?;
        }
        for id in old
            .thoughts
            .keys()
            .filter(|id| !self.thoughts.contains_key(*id))
        {
            db.execute(
                "DELETE FROM thoughts WHERE id=?1 AND workspace_id=?2",
                [id, w],
            )?;
        }
        // Restore an owned primary when its document was deleted elsewhere. Preserve other panels.
        db.execute("UPDATE layout_panels SET slot=0 WHERE rowid IN (
            SELECT p.rowid FROM layout_panels p JOIN documents d ON d.id=p.document_id AND d.thought_id=p.thought_id
            JOIN thoughts t ON t.id=p.thought_id WHERE t.workspace_id=?1 AND NOT EXISTS
              (SELECT 1 FROM layout_panels s WHERE s.thought_id=p.thought_id AND s.slot=0)
            GROUP BY p.thought_id HAVING min(p.slot)>0)",[w])?;
        db.execute("INSERT INTO layout_panels(thought_id,slot,document_id)
             SELECT t.id,0,(SELECT d.id FROM documents d WHERE d.thought_id=t.id ORDER BY d.created_at,d.id LIMIT 1)
             FROM thoughts t WHERE t.workspace_id=?1 AND NOT EXISTS (SELECT 1 FROM layout_panels p WHERE p.thought_id=t.id AND p.slot=0)",[w])?;
        db.execute("DELETE FROM dependencies WHERE workspace_id=?1", [w])?;
        db.execute("DELETE FROM relevants WHERE workspace_id=?1", [w])?;
        for link in self.links.values() {
            if let Some(reason) = &link.reason {
                db.execute(
                    "INSERT INTO relevants VALUES(?1,?2,?3,?4)",
                    params![w, link.from, link.to, reason],
                )?;
            } else {
                db.execute(
                    "INSERT INTO dependencies VALUES(?1,?2,?3)",
                    params![w, link.from, link.to],
                )?;
            }
        }
        Ok(())
    }

    pub fn partitions(&self) -> Vec<Self> {
        let mut buckets = vec![Self::default(); 16];
        fn bucket(id: &str) -> usize {
            id.chars()
                .next()
                .and_then(|c| c.to_digit(16))
                .unwrap_or_default() as usize
        }
        for (id, t) in &self.thoughts {
            buckets[bucket(id)].thoughts.insert(id.clone(), t.clone());
        }
        for (id, d) in &self.documents {
            buckets[bucket(id)].documents.insert(id.clone(), d.clone());
        }
        for (id, l) in &self.links {
            buckets[bucket(&l.from)].links.insert(id.clone(), l.clone());
        }
        buckets
    }
    pub fn extend(&mut self, other: Self) -> Result<()> {
        if other
            .thoughts
            .keys()
            .any(|id| self.thoughts.contains_key(id))
            || other
                .documents
                .keys()
                .any(|id| self.documents.contains_key(id))
            || other.links.keys().any(|id| self.links.contains_key(id))
        {
            return Err(invalid());
        }
        self.thoughts.extend(other.thoughts);
        self.documents.extend(other.documents);
        self.links.extend(other.links);
        Ok(())
    }
}
impl Link {
    fn key(&self) -> String {
        format!("{}:{}:{}", self.from, self.to, self.reason.is_some())
    }
}
